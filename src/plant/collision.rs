//! Shapes for a physics engine to stand in for a plant: capsules along its trunk and
//! limbs, and spheres over its foliage.
//!
//! A capsule follows a stretch of a limb as long as the limb stays straight within a
//! share of its radius and does not thin by much; a bent limb gets several. Limbs
//! thinner than [`CollisionOptions::thinnest`] get none. The foliage is cut into a
//! few cells across the crown, and each cell with enough leaf area in it gets a sphere
//! around its leaves.
//!
//! The shapes are those of the plant in still air, made from the full plant: every
//! level of detail shares them.

use bevy::math::Vec3;
use serde::{Deserialize, Serialize};

use super::Plant;

/// Which shapes [`Plant::collision`] makes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CollisionOptions {
    /// The thinnest limb, by radius in metres, that gets capsules.
    pub thinnest: f32,
    /// Also cover the foliage with spheres.
    pub foliage: bool,
}

impl Default for CollisionOptions {
    fn default() -> Self {
        Self {
            thinnest: 0.015,
            foliage: false,
        }
    }
}

/// A cylinder with round ends: every point within `radius` of the segment `a`–`b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub centre: Vec3,
    pub radius: f32,
}

/// The shapes that stand in for a plant, in its own space (metres, Y up, standing on
/// the origin).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collision {
    pub capsules: Vec<Capsule>,
    pub spheres: Vec<Sphere>,
}

impl Collision {
    pub fn is_empty(&self) -> bool {
        self.capsules.is_empty() && self.spheres.is_empty()
    }
}

/// How far the middle of a limb may stray from a capsule's axis, as a share of the
/// limb's radius there.
const STRAIGHT: f32 = 0.3;
/// How much thinner a limb may get along one capsule: its radius at the end is at
/// least this share of the radius at the start.
const TAPER: f32 = 0.6;
/// Cells across the widest side of the crown, for the foliage spheres.
const FOLIAGE_CELLS: f32 = 3.0;
/// A cell gets a sphere if it holds at least this share of the leaf area.
const LEAST_FOLIAGE: f32 = 0.02;
/// Share of a cell's leaf area its sphere covers.
const FOLIAGE_COVERED: f32 = 0.8;

impl Plant {
    /// Shapes that stand in for this plant in a physics engine. Made from the wood
    /// and leaves of the plant as it was grown, so ask the full plant
    /// ([`super::generate`]): a lower level of detail gives the same capsules, but
    /// spheres over its fewer, larger leaves.
    pub fn collision(&self, options: &CollisionOptions) -> Collision {
        let mut out = Collision::default();
        for path in &self.wood {
            limb_capsules(path, options.thinnest, &mut out.capsules);
        }
        if options.foliage {
            out.spheres = foliage_spheres(self);
        }
        out
    }
}

/// Capsules along one limb, given as the centre and radius of each of its rings.
fn limb_capsules(path: &[(Vec3, f32)], thinnest: f32, out: &mut Vec<Capsule>) {
    // Each stretch of the limb that is thick enough, to the first ring after it that
    // is not: a stretch of one ring still gets a capsule. A limb that thins and
    // swells again gets capsules on both sides of the narrow part.
    let mut i = 0;
    while i < path.len() {
        if path[i].1 < thinnest {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < path.len() && path[j].1 >= thinnest {
            j += 1;
        }
        fit_capsules(&path[i..(j + 1).min(path.len())], out);
        i = j;
    }
}

/// Capsules from end to end of `path`.
fn fit_capsules(path: &[(Vec3, f32)], out: &mut Vec<Capsule>) {
    let mut start = 0;
    while start + 1 < path.len() {
        let mut last = start + 1;
        while last + 1 < path.len() && fits(&path[start..=last + 1]) {
            last += 1;
        }
        let run = &path[start..=last];
        let (a, b) = (run[0].0, run[run.len() - 1].0);
        // Wide enough for the thickest ring and for how far the limb strays.
        let radius = run
            .iter()
            .map(|&(p, r)| r + distance_to_segment(p, a, b))
            .fold(0.0, f32::max);
        if (b - a).length() > 1e-5 {
            out.push(Capsule { a, b, radius });
        }
        start = last;
    }
}

/// Whether one capsule from the first ring of `run` to its last can follow it.
fn fits(run: &[(Vec3, f32)]) -> bool {
    let (a, b) = (run[0].0, run[run.len() - 1].0);
    if run[run.len() - 1].1 < TAPER * run[0].1 {
        return false;
    }
    run.iter()
        .all(|&(p, r)| distance_to_segment(p, a, b) <= STRAIGHT * r)
}

fn distance_to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// Spheres over the foliage: the thin parts (leaves, needles, petals, blades) cut into
/// cells, a sphere around each cell with enough of their area.
fn foliage_spheres(plant: &Plant) -> Vec<Sphere> {
    // The middle and area of every triangle of foliage.
    let mut pieces: Vec<(Vec3, f32)> = Vec::new();
    for part in plant.parts.iter().filter(|p| p.material.thin) {
        let mesh = &part.mesh;
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| Vec3::from_array(mesh.positions[i as usize]));
            let area = 0.5 * (b - a).cross(c - a).length();
            if area > 0.0 {
                pieces.push(((a + b + c) / 3.0, area));
            }
        }
    }
    let total: f32 = pieces.iter().map(|p| p.1).sum();
    if pieces.is_empty() || total <= 0.0 {
        return Vec::new();
    }
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for &(p, _) in &pieces {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let cell = ((hi - lo).max_element() / FOLIAGE_CELLS).max(0.01);
    let dims = ((hi - lo) / cell).floor().as_uvec3() + 1;
    let cell_of = |p: Vec3| {
        let c = ((p - lo) / cell).floor().as_uvec3().min(dims - 1);
        ((c.y * dims.z + c.z) * dims.x + c.x) as usize
    };
    let mut cells: Vec<Vec<(Vec3, f32)>> = vec![Vec::new(); (dims.x * dims.y * dims.z) as usize];
    for &piece in &pieces {
        cells[cell_of(piece.0)].push(piece);
    }
    let mut spheres = Vec::new();
    for members in &mut cells {
        let area: f32 = members.iter().map(|p| p.1).sum();
        if area < LEAST_FOLIAGE * total {
            continue;
        }
        let centre = members.iter().map(|&(p, a)| p * a).sum::<Vec3>() / area;
        // The distance within which `FOLIAGE_COVERED` of the cell's leaf area lies.
        members.sort_by(|x, y| {
            (x.0 - centre)
                .length_squared()
                .total_cmp(&(y.0 - centre).length_squared())
        });
        let mut covered = 0.0;
        let mut radius = 0.0;
        for &(p, a) in members.iter() {
            covered += a;
            radius = (p - centre).length();
            if covered >= FOLIAGE_COVERED * area {
                break;
            }
        }
        spheres.push(Sphere {
            centre,
            radius: radius.max(0.05 * cell),
        });
    }
    spheres
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_limb_is_one_capsule_and_a_bent_one_several() {
        let straight: Vec<(Vec3, f32)> = (0..6)
            .map(|i| (Vec3::new(0.0, i as f32, 0.0), 0.2 - 0.01 * i as f32))
            .collect();
        let mut out = Vec::new();
        limb_capsules(&straight, 0.04, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].a, Vec3::ZERO);
        assert_eq!(out[0].b, Vec3::Y * 5.0);
        assert!((out[0].radius - 0.2).abs() < 1e-6);

        // A quarter circle of radius 2: several capsules, each holding its rings.
        let bent: Vec<(Vec3, f32)> = (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
                (Vec3::new(2.0 - 2.0 * t.cos(), 2.0 * t.sin(), 0.0), 0.1)
            })
            .collect();
        let mut out = Vec::new();
        limb_capsules(&bent, 0.04, &mut out);
        assert!(out.len() > 2, "{}", out.len());
        // End to end, and every ring inside a capsule.
        assert_eq!(out[0].a, bent[0].0);
        assert_eq!(out[out.len() - 1].b, bent[12].0);
        for w in out.windows(2) {
            assert_eq!(w[0].b, w[1].a);
        }
        for &(p, r) in &bent {
            assert!(
                out.iter()
                    .any(|c| distance_to_segment(p, c.a, c.b) + r <= c.radius + 1e-5)
            );
        }

        // A limb that narrows and swells again: capsules on both thick stretches.
        let waisted: Vec<(Vec3, f32)> = (0..7)
            .map(|i| {
                (
                    Vec3::new(0.0, i as f32, 0.0),
                    if i == 3 { 0.01 } else { 0.1 },
                )
            })
            .collect();
        let mut out = Vec::new();
        limb_capsules(&waisted, 0.04, &mut out);
        assert!(out.iter().any(|c| c.b.y >= 6.0), "{out:?}");

        // Thinner than asked for: nothing.
        let mut out = Vec::new();
        limb_capsules(&straight, 0.5, &mut out);
        assert!(out.is_empty());
    }

    /// On grown plants: every ring of every limb thick enough lies inside a capsule,
    /// and the spheres hold most of the leaf area.
    #[test]
    fn the_shapes_cover_the_limbs_and_most_of_the_leaves() {
        use crate::plant::{PlantKind, PlantSpec, generate};
        for kind in [
            PlantKind::Tree,
            PlantKind::Bush,
            PlantKind::Conifer,
            PlantKind::Palm,
        ] {
            let plant = generate(&PlantSpec::preset(kind, 0, 1));
            let options = CollisionOptions {
                foliage: true,
                ..CollisionOptions::default()
            };
            let shapes = plant.collision(&options);
            assert!(!shapes.capsules.is_empty(), "{kind:?}");
            for path in &plant.wood {
                for &(p, r) in path.iter().take_while(|&&(_, r)| r >= options.thinnest) {
                    assert!(
                        shapes
                            .capsules
                            .iter()
                            .any(|c| distance_to_segment(p, c.a, c.b) + r <= c.radius + 1e-4),
                        "{kind:?}: ring at {p} of radius {r} is outside every capsule"
                    );
                }
            }
            let (mut inside, mut total) = (0.0, 0.0);
            for part in plant.parts.iter().filter(|p| p.material.thin) {
                let mesh = &part.mesh;
                for t in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|i| Vec3::from_array(mesh.positions[i as usize]));
                    let area = 0.5 * (b - a).cross(c - a).length();
                    let mid = (a + b + c) / 3.0;
                    total += area;
                    if shapes
                        .spheres
                        .iter()
                        .any(|s| (mid - s.centre).length() <= s.radius)
                    {
                        inside += area;
                    }
                }
            }
            assert!(inside > 0.6 * total, "{kind:?}: {inside} of {total}");
        }
    }
}
