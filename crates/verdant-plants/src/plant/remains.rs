//! What is left of a plant once it is cut down or has fallen, see [`Remains`].
//!
//! The plant is grown standing, as ever, and then cut at [`Wood::cut`] metres above the
//! ground. What is below the cut and joined to the ground is the stump; the rest is the
//! part that falls. Every kind of remains is cut from the same standing plant, so a
//! stump, the tree felled from it and the fallen trunk of the same seed match.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Quat, Vec2, Vec3};

use super::{Face, Glow, Look, MaterialSpec, Part, Remains, Wood};
use crate::{
    meshdata::{MeshData, Wind, perpendicular},
    rng::Rng,
    texture::{Rgb, TextureSpec},
};

/// The part that holds the faces where wood was cut or broke.
pub(crate) const PART: &str = "cut";
/// The way a tree falls is drawn from a generator of its own, seeded by this and the
/// seed, so that it is the same for every level and every kind of remains.
const REMAINS_SEED: u64 = 0x0052_454d_4149_4e53;
/// How far what lies on the ground sinks into it, metres. Wood that would reach deeper
/// broke off under the weight.
const BURY: f32 = 0.03;
/// How far the crown of a felled tree holds its trunk up, as a share of the angle that
/// would keep every branch under the trunk whole: the rest broke when it hit the
/// ground. A fallen trunk, long dead, lies flat: its limbs gave way under it.
const PROPPED: f32 = 0.5;
/// The steepest a fallen trunk lies, radians.
const STEEPEST: f32 = 0.35;
/// A limb that breaks off a fallen trunk leaves a stub this many times as long as it is
/// thick, if it is at least `STUB_FROM` of the thinnest wood the trunk keeps.
const STUB: f32 = 4.0;
const STUB_FROM: f32 = 0.3;
/// How many ways round its own axis a falling trunk is tried in, to land on its
/// flattest side.
const ROLLS: u32 = 12;
/// What reaches lower than this, metres, stands on the ground. The tests use the same
/// height and a little more.
const GROUND: f32 = 0.01;
/// The colour of fresh wood where it is cut.
const SAPWOOD: Rgb = [0.84, 0.7, 0.5];
/// How far a fallen trunk has sunk into the ground once it has lain for long, as a
/// share of its radius.
const SINKS: f32 = 0.4;
/// How thick the layer is that the crown of a falling tree is pressed into against
/// the ground, as a share of the height it stood.
const LAYER: f32 = 0.015;
/// How far what is pressed into that layer is pushed aside, as a share of how far it
/// is pushed up.
const SPREAD: f32 = 0.7;
/// The colour leaves wither to.
const WITHERED: Rgb = [0.42, 0.27, 0.11];

/// Where what fell lies: worked out once from the full plant and kept for its levels
/// of detail, so that every level lies the same way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    /// Moves what was above the cut from where it stood to where it lies; the identity
    /// for a stump, where nothing lies.
    pub(crate) lay: Affine3A,
    /// The height of the standing plant, metres.
    pub(crate) standing: f32,
    /// The height of the full plant's remains, metres.
    pub(crate) height: f32,
}

/// What is left of a plant, cut from its parts grown standing.
pub(crate) struct Cut {
    pub(crate) parts: Vec<Part>,
    /// The rings of every limb of wood that is left, see `Plant::wood`.
    pub(crate) wood: Vec<Vec<(Vec3, f32)>>,
    pub(crate) pose: Pose,
}

/// Cuts `parts` and `wood`, the meshes and limbs of a plant `standing` metres tall, down
/// to what `w.remains` leaves of them. `pose` is the full plant's, for a lower level.
pub(crate) fn cut(
    parts: Vec<Part>,
    wood: Vec<Vec<(Vec3, f32)>>,
    w: &Wood,
    seed: u32,
    standing: f32,
    given: Option<Pose>,
) -> Cut {
    let h = w.cut.max(0.0);
    let (centre, radius) = trunk_at(&wood, h).unwrap_or((Vec3::new(0.0, h, 0.0), 0.05));
    let fallen = w.remains == Remains::Fallen;
    let years = w.years.max(0.0);
    let towards = falls_towards(seed);
    // Wood thinner than this broke off or rotted away: on a fallen trunk always, the
    // more the longer it lies, and on a felled tree from its second year on.
    let thinnest = match w.remains {
        Remains::Fallen => w.thinnest * (1.0 + 0.15 * years.min(10.0)),
        Remains::Felled => w.thinnest * smoothstep(1.0, 4.0, years),
        Remains::Standing | Remains::Stump => 0.0,
    }
    .max(0.0)
        * radius;
    let thinnest = (thinnest > 0.0).then_some(thinnest);
    // What lies sinks into the ground over the years.
    let bury = BURY + radius * SINKS * smoothstep(1.0, 15.0, years);
    let bark = parts
        .iter()
        .find_map(|p| match p.material.texture {
            TextureSpec::Bark { color, .. } => Some(color),
            _ => None,
        })
        .unwrap_or([0.35, 0.28, 0.2]);
    let material = end_grain(bark, seed, years);
    // The face where the trunk parted, and where thin wood broke off it.
    let parted = Shape {
        broken: w.face == Face::Broken,
        years,
        seed,
        hinge: towards,
    };
    let snapped = Shape {
        broken: true,
        hinge: Vec3::ZERO,
        ..parted
    };

    // Where what falls comes to lie, from its limbs (the same at every level).
    let (wood_below, mut wood_above) = split_rings(&wood, h);
    if let Some(thinnest) = thinnest {
        wood_above = thin_rings(&wood_above, thinnest);
    }
    let pose = match w.remains {
        Remains::Standing | Remains::Stump => None,
        Remains::Felled | Remains::Fallen => Some(given.map_or_else(
            || {
                // The crown holds a felled tree up until it rots under it.
                let propped = if fallen {
                    0.0
                } else {
                    PROPPED * (1.0 - smoothstep(0.0, 4.0, years))
                };
                let at = Footing {
                    centre,
                    radius,
                    towards,
                    bury,
                };
                lay(&wood_above, at, propped)
            },
            |p| p.lay,
        )),
    };

    let mut parts = parts;
    // Leaves, flowers and fruits wither in the first year and drop, and so do the
    // twigs and cones that are not limbs of their own; a fallen trunk has lain for
    // longer than that.
    if fallen || years >= 1.0 {
        parts.retain(|p| is_bark(p) && p.mesh.tube_layout().next().is_some());
    } else if years > 0.0 {
        for part in &mut parts {
            wither(&mut part.material.texture, years);
        }
    }
    // The crown gives way where it hits the ground.
    if let Some(pose) = pose {
        let crush = Crush::new(pose, standing, centre, radius, h);
        for part in &mut parts {
            crush.mesh(&mut part.mesh);
        }
        wood_above = wood_above.iter().map(|limb| crush.rings(limb)).collect();
    }
    // Thin wood broke off, each limb ending where it broke.
    if let (Some(thinnest), Some(pose)) = (thinnest, pose) {
        let mut ends = MeshData::default();
        let broke = Break {
            thinnest,
            level: h,
            trunk: radius,
            stump: !fallen,
            lay: pose,
            bury,
            shape: snapped,
        };
        for part in parts.iter_mut().filter(|p| is_bark(p)) {
            broke.strip(&mut part.mesh, &mut ends);
        }
        parts.push(Part {
            name: PART,
            mesh: ends,
            material: material.clone(),
        });
    }

    // Everything is split at the cut.
    let mut stump = Vec::with_capacity(parts.len() + 1);
    let mut log = Vec::with_capacity(parts.len() + 1);
    let mut crossings = Vec::new();
    for part in parts {
        let Part {
            name,
            mut mesh,
            material,
        } = part;
        let (below_share, above_share) = shares(&mesh, h, thinnest);
        let volume = mesh.volume;
        let all = std::mem::take(&mut mesh.indices);
        let (below, above, segments) = split(&mut mesh, &all, Plane::level(h));
        if matches!(material.texture, TextureSpec::Bark { .. }) {
            crossings.extend(segments);
        }
        let mut low = mesh.clone();
        low.indices = below;
        low.volume = volume * below_share;
        low.compact();
        mesh.indices = above;
        mesh.volume = volume * above_share;
        mesh.compact();
        stump.push(Part {
            name,
            mesh: low,
            material: material.clone(),
        });
        log.push(Part {
            name,
            mesh,
            material,
        });
    }
    // The faces where it parted: up on the stump, down on what falls.
    let mut top = MeshData::default();
    let mut bottom = MeshData::default();
    for face in loops(&crossings) {
        cap(&mut top, &face, Vec3::Y, parted, None);
        cap(&mut bottom, &face, Vec3::NEG_Y, parted, None);
    }
    stump.push(Part {
        name: PART,
        mesh: top,
        material: material.clone(),
    });
    log.push(Part {
        name: PART,
        mesh: bottom,
        material,
    });

    // What is below the cut but not joined to the ground through the stump hangs from
    // above it (the leaves of a weeping tree, a branch below the cut that leaves the
    // trunk above it) and goes with what falls. Only wood stands on the ground: a leaf
    // that reaches down to it hangs all the same. And leaves grow on twigs: one that
    // touches the trunk hangs there from above.
    let wooden: Vec<bool> = stump.iter().map(|p| is_bark(p) || p.name == PART).collect();
    let meshes: Vec<&MeshData> = stump.iter().map(|p| &p.mesh).collect();
    let holds: Vec<Hold> = wooden
        .iter()
        .map(|&w| if w { Hold::Ground } else { Hold::Nothing })
        .collect();
    let mut joined = grounded(&meshes, &holds, tolerance(standing));
    let leafy: Vec<usize> = (0..stump.len()).filter(|&i| !wooden[i]).collect();
    if !leafy.is_empty() {
        // The twigs that stand, without the trunk.
        let mut twigs = MeshData::default();
        for (part, joined) in stump.iter().zip(&joined).filter(|(p, _)| is_bark(p)) {
            let mut own = part.mesh.clone();
            let keep: Vec<bool> = own
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .zip(joined)
                .map(|(t, &j)| {
                    let c = t
                        .iter()
                        .map(|&i| Vec3::from_array(own.positions[i as usize]))
                        .sum::<Vec3>()
                        / 3.0;
                    j && (c - centre).with_y(0.0).length() > radius * 1.3
                })
                .collect();
            own.indices = sort(&own.indices, &keep).0;
            twigs.append(&own);
        }
        let mut meshes = vec![&twigs];
        meshes.extend(leafy.iter().map(|&i| &stump[i].mesh));
        let mut holds = vec![Hold::Always];
        holds.extend(leafy.iter().map(|_| Hold::Nothing));
        let held = grounded(&meshes, &holds, tolerance(standing));
        for (&i, held) in leafy.iter().zip(held.into_iter().skip(1)) {
            joined[i] = held;
        }
    }
    for ((low, high), joined) in stump.iter_mut().zip(&mut log).zip(joined) {
        let (keep, hangs) = sort(&low.mesh.indices, &joined);
        let mut moved = low.mesh.clone();
        moved.indices = hangs;
        moved.volume = 0.0;
        moved.compact();
        high.mesh.append(&moved);
        low.mesh.indices = keep;
        low.mesh.compact();
    }

    let (mut parts, mut wood) = match pose {
        None => (stump, wood_below),
        Some(pose) => {
            for part in &mut log {
                let mesh = &mut part.mesh;
                place(mesh, pose);
                // Wood that would reach deep into the ground broke off there.
                let all = std::mem::take(&mut mesh.indices);
                let (_, above, _) = split(mesh, &all, Plane::level(-bury));
                mesh.indices = above;
                mesh.compact();
            }
            let above = ground_rings(&place_rings(&wood_above, pose), bury);
            if fallen {
                (log, above)
            } else {
                stump.extend(log);
                let mut rings = wood_below;
                rings.extend(above);
                (stump, rings)
            }
        }
    };

    // Nothing may lie or stand on its own: what touches nothing that reaches the
    // ground is gone. How near is near enough to touch goes by the height of what is
    // left (on a lower level, no more than the full plant's), so once something is
    // gone, the rest is looked at again.
    let limit = given.map_or(f32::INFINITY, |p| p.height);
    let top = |parts: &[Part]| {
        parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter())
            .map(|p| p[1])
            .fold(0.0f32, f32::max)
    };
    let mut height = f32::INFINITY;
    loop {
        let now = top(&parts);
        if now >= height {
            break;
        }
        height = now;
        let meshes: Vec<&MeshData> = parts.iter().map(|p| &p.mesh).collect();
        let joined = grounded(
            &meshes,
            &vec![Hold::Ground; meshes.len()],
            tolerance(height.min(limit)),
        );
        let mut gone = false;
        for (part, joined) in parts.iter_mut().zip(joined) {
            if joined.iter().all(|&j| j) {
                continue;
            }
            let (keep, _) = sort(&part.mesh.indices, &joined);
            part.mesh.indices = keep;
            part.mesh.compact();
            gone = true;
        }
        if !gone {
            break;
        }
    }
    for part in &mut parts {
        // Remains don't move in the wind.
        for w in &mut part.mesh.wind {
            w[1] = 0.0;
            w[2] = 0.0;
        }
        part.mesh.limb.fill([0.0; 6]);
        // Dead bark weathers.
        if let TextureSpec::Bark {
            style, color, seed, ..
        } = part.material.texture
            && years > 0.0
        {
            part.material.texture = TextureSpec::Deadwood {
                style,
                color,
                seed,
                years,
            };
        }
    }
    wood.retain(|limb| limb.len() > 1);

    // Parts of one name and material become one again.
    let mut merged: Vec<Part> = Vec::new();
    for part in parts {
        if part.mesh.is_empty() {
            continue;
        }
        match merged
            .iter_mut()
            .find(|m| m.name == part.name && m.material == part.material)
        {
            Some(m) => m.mesh.append(&part.mesh),
            None => merged.push(part),
        }
    }
    let height = given.map_or_else(|| top(&merged), |p| p.height);
    Cut {
        parts: merged,
        wood,
        pose: Pose {
            lay: pose.unwrap_or(Affine3A::IDENTITY),
            standing,
            height,
        },
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The way the plant of `seed` falls, level.
fn falls_towards(seed: u32) -> Vec3 {
    let mut rng = Rng::new(seed as u64 ^ REMAINS_SEED);
    let heading = rng.f32() * TAU;
    Vec3::new(heading.cos(), 0.0, heading.sin())
}

/// Turns the colours of leaves and blades towards brown, as they wither for `years`
/// (less than one) on a felled tree.
fn wither(texture: &mut TextureSpec, years: f32) {
    let t = smoothstep(0.0, 0.7, years);
    let brown = |c: &mut Rgb| *c = std::array::from_fn(|k| c[k] + (WITHERED[k] - c[k]) * t);
    match texture {
        TextureSpec::Leaf { color, accent, .. } => {
            brown(color);
            brown(accent);
        }
        TextureSpec::Blade { base, tip, .. } => {
            brown(base);
            brown(tip);
        }
        _ => {}
    }
}

/// How the crown of a falling tree gives way where it hits the ground: what would go
/// into the ground is pressed into a thin layer on it and pushed aside. Leaves and
/// twigs give way all the way, limbs less the thicker they are, and the trunk and its
/// thick limbs not at all: they break instead.
struct Crush {
    lay: Affine3A,
    back: Affine3A,
    /// Where the foot of the trunk lies, and the way the trunk lies along the ground.
    foot: Vec3,
    axis: Vec3,
    layer: f32,
    trunk: f32,
    /// The cut, and how far above it the crush comes in full, metres up the plant
    /// that stood: the foot of what falls lies on the stump's side and keeps its shape.
    level: f32,
    ramp: f32,
}

impl Crush {
    fn new(lay: Affine3A, standing: f32, centre: Vec3, trunk: f32, level: f32) -> Self {
        let along = lay.transform_vector3(Vec3::Y);
        Self {
            lay,
            back: lay.inverse(),
            foot: lay.transform_point3(centre),
            axis: Vec3::new(along.x, 0.0, along.z).normalize_or(Vec3::X),
            layer: (standing * LAYER).clamp(0.03, 0.3),
            trunk: trunk.max(1e-4),
            level,
            ramp: (standing * 0.1).max(0.3),
        }
    }

    /// How far wood of `radius` gives way, 0 to 1.
    fn flex(&self, radius: f32) -> f32 {
        1.0 - smoothstep(0.15, 0.45, radius / self.trunk)
    }

    /// Where the point `p` of the standing plant, which gives way by `flex`, goes, so
    /// that it lies where `lay` takes it once crushed.
    fn moved(&self, p: Vec3, flex: f32) -> Vec3 {
        let give = flex * smoothstep(self.level, self.level + self.ramp, p.y);
        if give <= 0.0 {
            return p;
        }
        let q = self.lay.transform_point3(p);
        let x = q.y / self.layer;
        if x > 12.0 {
            return p;
        }
        // Up into the layer: far below the ground goes to the ground, high above it
        // stays where it is.
        let lift = (self.layer * x.exp().ln_1p() - q.y) * give;
        let off = q - self.foot;
        let side = off - self.axis * off.dot(self.axis);
        let side = Vec3::new(side.x, 0.0, side.z);
        let aside = side / (side.length() + self.layer);
        self.back
            .transform_point3(q + (Vec3::Y + aside * SPREAD) * lift)
    }

    fn mesh(&self, mesh: &mut MeshData) {
        let mut flex = vec![1.0f32; mesh.positions.len()];
        for (first, ring, path) in mesh.tube_layout() {
            for (k, &(_, r)) in path.iter().enumerate() {
                let start = (first + ring * k as u32) as usize;
                flex[start..start + ring as usize].fill(self.flex(r));
            }
            // The vertex that closes the end.
            let end = (first + ring * path.len() as u32) as usize;
            if let (Some(f), Some(&(_, r))) = (flex.get_mut(end), path.last()) {
                *f = self.flex(r);
            }
        }
        // What is joined to the stump stays where it was, so that the stump is the same
        // whether or not the tree beside it has fallen.
        for t in mesh.indices.as_chunks::<3>().0.iter() {
            if t.iter()
                .any(|&i| mesh.positions[i as usize][1] < self.level)
            {
                for &i in t {
                    flex[i as usize] = 0.0;
                }
            }
        }
        for (p, &f) in mesh.positions.iter_mut().zip(&flex) {
            *p = self.moved(Vec3::from_array(*p), f).to_array();
        }
        for path in mesh.tube_paths_mut() {
            for (c, r) in path.iter_mut() {
                *c = self.moved(*c, self.flex(*r));
            }
        }
    }

    fn rings(&self, limb: &[(Vec3, f32)]) -> Vec<(Vec3, f32)> {
        limb.iter()
            .map(|&(c, r)| (self.moved(c, self.flex(r)), r))
            .collect()
    }
}

/// How near two triangles have to be to touch, for a plant `height` metres tall: as in
/// the tests.
fn tolerance(height: f32) -> f32 {
    0.0005 + height * 0.0005
}

fn is_bark(part: &Part) -> bool {
    matches!(part.material.texture, TextureSpec::Bark { .. })
}

/// The material of the cut faces of wood with `bark` round it, cut `years` ago.
fn end_grain(bark: Rgb, seed: u32, years: f32) -> MaterialSpec {
    let wood = std::array::from_fn(|k| SAPWOOD[k] * 0.85 + bark[k] * 0.15);
    MaterialSpec {
        texture: TextureSpec::EndGrain {
            wood,
            bark,
            seed,
            years,
        },
        roughness: 0.85,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// The centre and radius of the thickest limb where it passes the level `y`.
fn trunk_at(wood: &[Vec<(Vec3, f32)>], y: f32) -> Option<(Vec3, f32)> {
    let mut best: Option<(Vec3, f32)> = None;
    for limb in wood {
        for pair in limb.windows(2) {
            let ((p, rp), (q, rq)) = (pair[0], pair[1]);
            if (p.y - y) * (q.y - y) > 0.0 || p.y == q.y {
                continue;
            }
            let t = ((y - p.y) / (q.y - p.y)).clamp(0.0, 1.0);
            let (centre, radius) = (p.lerp(q, t), rp + (rq - rp) * t);
            if best.is_none_or(|(_, r)| radius > r) {
                best = Some((centre, radius));
            }
        }
    }
    best
}

/// The shares of the volume of `mesh` below and above the level `y`, from its tubes,
/// leaving out the wood thinner than `thinnest`. A mesh without tubes is shared by
/// area.
fn shares(mesh: &MeshData, y: f32, thinnest: Option<f32>) -> (f32, f32) {
    let (mut total, mut below, mut above) = (0.0f32, 0.0f32, 0.0f32);
    for (_, _, path) in mesh.tube_layout() {
        let stop = thinnest
            .and_then(|t| path.iter().position(|(_, r)| *r < t))
            .unwrap_or(path.len());
        for (k, pair) in path.windows(2).enumerate() {
            let ((p, rp), (q, rq)) = (pair[0], pair[1]);
            let volume = (q - p).length() * (rp * rp + rp * rq + rq * rq);
            total += volume;
            let low = if p.y < y && q.y < y {
                1.0
            } else if p.y >= y && q.y >= y {
                0.0
            } else if p.y < y {
                (y - p.y) / (q.y - p.y)
            } else {
                (y - q.y) / (p.y - q.y)
            };
            below += volume * low;
            // Only what is above the cut breaks off.
            if k + 1 < stop {
                above += volume * (1.0 - low);
            }
        }
    }
    if total > 0.0 {
        return (below / total, above / total);
    }
    let (mut total, mut below) = (0.0f32, 0.0f32);
    for t in mesh.indices.as_chunks::<3>().0.iter() {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
        let area = (b - a).cross(c - a).length();
        total += area;
        if (a.y + b.y + c.y) / 3.0 < y {
            below += area;
        }
    }
    if total > 0.0 {
        (below / total, 1.0 - below / total)
    } else {
        (0.0, 1.0)
    }
}

/// The points `p` with `normal · p = offset`; below it is where `normal · p` is less.
#[derive(Clone, Copy)]
struct Plane {
    normal: Vec3,
    offset: f32,
}

impl Plane {
    /// The level `y` above the ground.
    fn level(y: f32) -> Self {
        Self {
            normal: Vec3::Y,
            offset: y,
        }
    }
}

/// Splits the triangles `indices` of `mesh` at `plane` into those below and those
/// above, adding a vertex where an edge crosses it. Also gives the segments in which
/// the plane cuts the surface.
fn split(
    mesh: &mut MeshData,
    indices: &[u32],
    plane: Plane,
) -> (Vec<u32>, Vec<u32>, Vec<[Vec3; 2]>) {
    let (mut below, mut above, mut segments) = (Vec::new(), Vec::new(), Vec::new());
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in indices.as_chunks::<3>().0.iter() {
        let height = |mesh: &MeshData, i: u32| {
            plane
                .normal
                .dot(Vec3::from_array(mesh.positions[i as usize]))
                - plane.offset
        };
        let low = [t[0], t[1], t[2]].map(|i| height(mesh, i) < 0.0);
        if low.iter().all(|&l| l) {
            below.extend_from_slice(t);
            continue;
        }
        if !low.iter().any(|&l| l) {
            above.extend_from_slice(t);
            continue;
        }
        let (mut under, mut over, mut crossing) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if low[k] {
                under.push(a);
            } else {
                over.push(a);
            }
            if low[k] != low[(k + 1) % 3] {
                // One vertex for the edge, whichever triangle meets it first, so that
                // both sides of it are cut at exactly the same place.
                let key = (a.min(b), a.max(b));
                let x = match edges.get(&key) {
                    Some(&x) => x,
                    None => {
                        let (da, db) = (height(mesh, key.0), height(mesh, key.1));
                        let x = mesh.between(key.0, key.1, da / (da - db));
                        edges.insert(key, x);
                        x
                    }
                };
                under.push(x);
                over.push(x);
                crossing.push(x);
            }
        }
        for (polygon, out) in [(&under, &mut below), (&over, &mut above)] {
            for k in 1..polygon.len() - 1 {
                out.extend_from_slice(&[polygon[0], polygon[k], polygon[k + 1]]);
            }
        }
        if let [a, b] = crossing[..] {
            segments.push([a, b].map(|i| Vec3::from_array(mesh.positions[i as usize])));
        }
    }
    (below, above, segments)
}

/// The closed outlines the segments make, each as its corners in order.
fn loops(segments: &[[Vec3; 2]]) -> Vec<Vec<Vec3>> {
    let key = |p: Vec3| (p * 1.0e5).round().as_ivec3().to_array();
    let mut ends: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        if key(s[0]) != key(s[1]) {
            ends.entry(key(s[0])).or_default().push(i);
            ends.entry(key(s[1])).or_default().push(i);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for first in 0..segments.len() {
        if used[first] || key(segments[first][0]) == key(segments[first][1]) {
            continue;
        }
        used[first] = true;
        let start = key(segments[first][0]);
        let mut points = vec![segments[first][0], segments[first][1]];
        let mut at = segments[first][1];
        let closed = loop {
            if key(at) == start {
                break true;
            }
            let next = ends
                .get(&key(at))
                .and_then(|list| list.iter().copied().find(|&i| !used[i]));
            let Some(next) = next else {
                break false;
            };
            used[next] = true;
            let [a, b] = segments[next];
            at = if key(a) == key(at) { b } else { a };
            points.push(at);
        };
        if closed && points.len() > 3 {
            points.pop();
            out.push(points);
        }
    }
    out
}

/// How the face where wood parted is shaped.
#[derive(Clone, Copy)]
struct Shape {
    /// Splintered rather than sawn flat.
    broken: bool,
    /// How long ago it parted: splinters wear down and the heart rots out.
    years: f32,
    seed: u32,
    /// The side where the last of the wood tore, which stands highest; zero for none.
    hinge: Vec3,
}

impl Shape {
    /// How far the face stands out of the wood, as a share of its radius, at `turn` of
    /// the way round it and `out` of the way from its middle to its edge (where it is
    /// 0, to meet the bark). `hinge` is the turn of the hinge, if there is one.
    fn height(&self, turn: f32, out: f32, hinge: Option<f32>, seed: u32) -> f32 {
        let mut h = 0.0;
        if self.broken {
            let tall = hinge.map_or(0.6, |at| {
                let c = ((turn - at) * TAU).cos().max(0.0);
                0.25 + 0.9 * c * c
            });
            // Splinters, narrow and of every height, on a torn surface that rises and
            // falls round the face; they wear down in the first years.
            let torn = wave(turn, 9, seed, true);
            let narrow = wave(turn + out * 0.03, 37, seed + 1, false).powi(3);
            let splinters = 0.2 + 0.4 * torn + 0.7 * narrow * (0.4 + 0.6 * torn);
            let worn = 1.0 - 0.5 * smoothstep(1.0, 8.0, self.years);
            // Nothing stands where the heart has rotted out.
            let rot = smoothstep(2.0, 12.0, self.years);
            let reach = 0.1 + 0.6 * rot;
            let sound =
                1.0 - smoothstep(0.0, 0.15, rot) * (1.0 - smoothstep(0.6 * reach, reach, out));
            h += tall * splinters * worn * sound * (1.0 - out * out).max(0.0).powf(0.7);
        }
        h + self.hollow(out)
    }

    /// How deep the heart has rotted at `out` of the way from the middle to the edge,
    /// as a share of the radius (0 or less).
    fn hollow(&self, out: f32) -> f32 {
        let rot = smoothstep(2.0, 12.0, self.years);
        let reach = 0.1 + 0.6 * rot;
        if rot > 0.0 && out < reach {
            -0.5 * rot * (1.0 - (out / reach).powi(2))
        } else {
            0.0
        }
    }
}

/// A noise from 0 to 1 that goes once round over `turn` from 0 to 1, with `cells`
/// bumps, `smooth` or sharp.
fn wave(turn: f32, cells: u32, seed: u32, smooth: bool) -> f32 {
    let x = turn.rem_euclid(1.0) * cells as f32;
    let i = x.floor() as u32;
    let f = x - i as f32;
    let at = |i: u32| {
        let mut v = (i % cells).wrapping_mul(0x9e37_79b1) ^ seed.wrapping_mul(0x85eb_ca6b);
        v ^= v >> 15;
        v = v.wrapping_mul(0x2c1b_3c6d);
        v ^= v >> 12;
        (v & 0xffff) as f32 / 65535.0
    };
    let f = if smooth { f * f * (3.0 - 2.0 * f) } else { f };
    at(i) + (at(i + 1) - at(i)) * f
}

/// Closes the outline `points` with a face that looks towards `facing`, the growth
/// rings of the end grain centred on it, shaped as `shape` says. A limb's `radius` there
/// says how fine its splinters are: the outline is a little wider or narrower at every
/// level of detail, and a lower level must not get the finer ones.
fn cap(out: &mut MeshData, points: &[Vec3], facing: Vec3, shape: Shape, radius: Option<f32>) {
    let centre = points.iter().copied().sum::<Vec3>() / points.len() as f32;
    let reach = points
        .iter()
        .map(|p| p.distance(centre))
        .fold(0.0f32, f32::max);
    if reach < 1e-5 {
        return;
    }
    let across = perpendicular(facing);
    let up = facing.cross(across);
    let still = Wind::new(0.0, 0.0, 0.0);
    let uv = |p: Vec3| {
        let d = (p - centre) / (2.0 * reach);
        Vec2::new(0.5 + d.dot(across), 0.5 + d.dot(up))
    };
    // The points go round the way the face looks.
    let turning: f32 = (0..points.len())
        .map(|k| {
            (points[k] - centre)
                .cross(points[(k + 1) % points.len()] - centre)
                .dot(facing)
        })
        .sum();
    let mut rim: Vec<Vec3> = points.to_vec();
    if turning < 0.0 {
        rim.reverse();
    }
    if !shape.broken && shape.years < 2.0 {
        // Flat.
        let middle = out.vertex(centre, facing, uv(centre), still);
        let corners: Vec<u32> = rim
            .iter()
            .map(|&p| out.vertex(p, facing, uv(p), still))
            .collect();
        for k in 0..corners.len() {
            out.triangle(middle, corners[k], corners[(k + 1) % corners.len()]);
        }
        return;
    }
    // Rings of points in from the edge, raised or sunk as the shape says; on a thick
    // trunk the edge is quartered, so that splinters are narrower than the faces of the
    // bark round them. A thin limb gets less.
    let thick = radius.unwrap_or(reach);
    let fine = thick > 0.1;
    let edge: Vec<Vec3> = (0..rim.len())
        .flat_map(|k| {
            let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
            let parts = if fine { 4 } else { 1 };
            (0..parts).map(move |k| a.lerp(b, k as f32 / parts as f32))
        })
        .collect();
    let seed = shape.seed
        ^ (facing * 5.0)
            .round()
            .as_ivec3()
            .to_array()
            .iter()
            .fold(0u32, |h, &v| h.wrapping_mul(0x0100_0193) ^ v as u32);
    let turn_of = |p: Vec3| {
        let d = p - centre;
        d.dot(up).atan2(d.dot(across)) / TAU + 0.5
    };
    let hinge = (shape.hinge.length_squared() > 0.0).then(|| {
        let d = shape.hinge - facing * shape.hinge.dot(facing);
        d.dot(up).atan2(d.dot(across)) / TAU + 0.5
    });
    let out_to: &[f32] = if fine {
        &[1.0, 0.8, 0.6, 0.4, 0.2]
    } else if thick > 0.04 {
        &[1.0, 0.65, 0.3]
    } else {
        &[1.0, 0.5]
    };
    let rings = out_to.len();
    let grid: Vec<Vec<Vec3>> = out_to
        .iter()
        .map(|&o| {
            edge.iter()
                .map(|&p| {
                    let at = centre + (p - centre) * o;
                    at + facing * reach * shape.height(turn_of(p), o, hinge, seed)
                })
                .collect()
        })
        .collect();
    // The middle is as high as the ring round it, but for the hollow.
    let middle = {
        let last = &grid[rings - 1];
        let sum: f32 = last.iter().map(|p| (*p - centre).dot(facing)).sum();
        let inner = out_to[rings - 1];
        centre
            + facing * (sum / last.len() as f32 + reach * (shape.hollow(0.0) - shape.hollow(inner)))
    };
    // Flat-shaded triangles: splinters are sharp.
    let triangle = |out: &mut MeshData, a: Vec3, b: Vec3, c: Vec3| {
        let normal = (b - a).cross(c - a).normalize_or(facing);
        let v = [a, b, c].map(|p| out.vertex(p, normal, uv(p), still));
        out.triangle(v[0], v[1], v[2]);
    };
    let n = edge.len();
    for r in 0..rings - 1 {
        let (outer, inner) = (&grid[r], &grid[r + 1]);
        for k in 0..n {
            let j = (k + 1) % n;
            triangle(out, outer[k], outer[j], inner[j]);
            triangle(out, outer[k], inner[j], inner[k]);
        }
    }
    let inner = &grid[rings - 1];
    for k in 0..n {
        triangle(out, inner[k], inner[(k + 1) % n], middle);
    }
}

/// How wood broke off what fell: what is left of each tube of its wood.
struct Break {
    /// Wood thinner than this rotted or broke off, metres.
    thinnest: f32,
    /// Where the trunk parted from its stump, metres above the ground.
    level: f32,
    /// The radius of the trunk there, which tells the trunk from its limbs.
    trunk: f32,
    /// Whether the stump stays: then nothing below the cut breaks.
    stump: bool,
    /// Where it lies, and how deep into the ground.
    lay: Affine3A,
    bury: f32,
    /// The faces where wood broke off.
    shape: Shape,
}

/// What is left of one tube of what fell.
enum Left {
    Whole,
    /// Its rings up to `ring` (included), broken across at `point` square to `along`.
    At {
        ring: usize,
        point: Vec3,
        along: Vec3,
    },
    Nothing,
}

impl Break {
    /// What is left of the tube along `path`.
    fn left(&self, path: &[(Vec3, f32)]) -> Left {
        // The part that stays with the stump goes with it anyway.
        if path.iter().all(|(c, _)| c.y < self.level) {
            return Left::Whole;
        }
        let trunk = path.windows(2).any(|pair| {
            let ((p, rp), (q, rq)) = (pair[0], pair[1]);
            if (p.y - self.level) * (q.y - self.level) > 0.0 || p.y == q.y {
                return false;
            }
            let t = ((self.level - p.y) / (q.y - p.y)).clamp(0.0, 1.0);
            rp + (rq - rp) * t > self.trunk * 0.5
        });
        // A limb besides the trunk that starts below the cut belongs to the stump up to
        // it. On a felled tree it breaks only clear above the cut, so that the stump is
        // the stump on its own; what lies of it is cut off by the ground.
        let rooted = self.stump && !trunk && path[0].0.y < self.level;
        // A limb that would reach into the ground where the trunk lies broke under it.
        let crushed = !trunk
            && !rooted
            && path.iter().any(|(c, r)| {
                c.y >= self.level && self.lay.transform_point3(*c).y - r < -self.bury
            });
        let thin = if rooted {
            // The two rings before the break are clear of the cut, so the triangles the
            // break cuts across (see `strip`) are too.
            (2..path.len()).find(|&k| {
                path[k].1 < self.thinnest
                    && path[k - 2..k].iter().all(|(c, r)| c.y - r >= self.level)
            })
        } else {
            path.iter().position(|(_, r)| *r < self.thinnest)
        };
        let foot = path[0].1;
        if crushed || thin.is_some_and(|k| k <= 1) {
            if foot < self.thinnest * STUB_FROM || path.len() < 2 {
                return Left::Nothing;
            }
            // A stub, as long as a few times its thickness.
            let length: f32 = path.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
            let along = (path[1].0 - path[0].0).normalize_or(Vec3::Y);
            let reach = (foot * STUB).min(length * 0.6);
            let point = path[0].0 + along * reach;
            let ring = path
                .iter()
                .position(|(c, _)| (*c - path[0].0).dot(along) > reach)
                .unwrap_or(path.len() - 1)
                .max(1);
            return Left::At { ring, point, along };
        }
        match thin {
            // Broken where it is as thin as that, between two rings.
            Some(k) => {
                let ((p, rp), (q, rq)) = (path[k - 1], path[k]);
                let t = ((rp - self.thinnest) / (rp - rq).max(1e-9)).clamp(0.0, 1.0);
                Left::At {
                    ring: k,
                    point: p.lerp(q, t),
                    along: (q - p).normalize_or(Vec3::Y),
                }
            }
            None => Left::Whole,
        }
    }

    /// Takes off the tubes and spikes of `mesh` what broke off them, and closes each tube
    /// where it now ends with a face in `ends`.
    fn strip(&self, mesh: &mut MeshData, ends: &mut MeshData) {
        let tubes: Vec<(u32, u32, Vec<(Vec3, f32)>)> = mesh
            .tube_layout()
            .map(|(first, ring, path)| (first, ring, path.to_vec()))
            .collect();
        let mut gone = vec![false; mesh.positions.len()];
        let mut tube_of = vec![usize::MAX; mesh.positions.len()];
        let mut breaks = HashMap::new();
        for (t, (first, ring, path)) in tubes.iter().enumerate() {
            // The rings, and the vertex that closes the end.
            let (first, end) = (
                *first as usize,
                (first + ring * path.len() as u32 + 1) as usize,
            );
            tube_of[first..end].fill(t);
            match self.left(path) {
                Left::Whole => {}
                Left::At {
                    ring: k,
                    point,
                    along,
                } => {
                    // Beyond the ring after the break nothing is left; up to it the
                    // tube is cut across.
                    gone[(first + *ring as usize * (k + 1)).min(end)..end].fill(true);
                    // Only the rings round the break are cut across: a limb that curves
                    // back keeps its wood further down whole.
                    let near = (first + *ring as usize * k.saturating_sub(1)) as u32;
                    breaks.insert(t, (point, along, near, path[k - 1].1));
                }
                Left::Nothing => gone[first..end].fill(true),
            }
        }
        // Short shoots go whole. The part that stays with the stump goes with it.
        for (range, foot) in &mesh.spikes {
            let range = range.start as usize..range.end as usize;
            let above = mesh.positions[range.clone()]
                .iter()
                .any(|p| p[1] >= self.level);
            if *foot < self.thinnest && above {
                gone[range].fill(true);
            }
        }
        let (mut rest, mut broken): (Vec<u32>, HashMap<usize, Vec<u32>>) =
            (Vec::new(), HashMap::new());
        for t in mesh.indices.as_chunks::<3>().0.iter() {
            if t.iter().any(|&i| gone[i as usize]) {
                continue;
            }
            let owner = tube_of[t[0] as usize];
            if breaks
                .get(&owner)
                .is_some_and(|&(_, _, near, _)| t.iter().any(|&i| i >= near))
                && t.iter().all(|&i| tube_of[i as usize] == owner)
            {
                broken.entry(owner).or_default().extend_from_slice(t);
            } else {
                rest.extend_from_slice(t);
            }
        }
        let mut owners: Vec<usize> = broken.keys().copied().collect();
        owners.sort_unstable();
        for t in owners {
            let (point, along, _, radius) = breaks[&t];
            let plane = Plane {
                normal: along,
                offset: along.dot(point),
            };
            let (kept, _, segments) = split(mesh, &broken[&t], plane);
            rest.extend(kept);
            for face in loops(&segments) {
                cap(ends, &face, along, self.shape, Some(radius));
            }
        }
        mesh.indices = rest;
    }
}

/// The triangles of `indices` for which `keep` is true, and the others.
fn sort(indices: &[u32], keep: &[bool]) -> (Vec<u32>, Vec<u32>) {
    let (mut kept, mut left) = (Vec::new(), Vec::new());
    for (t, &k) in indices.as_chunks::<3>().0.iter().zip(keep) {
        if k {
            kept.extend_from_slice(t);
        } else {
            left.extend_from_slice(t);
        }
    }
    (kept, left)
}

/// Moves `mesh` by `lay`.
fn place(mesh: &mut MeshData, lay: Affine3A) {
    for p in &mut mesh.positions {
        *p = lay.transform_point3(Vec3::from_array(*p)).to_array();
    }
    for n in &mut mesh.normals {
        *n = lay
            .transform_vector3(Vec3::from_array(*n))
            .normalize_or(Vec3::Y)
            .to_array();
    }
}

/// Where the trunk of what falls stands before it falls, and where it falls to.
struct Footing {
    /// The middle of the trunk at the cut, and its radius there.
    centre: Vec3,
    radius: f32,
    /// The way it falls.
    towards: Vec3,
    /// How deep it lies in the ground.
    bury: f32,
}

/// Where what is above the cut comes to lie when it falls. It is turned about its own
/// axis to land with its weight lowest, and it lies with the foot of the trunk in the
/// ground beside the stump, held up by the branches under it as far as `propped` says
/// (see [`PROPPED`]).
fn lay(limbs: &[Vec<(Vec3, f32)>], at: Footing, propped: f32) -> Affine3A {
    let Footing {
        centre,
        radius,
        towards,
        bury,
    } = at;
    let fall = Quat::from_rotation_arc(Vec3::Y, towards);
    // The foot of the trunk comes down clear of the stump.
    let shift = towards * (radius * 1.3 + 0.1);
    // The underside of the trunk, of the coarsest level too: a ring of six faces
    // whose middle lies lower than its corners. What reaches deeper is cut off by the
    // ground.
    let foot = centre + shift - Vec3::Y * radius * (PI / 6.0).cos();
    let drop = Vec3::Y * (-bury - foot.y);
    let foot = foot + drop;
    let rings: Vec<(Vec3, f32)> = limbs.iter().flatten().copied().collect();
    // It rolls over to the side that brings its weight lowest, wood under the ground
    // weighing nothing: that breaks.
    let weight: f32 = rings.iter().map(|(_, r)| r * r).sum::<f32>().max(1e-9);
    let mut best = (f32::INFINITY, Affine3A::IDENTITY);
    for k in 0..ROLLS {
        let roll = Quat::from_rotation_y(k as f32 / ROLLS as f32 * TAU);
        let turn = Affine3A::from_translation(centre + shift + drop)
            * Affine3A::from_quat(fall * roll)
            * Affine3A::from_translation(-centre);
        // How far the trunk has to be raised about its foot for nothing to reach into
        // the ground.
        let mut steepest = 0.0f32;
        for &(p, r) in &rings {
            // The underside of the ring.
            let q = turn.transform_point3(p) - foot - Vec3::Y * r;
            let along = q.dot(towards);
            if along > radius && q.y < 0.0 {
                steepest = steepest.max((-q.y).atan2(along));
            }
        }
        let lift = (steepest * propped).min(STEEPEST);
        let raise = Affine3A::from_translation(foot)
            * Affine3A::from_axis_angle(towards.cross(Vec3::Y), lift)
            * Affine3A::from_translation(-foot);
        let lay = raise * turn;
        let high: f32 = rings
            .iter()
            .map(|&(p, r)| r * r * lay.transform_point3(p).y.max(0.0))
            .sum::<f32>()
            / weight;
        if high < best.0 {
            best = (high, lay);
        }
    }
    best.1
}

/// Every limb split at the level `y`: the pieces below it, and those above.
fn split_rings(
    limbs: &[Vec<(Vec3, f32)>],
    y: f32,
) -> (Vec<Vec<(Vec3, f32)>>, Vec<Vec<(Vec3, f32)>>) {
    let (mut below, mut above) = (Vec::new(), Vec::new());
    for limb in limbs {
        let mut piece: Vec<(Vec3, f32)> = Vec::new();
        let mut low = None;
        for (k, &(p, r)) in limb.iter().enumerate() {
            let here = p.y < y;
            if k > 0 && low != Some(here) {
                let (q, rq) = limb[k - 1];
                let t = ((y - q.y) / (p.y - q.y)).clamp(0.0, 1.0);
                let ring = (q.lerp(p, t), rq + (r - rq) * t);
                piece.push(ring);
                let done = std::mem::replace(&mut piece, vec![ring]);
                if low == Some(true) {
                    below.push(done);
                } else {
                    above.push(done);
                }
            }
            low = Some(here);
            piece.push((p, r));
        }
        match low {
            Some(true) => below.push(piece),
            Some(false) => above.push(piece),
            None => {}
        }
    }
    (below, above)
}

/// Every limb up to its first ring thinner than `thinnest`.
fn thin_rings(limbs: &[Vec<(Vec3, f32)>], thinnest: f32) -> Vec<Vec<(Vec3, f32)>> {
    limbs
        .iter()
        .map(|limb| {
            let end = limb
                .iter()
                .position(|(_, r)| *r < thinnest)
                .unwrap_or(limb.len());
            limb[..end].to_vec()
        })
        .collect()
}

fn place_rings(limbs: &[Vec<(Vec3, f32)>], lay: Affine3A) -> Vec<Vec<(Vec3, f32)>> {
    limbs
        .iter()
        .map(|limb| {
            limb.iter()
                .map(|&(p, r)| (lay.transform_point3(p), r))
                .collect()
        })
        .collect()
}

/// Every limb up to where it goes wholly deeper into the ground than `bury`.
fn ground_rings(limbs: &[Vec<(Vec3, f32)>], bury: f32) -> Vec<Vec<(Vec3, f32)>> {
    limbs
        .iter()
        .map(|limb| {
            let end = limb
                .iter()
                .position(|(p, r)| p.y + r < -bury)
                .unwrap_or(limb.len());
            limb[..end].to_vec()
        })
        .collect()
}

/// What holds a mesh, see [`grounded`].
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    /// The ground, where the mesh reaches it.
    Ground,
    /// Every triangle of it is held.
    Always,
    /// Only what it touches.
    Nothing,
}

/// For every triangle of every mesh, whether it is joined to the ground: its mesh
/// `holds` it there, or it shares a corner with, touches or passes through a triangle
/// that is, `tolerance` metres being near enough to touch. This is the test the tests
/// make for floating parts, without wind.
fn grounded(meshes: &[&MeshData], holds: &[Hold], tolerance: f32) -> Vec<Vec<bool>> {
    let mut resting = Vec::new();
    let mut triangles: Vec<[Vec3; 3]> = Vec::new();
    for (mesh, &rests) in meshes.iter().zip(holds) {
        for t in mesh.indices.as_chunks::<3>().0.iter() {
            triangles
                .push([t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize])));
            resting.push(rests);
        }
    }
    let n = triangles.len() as u32;
    // The last node is the ground.
    let mut parent: Vec<u32> = (0..=n).collect();
    let union = |parent: &mut Vec<u32>, a: u32, b: u32| {
        let (a, b) = (find(parent, a), find(parent, b));
        if a != b {
            parent[a as usize] = b;
        }
    };
    let mut corners: HashMap<[i64; 3], u32> = HashMap::new();
    let mut top = 0.0f32;
    for (i, t) in triangles.iter().enumerate() {
        for p in t {
            let key = p.to_array().map(|v| (v as f64 * 2e5).round() as i64);
            let first = *corners.entry(key).or_insert(i as u32);
            union(&mut parent, i as u32, first);
            top = top.max(p.y);
        }
        let held = match resting[i] {
            Hold::Ground => t.iter().any(|p| p.y < GROUND),
            Hold::Always => true,
            Hold::Nothing => false,
        };
        if held {
            union(&mut parent, i as u32, n);
        }
    }

    // Each triangle goes into a grid whose cells are about its own size and is tested
    // against those of its own grid and of every coarser one.
    let boxes: Vec<(Vec3, Vec3)> = triangles
        .iter()
        .map(|t| {
            (
                t[0].min(t[1]).min(t[2]) - Vec3::splat(tolerance),
                t[0].max(t[1]).max(t[2]) + Vec3::splat(tolerance),
            )
        })
        .collect();
    let finest = (top / 60.0).clamp(0.004, 0.25);
    let level: Vec<usize> = boxes
        .iter()
        .map(|(lo, hi)| {
            let extent = (*hi - *lo).max_element();
            let mut l = 0;
            while finest * ((1u32 << l) as f32) < extent && l < 24 {
                l += 1;
            }
            l
        })
        .collect();
    let levels = level.iter().max().map_or(0, |l| l + 1);
    let cells_of = |i: usize, l: usize| {
        let cell = finest * (1u32 << l) as f32;
        let (lo, hi) = boxes[i];
        let lo = (lo / cell).floor().as_ivec3();
        let hi = (hi / cell).floor().as_ivec3();
        (lo.x..=hi.x).flat_map(move |x| {
            (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| [x, y, z]))
        })
    };
    let mut grids: Vec<HashMap<[i32; 3], Vec<u32>>> = vec![HashMap::new(); levels];
    for i in 0..n as usize {
        for c in cells_of(i, level[i]) {
            grids[level[i]].entry(c).or_default().push(i as u32);
        }
    }
    let overlap = |a: usize, b: usize| {
        let ((alo, ahi), (blo, bhi)) = (boxes[a], boxes[b]);
        alo.cmple(bhi).all() && blo.cmple(ahi).all()
    };
    for a in 0..n as usize {
        for (l, grid) in grids.iter().enumerate().skip(level[a]) {
            for c in cells_of(a, l) {
                let Some(members) = grid.get(&c) else {
                    continue;
                };
                for &b in members {
                    let b = b as usize;
                    if (l == level[a] && b <= a) || !overlap(a, b) {
                        continue;
                    }
                    if find(&mut parent, a as u32) != find(&mut parent, b as u32)
                        && triangles_touch(triangles[a], triangles[b], tolerance)
                    {
                        union(&mut parent, a as u32, b as u32);
                    }
                }
            }
        }
    }
    let ground = find(&mut parent, n);
    let mut out = Vec::with_capacity(meshes.len());
    let mut i = 0u32;
    for mesh in meshes {
        let count = mesh.indices.len() / 3;
        out.push(
            (0..count)
                .map(|k| find(&mut parent, i + k as u32) == ground)
                .collect(),
        );
        i += count as u32;
    }
    out
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

/// Does the segment `p`–`q` pass through the triangle?
fn segment_hits(p: Vec3, q: Vec3, [a, b, c]: [Vec3; 3]) -> bool {
    let (e1, e2, d) = (b - a, c - a, q - p);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = p - a;
    let u = s.dot(h) / det;
    let qv = s.cross(e1);
    let v = d.dot(qv) / det;
    let t = e2.dot(qv) / det;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
}

fn triangles_touch(s: [Vec3; 3], t: [Vec3; 3], tolerance: f32) -> bool {
    let near = |p: Vec3, tri: [Vec3; 3]| {
        p.distance_squared(closest_on_triangle(p, tri)) <= tolerance * tolerance
    };
    (0..3).any(|i| near(s[i], t) || near(t[i], s))
        || (0..3)
            .any(|i| segment_hits(s[i], s[(i + 1) % 3], t) || segment_hits(t[i], t[(i + 1) % 3], s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_through_a_tube_is_closed_by_one_face() {
        use crate::meshdata::{Limb, TubePoint};
        let mut mesh = MeshData::default();
        let path: Vec<TubePoint> = (0..5)
            .map(|i| TubePoint {
                pos: Vec3::new(0.0, i as f32 * 0.5, 0.0),
                radius: 0.2,
                sway: 0.0,
                limb: Limb::ZERO,
            })
            .collect();
        mesh.tube(&path, 8, Vec2::ONE, 0.0, 0.0);
        let all = mesh.indices.clone();
        let (below, above, segments) = split(&mut mesh, &all, Plane::level(0.7));
        assert!(!below.is_empty() && !above.is_empty());
        let faces = loops(&segments);
        assert_eq!(faces.len(), 1);
        // Every corner of the face lies on the cut, on the surface of the tube
        for p in &faces[0] {
            assert!((p.y - 0.7).abs() < 1e-5);
            // (where it crosses the diagonal of a side, a little inside the circle).
            let r = Vec3::new(p.x, 0.0, p.z).length();
            let chord = 0.2 * (std::f32::consts::PI / 8.0).cos();
            assert!(r > chord - 1e-3 && r < 0.2 + 1e-3, "{r}");
        }
        let mut top = MeshData::default();
        let sawn = Shape {
            broken: false,
            years: 0.0,
            seed: 1,
            hinge: Vec3::ZERO,
        };
        cap(&mut top, &faces[0], Vec3::Y, sawn, None);
        // The face looks up.
        for t in top.indices.as_chunks::<3>().0.iter() {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(top.positions[i as usize]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }

    #[test]
    fn the_ground_holds_what_touches_it_and_nothing_else() {
        let mut mesh = MeshData::default();
        let still = Wind::default();
        let tri = |m: &mut MeshData, a: Vec3, b: Vec3, c: Vec3| {
            let v = [a, b, c].map(|p| m.vertex(p, Vec3::Y, Vec2::ZERO, still));
            m.triangle(v[0], v[1], v[2]);
        };
        // On the ground, a triangle touching it, and one in the air.
        tri(&mut mesh, Vec3::ZERO, Vec3::X, Vec3::new(0.0, 1.0, 0.0));
        tri(
            &mut mesh,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.5, 1.5, 0.0),
        );
        tri(
            &mut mesh,
            Vec3::new(3.0, 3.0, 0.0),
            Vec3::new(4.0, 3.0, 0.0),
            Vec3::new(3.0, 4.0, 0.0),
        );
        assert_eq!(
            grounded(&[&mesh], &[Hold::Ground], 0.001),
            vec![vec![true, true, false]]
        );
        assert_eq!(
            grounded(&[&mesh], &[Hold::Nothing], 0.001),
            vec![vec![false, false, false]]
        );
        assert_eq!(
            grounded(&[&mesh], &[Hold::Always], 0.001),
            vec![vec![true, true, true]]
        );
    }
}
