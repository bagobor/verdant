//! Trees and bushes: stems that branch recursively. The last level of twigs carries
//! the leaves and, if enabled, blossoms and fruits or berries.

use std::f32::consts::TAU;

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Builder, FLOWER_KG_PER_M2, FRUIT_KG_PER_M3, GRAVITY, LEAF_KG_PER_M2, MaterialSpec, Taper,
    WindResponse, WoodyParams, add_bark, bark_material, detailed, leaf_material,
};
use crate::{
    meshdata::{Leaf, TubePoint, Wind, perpendicular},
    rng::Rng,
    texture::{TextureSpec, leaf_card_aspect},
};

const GOLDEN_ANGLE: f32 = 2.399_963;
/// The share of a branch's cross-section that is left at its very tip, past everything
/// that grows from it.
const TIP_SHARE: f32 = 0.03;

#[derive(Clone, Default)]
struct Load {
    /// Weight, kg.
    mass: f32,
    /// Distance from the foot of the branch to the centre of that weight, metres.
    arm: f32,
    /// The horizontal part of `arm`: the lever the weight pulls on.
    reach: f32,
    /// The length of leafy twig the branch feeds, metres. The pipe model takes the
    /// cross-section of a branch to be in proportion to the foliage it supplies.
    pipes: f32,
    /// Where along the branch (0 at the foot, 1 at the tip) its child branches leave it,
    /// and the `pipes` of each.
    forks: Vec<(f32, f32)>,
}

/// The part of a twig, from its foot, that carries no leaves.
const TWIG_BARE: f32 = 0.25;

/// A weight and the sum of weight × position, from which the centre of mass follows.
#[derive(Clone, Copy, Default)]
struct Weight(f32, Vec3);

impl Weight {
    fn add(&mut self, mass: f32, pos: Vec3) {
        self.0 += mass;
        self.1 += pos * mass;
    }
    fn merge(&mut self, other: Weight) {
        self.0 += other.0;
        self.1 += other.1;
    }
}

struct Grower<'a> {
    p: &'a WoodyParams,
    detail: f32,
    seed: u32,
    out: &'a mut Builder,
    /// Leaves are shaded as if they faced away from here, which rounds the crown.
    crown_centre: Vec3,
    /// Bark texture repeats per metre along a branch.
    bark_v: f32,
    /// The loads of all branches, in the order they are grown, from an earlier pass
    /// over the same plant. With them, branches sag and thicken under what they carry.
    plan: Option<Vec<Load>>,
    /// The loads measured in this pass.
    loads: Vec<Load>,
}

struct Branch {
    start: Vec3,
    dir: Vec3,
    length: f32,
    /// Radius of the wood at the foot, without bark.
    radius: f32,
    /// The thickest the branch may grow to carry its load: a little thinner than what
    /// it grows from.
    max_radius: f32,
    level: u32,
    sway: f32,
    /// Wind phase, shared by everything that grows from the same limb.
    phase: f32,
    v_start: f32,
}

pub(crate) fn build(
    p: &WoodyParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    // Grow the plant three times from the same random numbers: once to see how it
    // forks, which decides how thick every branch is; once more to weigh every branch
    // with what it carries; and a last time with the branches answering to that weight.
    let mut plan = None;
    for _ in 0..2 {
        plan = Some(pass(
            p,
            detail,
            seed,
            &mut rng.clone(),
            &mut Builder::default(),
            plan,
        ));
    }
    pass(p, detail, seed, rng, out, plan);

    let give = p.wood.wind_scale();
    if p.stems > 1 {
        WindResponse {
            bend: 0.1 * give,
            sway: 0.07 * give,
            flutter: 0.008,
        }
    } else {
        WindResponse {
            bend: 0.035 * give,
            sway: 0.03 * give,
            flutter: 0.012,
        }
    }
}

fn pass(
    p: &WoodyParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
    plan: Option<Vec<Load>>,
) -> Vec<Load> {
    let stems = p.stems.max(1);
    let bushy = stems > 1;
    let crown_centre = Vec3::Y
        * p.height
        * if bushy {
            0.5
        } else {
            (p.branch_start + 1.0) * 0.5
        };
    let mut grower = Grower {
        p,
        detail,
        seed,
        out,
        crown_centre,
        // One tile of bark is about as tall as the trunk is around.
        bark_v: 1.0 / (TAU * p.trunk_radius).max(0.05),
        plan,
        loads: Vec::new(),
    };
    for s in 0..stems {
        let mut r = rng.fork();
        let (start, dir, length) = if bushy {
            let a = s as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            // The first stem stands in the middle; the others lean apart.
            let lean = if s == 0 {
                0.0
            } else {
                p.stem_spread.to_radians() * r.range(0.45, 1.0)
            };
            let dir = Vec3::Y * lean.cos() + outward * lean.sin();
            (
                outward * p.trunk_radius * 2.0 * (s.min(1) as f32),
                dir,
                p.height * r.range(0.7, 1.0),
            )
        } else {
            let lean = r.unit_vec3() * 0.04 * p.gnarl;
            (Vec3::ZERO, (Vec3::Y + lean).normalize(), p.height * 0.92)
        };
        let branch = Branch {
            start,
            dir,
            length,
            radius: p.trunk_radius * if bushy { r.range(0.7, 1.0) } else { 1.0 },
            max_radius: f32::INFINITY,
            level: 0,
            sway: 0.0,
            phase: r.f32(),
            v_start: 0.0,
        };
        grower.grow(&branch, &mut r);
    }
    grower.loads
}

impl Grower<'_> {
    /// Grows a branch and everything on it, and returns what it all weighs.
    fn grow(&mut self, b: &Branch, r: &mut Rng) -> Weight {
        let p = self.p;
        let index = self.loads.len();
        self.loads.push(Load::default());
        let load = self.plan.as_ref().and_then(|plan| plan.get(index).cloned());
        // Strength: the bending stress at the foot of a round branch is 4M / (π r³).
        // The branch is at least thick enough to keep that below what the wood
        // withstands.
        let foot = match &load {
            Some(load) => {
                let needed = p.wood.radius_for(GRAVITY * load.mass * load.reach);
                b.radius.max(needed.min(b.max_radius))
            }
            None => b.radius,
        };
        let taper = load.as_ref().and_then(|load| {
            if load.forks.is_empty() {
                // A twig loses its leaves evenly from where they start to its tip.
                (load.pipes > 0.0).then(|| Taper::even(TWIG_BARE, TIP_SHARE))
            } else {
                Taper::forked(&load.forks, TIP_SHARE)
            }
        });
        let last_level = b.level >= p.levels;
        let mut segments = detailed((8.0 - 1.5 * b.level as f32).max(3.0), self.detail, 2);
        if last_level {
            // Leaves, blossoms and fruits sit in pairs at the joints of their twig: wind
            // bends a twig joint by joint, and anything fixed between two joints would
            // come off it.
            segments = segments.max(self.leaf_nodes(b).div_ceil(2));
        }
        let sides = detailed((10.0 - 2.5 * b.level as f32).max(3.0), self.detail, 3);
        let bushy = p.stems > 1;

        // Walk the branch: it wanders, and turns towards (or away from) the sky.
        let mut dir = b.dir;
        let mut pos = b.start;
        let mut path = Vec::with_capacity(segments as usize + 1);
        let mut dirs = Vec::with_capacity(segments as usize + 1);
        let mut wood = Vec::with_capacity(segments as usize + 1);
        let step = b.length / segments as f32;
        let floor = p.height * 0.03
            + if p.leaves {
                p.leaf_size * (0.3 + p.leaf_droop * 0.6).min(1.0)
            } else {
                0.0
            };
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            let mut radius = foot
                * match &taper {
                    Some(taper) => taper.radius(t),
                    None => (1.0 - t).powf(0.75).max(0.08),
                };
            if b.level == 0 && !bushy {
                // Root flare.
                radius *= 1.0 + 0.7 * (-t * 14.0).exp();
            }
            let sway = if b.level == 0 {
                if bushy { 0.2 * t * t } else { 0.0 }
            } else {
                b.sway + (0.5 - 0.1 * b.level as f32).max(0.15) * t
            };
            path.push(TubePoint {
                pos,
                radius,
                sway: sway.min(1.0),
            });
            dirs.push(dir);
            wood.push(radius);
            let wander = r.unit_vec3() * p.gnarl * if b.level == 0 { 0.12 } else { 0.3 };
            let tropism = if b.level == 0 {
                Vec3::Y * 0.12
            } else {
                // Weeping trees hold their limbs up and let the twigs hang.
                let weep = if p.upward < 0.0 {
                    (b.level as f32 / p.levels.max(1) as f32).powi(2)
                } else {
                    1.0
                };
                Vec3::Y * p.upward * (0.22 + 0.1 * b.level as f32) * weep
            };
            dir = (dir + wander + tropism).normalize_or(dir);
            // Sag: the weight further out bends the branch down. The curvature of a
            // beam is M / (E I), with I = π r⁴ / 4 for a round one; a branch that
            // already hangs straight down is not bent any further.
            if let Some(load) = &load {
                let level_part = Vec2::new(dir.x, dir.z).length();
                let moment = GRAVITY * load.mass * load.arm * level_part * (1.0 - t).powi(3);
                dir = p.wood.sag(dir, moment, radius, step);
            }
            // Hanging branches trail above the ground instead of diving into it.
            if b.level > 0 && dir.y < 0.0 && pos.y + dir.y * step < floor {
                dir.y = ((floor - pos.y) / step).clamp(dir.y, 0.0);
                dir = dir.normalize_or(Vec3::X);
            }
            pos += dir * step;
        }
        let around = (b.radius / p.trunk_radius.max(1e-4) * 3.0)
            .round()
            .clamp(1.0, 3.0);
        // Bark goes on top of the wood: thick near the ground, thin towards the top.
        let rough = add_bark(&p.wood, &mut path, p.height);
        let mut weight = Weight::default();
        for pair in path.windows(2) {
            let (a, c) = (pair[0], pair[1]);
            let volume = std::f32::consts::FRAC_PI_3
                * (c.pos - a.pos).length()
                * (a.radius * a.radius + a.radius * c.radius + c.radius * c.radius);
            weight.add(volume * p.wood.density, (a.pos + c.pos) * 0.5);
        }
        self.out
            .part("bark", || bark_material(p.bark, p.bark_color, self.seed))
            .tube_rough(
                &path,
                &rough,
                sides,
                Vec2::new(around, self.bark_v),
                b.phase,
                b.v_start,
            );

        let at = |t: f32| -> (Vec3, Vec3, f32, f32) {
            let f = t.clamp(0.0, 1.0) * segments as f32;
            let f = if last_level { f.round() } else { f };
            let i = (f as usize).min(segments as usize - 1);
            let k = f - i as f32;
            (
                path[i].pos.lerp(path[i + 1].pos, k),
                dirs[i].lerp(dirs[i + 1], k).normalize_or(b.dir),
                wood[i] + (wood[i + 1] - wood[i]) * k,
                path[i].sway + (path[i + 1].sway - path[i].sway) * k,
            )
        };

        if last_level {
            weight.merge(self.foliage(b, &at, r));
            self.loads[index] = Load {
                pipes: b.length,
                ..load_of(weight, b.start)
            };
            return weight;
        }

        // Child branches.
        let count = ((p.branches as f32) * 0.62f32.powi(b.level as i32))
            .round()
            .max(2.0) as u32;
        let start = if b.level == 0 {
            p.branch_start.clamp(0.02, 0.9)
        } else {
            0.22
        };
        let spin = r.f32() * TAU;
        let mut forks = Vec::with_capacity(count as usize);
        let mut shift = 0.0;
        for k in 0..count {
            let mut cr = r.fork();
            let (slot, turn, level) = p.arrangement.place(k, b.dir.y.abs() > 0.8);
            // The branches of a pair leave at the same height.
            let own = cr.f32();
            if slot == k {
                shift = own;
            }
            let tn = (slot as f32 + shift * 0.8) / count as f32;
            let t = (start + (1.0 - start) * tn).min(0.97);
            let (pos, parent_dir, radius, sway) = at(t);
            let (spin, base) = turn_base(parent_dir, spin, level);
            let azimuth = spin + turn + cr.signed() * 0.35;
            let angle = (p.branch_angle * cr.range(0.75, 1.2)).to_radians()
                // Branches near the top point more steeply upwards.
                * (1.0 - 0.45 * tn * tn);
            let hinge = Quat::from_axis_angle(parent_dir, azimuth) * base;
            let dir = Quat::from_axis_angle(hinge, angle) * parent_dir;
            // Crown outline: round (longest in the middle) or conical (longest at the bottom).
            let round = 0.5 + 0.5 * (std::f32::consts::PI * tn.powf(0.8)).sin();
            let cone = 1.0 - 0.72 * tn;
            let profile = round + (cone - round) * p.crown_taper.clamp(0.0, 1.0);
            let length = b.length * p.branch_length * profile * cr.range(0.8, 1.15);
            if length < 0.02 {
                continue;
            }
            let child = Branch {
                start: pos,
                dir,
                length,
                radius: match &taper {
                    Some(taper) => foot * taper.child(forks.len()),
                    None => (radius * 0.62).min(foot * 0.55),
                }
                .max(p.trunk_radius * 0.02),
                max_radius: radius * 0.9,
                level: b.level + 1,
                sway,
                // A limb gets its own rhythm only where it leaves a part that doesn't sway;
                // anything else would tear it off its parent.
                phase: if sway > 0.0 { b.phase } else { cr.f32() },
                v_start: cr.f32(),
            };
            // A lower level of detail leaves out some twigs with all they carry.
            let bare = !p.leaves && !p.flowers;
            let muted = child.level >= p.levels && !self.out.keeps_twig(bare);
            if muted {
                self.out.mute(true);
            }
            let child_index = self.loads.len();
            weight.merge(self.grow(&child, &mut cr));
            forks.push((t, self.loads[child_index].pipes));
            if muted {
                self.out.mute(false);
            }
        }
        self.loads[index] = Load {
            pipes: forks.iter().map(|f| f.1).sum(),
            forks,
            ..load_of(weight, b.start)
        };
        weight
    }

    /// How many places along a twig carry leaves, blossoms and fruits.
    fn leaf_nodes(&self, b: &Branch) -> u32 {
        ((self.p.leaf_density * b.length * self.detail.clamp(0.5, 1.5)).round() as u32).max(2)
    }

    /// Leaves, blossoms and fruits along one twig.
    fn foliage(
        &mut self,
        b: &Branch,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32),
        r: &mut Rng,
    ) -> Weight {
        let p = self.p;
        let mut weight = Weight::default();
        let leaf_aspect = leaf_card_aspect(p.leaf_shape, p.leaf_spray);
        let nodes = self.leaf_nodes(b);
        let segments = detailed(2.0, self.detail, 1);
        let mut shift = 0.0;
        for i in 0..nodes {
            let terminal = i + 1 == nodes;
            let (slot, turn, level) = p.arrangement.place(i, false);
            let t = if terminal {
                1.0
            } else {
                // The leaves of a pair sit at the same joint.
                let own = r.f32();
                if slot == i {
                    shift = own;
                }
                TWIG_BARE + (1.0 - TWIG_BARE) * (slot as f32 + shift) / nodes as f32
            };
            let (pos, twig, _, sway) = at(t);
            let phase = b.phase;
            let (spin, base) = turn_base(twig, 0.0, level);
            let azimuth = spin + turn + r.signed() * if level { 0.25 } else { 0.5 };
            let hinge = Quat::from_axis_angle(twig, azimuth) * base;
            let spread = if terminal {
                r.range(0.0, 0.3)
            } else {
                r.range(0.7, 1.2)
            };
            let mut dir = Quat::from_axis_angle(hinge, spread) * twig;
            // Hanging foliage follows gravity rather than the twig.
            dir = (dir - Vec3::Y * p.leaf_droop * 0.6).normalize_or(dir);
            let outward = (pos - self.crown_centre).normalize_or(Vec3::Y);

            if p.leaves {
                let length = p.leaf_size * r.range(0.75, 1.2);
                weight.add(
                    length * length * leaf_aspect * LEAF_KG_PER_M2,
                    pos + dir * length * 0.5,
                );
                let facing = (Vec3::Y * 0.8 + outward * 0.6 + r.unit_vec3() * 0.35).normalize();
                self.out
                    .part("leaves", || {
                        leaf_material(p.leaf_shape, p.leaf_color, p.leaf_accent, p.leaf_spray)
                    })
                    .leaf(&Leaf {
                        base: pos,
                        dir,
                        normal: facing,
                        length,
                        width: length * leaf_aspect,
                        bend: -p.leaf_droop * r.range(0.4, 1.0),
                        fold: 0.0,
                        segments,
                        wind: Wind::new(sway, 0.8, phase),
                        sway_gain: 0.08,
                        puff: Some((self.crown_centre, 0.65)),
                        floor: Some(0.02),
                        ..Leaf::default()
                    });
            }

            // Densities above 1 put several blossoms at a node.
            let mut blossoms = p.flower_density.max(0.0);
            while p.flowers && r.chance(blossoms.min(1.0)) {
                blossoms -= 1.0;
                let size = p.flower_size * r.range(0.75, 1.15);
                let facing = (outward + Vec3::Y * 0.5 + r.unit_vec3() * 0.7).normalize_or(Vec3::Y);
                // The blossom sits on the twig: the twig meets the card inside its outline.
                let slide = r.unit_vec3();
                let slide =
                    (slide - facing * slide.dot(facing)).normalize_or(perpendicular(facing));
                let centre = pos + slide * size * r.range(0.0, 0.3);
                weight.add(size * size * FLOWER_KG_PER_M2, centre);
                self.out
                    .part("flowers", || MaterialSpec {
                        texture: TextureSpec::Blossom {
                            color: p.flower_color,
                            centre: p.flower_centre,
                            petals: p.flower_petals,
                        },
                        roughness: 0.6,
                        thin: true,
                    })
                    .card(
                        pos,
                        centre,
                        facing,
                        size,
                        r.f32() * TAU,
                        Wind::new(sway, 0.6, phase),
                    );
                if blossoms <= 0.0 {
                    break;
                }
            }

            if p.fruits && r.chance(p.fruit_density) {
                let cluster = p.fruit_cluster.max(1);
                let hang = pos - Vec3::Y * (p.fruit_hang + p.fruit_size * 0.5);
                for c in 0..cluster {
                    let size = p.fruit_size * r.range(0.8, 1.1);
                    let jitter = if cluster == 1 {
                        Vec3::ZERO
                    } else {
                        let a = c as f32 * GOLDEN_ANGLE;
                        Vec3::new(a.cos(), -0.6 * (c as f32 / cluster as f32), a.sin()) * size * 1.5
                    };
                    // Each fruit hangs from the twig on its own stalk.
                    let stalk = (size * 0.05).max(0.0008);
                    weight.add(
                        4.0 / 3.0
                            * std::f32::consts::PI
                            * size.powi(3)
                            * 0.5
                            * 0.47
                            * 0.5
                            * FRUIT_KG_PER_M3,
                        hang + jitter,
                    );
                    if !self.out.keeps_whole() {
                        continue;
                    }
                    self.out
                        .part("bark", || bark_material(p.bark, p.bark_color, self.seed))
                        .tube(
                            &[
                                TubePoint {
                                    pos,
                                    radius: stalk,
                                    sway,
                                },
                                TubePoint {
                                    pos: hang + jitter,
                                    radius: stalk * 0.8,
                                    sway,
                                },
                            ],
                            3,
                            Vec2::new(1.0, self.bark_v),
                            phase,
                            0.0,
                        );
                    self.out
                        .part("fruits", || MaterialSpec {
                            texture: TextureSpec::Fruit {
                                color: p.fruit_color,
                                blush: p.fruit_blush,
                            },
                            roughness: 0.35,
                            thin: false,
                        })
                        .ellipsoid(
                            hang + jitter,
                            Vec3::new(size * 0.5, size * 0.47, size * 0.5),
                            Vec3::Y,
                            // Berries are too small to need a round outline.
                            detailed(if p.fruit_size < 0.03 { 2.0 } else { 4.0 }, self.detail, 2),
                            detailed(if p.fruit_size < 0.03 { 5.0 } else { 7.0 }, self.detail, 4),
                            Wind::new(sway, 0.0, phase),
                        );
                }
            }
        }
        weight
    }
}

/// The angle and the axis that the turns of the shoots around `parent` start from. In
/// `level` rows the shoots leave to the left and right of the parent rather than
/// starting from the random `spin`, unless the parent stands upright.
fn turn_base(parent: Vec3, spin: f32, level: bool) -> (f32, Vec3) {
    let side = parent.cross(Vec3::Y);
    if level && side.length_squared() > 0.01 {
        (0.0, parent.cross(side).normalize())
    } else {
        (spin, perpendicular(parent))
    }
}

/// The load a branch that starts at `foot` carries, from the weight on it.
fn load_of(weight: Weight, foot: Vec3) -> Load {
    if weight.0 <= 0.0 {
        return Load::default();
    }
    let offset = weight.1 / weight.0 - foot;
    Load {
        mass: weight.0,
        arm: offset.length(),
        reach: Vec2::new(offset.x, offset.z).length(),
        ..Load::default()
    }
}
