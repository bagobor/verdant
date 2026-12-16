//! Where single leaves go: a leaf mosaic.
//!
//! A leaf on a stalk of its own is turned and moved by that stalk until its blade lies in
//! the light. The blades of a shrub therefore lie side by side, facing the sky or the open
//! side of the crown, with the stalks of the lower ones longer (Takenaka 1994; Yamada and
//! Suzuki 1996). [`Mosaic::lay`] does the same for a whole plant: it goes through the buds
//! from the brightest to the darkest, tries a set of stalks at each and keeps the blade
//! that lies in nobody's shade. A place is refused where the leaf would touch wood or
//! another leaf ([`Sheet`]). A blade that finds no room grows smaller, and one that
//! finds none even then, or sits where hardly any light comes, was never worth its cost
//! and is left out.

use std::collections::HashMap;

use bevy::math::{Quat, Vec3};

use super::light::{Canopy, Foliage};
use crate::rng::Rng;

/// A bud that can carry a leaf.
#[derive(Clone, Copy)]
pub(super) struct Site {
    /// The branch it sits on, by the order in which branches are grown, and its number
    /// along that branch.
    pub twig: usize,
    pub node: u32,
    pub pos: Vec3,
    /// Which way the branch points there.
    pub along: Vec3,
    /// Which way the bud points: away from the branch, square to it.
    pub out: Vec3,
    /// The size of its leaf next to a grown one: the last leaves of a shoot are still
    /// unfolding.
    pub size: f32,
    /// How far down its shoot it sits, 0 at the tip to 1.
    pub down: f32,
    /// Whether its leaf has dried up: it hangs, curled about its midrib.
    pub dry: bool,
}

/// A leaf that found its place.
#[derive(Clone, Copy)]
pub(super) struct Blade {
    /// From the bud to the foot of the leaf's card.
    pub foot: Vec3,
    /// Which way the midrib runs, and which way the blade faces.
    pub dir: Vec3,
    pub normal: Vec3,
    /// The length of its card and its width.
    pub length: f32,
    pub width: f32,
    /// How far it bends from foot to tip and folds about its midrib, as
    /// [`crate::meshdata::Leaf`] takes them.
    pub bend: f32,
    pub fold: f32,
}

/// A stretch of wood: its two ends and its radius.
pub(super) type Stretch = (Vec3, Vec3, f32);

/// What the leaves of a plant are like.
pub(super) struct Habit {
    /// The length of a leaf's card and of its stalk.
    pub leaf: f32,
    pub stalk: f32,
    /// The share of the card that shows the end of the stalk.
    pub drawn_stalk: f32,
    /// The width of the card, as a share of its length.
    pub aspect: f32,
    /// How far a blade bends down from foot to tip, radians.
    pub droop: f32,
    /// Half the width of the blade on its card at heights from 0, the foot, to 1.
    pub outline: &'static [(f32, f32)],
    /// Its blade's area, as a share of the square of the card's length.
    pub area: f32,
    pub seed: u32,
}

pub(super) struct Mosaic {
    blades: HashMap<(usize, u32), Blade>,
    discs: Vec<Disc>,
    sheets: Vec<Sheet>,
    wood: Vec<Stretch>,
    /// The most buds on one branch.
    most: u32,
    /// The highest bud.
    pub top: f32,
}

/// A blade as the planner sees it.
#[derive(Clone, Copy)]
struct Disc {
    centre: Vec3,
    normal: Vec3,
    radius: f32,
}

/// A blade that may shade a new one, and the way the light between the two comes.
#[derive(Clone, Copy)]
struct Roof {
    centre: Vec3,
    light: Vec3,
    radius: f32,
}

/// The size of a leaf in full light and in deep shade, next to the mean: shade leaves are
/// larger and thinner.
const SUN_LEAF: f32 = 0.86;
const SHADE_LEAF: f32 = 1.25;
/// Below this share of the open sky's light a leaf costs more than it earns.
const DARKEST: f32 = 0.08;
/// The steepest a blade stands at its foot, as the rise of its normal: 40 degrees.
const STEEPEST: f32 = 0.766;
/// How far a blade's outline may reach over its neighbour's, as a share of the smaller
/// radius: the notches between the lobes leave that much room.
const TOUCH: f32 = 0.12;
/// Blades closer than this along the light lie in one layer and must not cover each
/// other; further down, light comes in from the sides, until it is even at `FAR`.
const LAYER: f32 = 0.075;
const FAR: f32 = 0.3;
/// The stalks a leaf tries: the length next to the usual one, and degrees about the twig.
const LENGTHS: [f32; 5] = [1.0, 0.75, 1.35, 0.55, 1.7];
const TURNS: [f32; 9] = [0.0, 22.0, -22.0, 45.0, -45.0, 70.0, -70.0, 100.0, -100.0];
/// How far up from its usual way a stalk may turn, as the rise added to its direction.
const RISES: [f32; 3] = [0.15, 0.7, -0.25];
/// What it grows to where a full one finds no room.
const SMALLER: [f32; 3] = [1.0, 0.82, 0.66];

impl Mosaic {
    /// Places the leaves of all `sites`, clear of the `wood`.
    pub fn lay(habit: &Habit, sites: &[Site], wood: &[Stretch]) -> Self {
        let foliage: Vec<Foliage> = sites
            .iter()
            .map(|s| Foliage {
                pos: s.pos,
                area: KEPT * habit.area * (habit.leaf * s.size).powi(2),
                twig: s.twig,
            })
            .collect();
        let canopy = Canopy::new(&foliage, |_| false);
        let mut order: Vec<(f32, usize)> = foliage
            .iter()
            .enumerate()
            .map(|(i, f)| (canopy.light_on(f), i))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut mosaic = Self {
            blades: HashMap::with_capacity(sites.len()),
            discs: Vec::with_capacity(sites.len()),
            sheets: Vec::with_capacity(sites.len()),
            wood: wood.to_vec(),
            most: sites.iter().map(|s| s.node + 1).max().unwrap_or(0),
            top: sites.iter().map(|s| s.pos.y).fold(0.0, f32::max),
        };
        for (light, i) in order {
            if light < DARKEST {
                break;
            }
            let site = &sites[i];
            let mut r = Rng::new(
                (u64::from(habit.seed) << 32)
                    ^ (site.twig as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(site.node).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                    ^ MOSAIC_SEED,
            );
            // The brighter side: up, and out of the crown on its flanks.
            let side = canopy.brighter(site.pos);
            let side = Vec3::new(side.x, 0.0, side.z) * SIDE_LIGHT;
            let sky = (Vec3::Y + side.clamp_length_max(0.6)).normalize();
            let shade = (1.0 - light).clamp(0.0, 1.0);
            let length = habit.leaf
                * site.size
                * (SUN_LEAF + (SHADE_LEAF - SUN_LEAF) * shade)
                * r.range(0.9, 1.1);
            let stalk = habit.stalk * site.size.sqrt() * (0.7 + 0.6 * site.down);
            let loose = r.unit_vec3() * 0.12;
            // The centre of its blade comes no further than this from the bud.
            let span = stalk * LENGTHS[LENGTHS.len() - 1] + 0.6 * length;
            let mut near: Vec<Roof> = mosaic
                .discs
                .iter()
                .filter_map(|d| {
                    let light = (sky + d.normal).normalize_or(sky);
                    let between = d.centre - site.pos;
                    let up = between.dot(light);
                    let aside = (between - light * up).length_squared();
                    let room = span + 0.5 * length + d.radius;
                    (up > -span - LAYER && up < span + FAR && aside < room * room).then_some(Roof {
                        centre: d.centre,
                        light,
                        radius: d.radius,
                    })
                })
                .collect();
            let mut sheets: Vec<&Sheet> = mosaic
                .sheets
                .iter()
                .filter(|s| {
                    let room = span + length + s.reach.max(s.stalk.0.distance(s.centre));
                    s.centre.distance_squared(site.pos) < room * room
                })
                .collect();
            let close = span + length;
            let mut wood: Vec<Stretch> = wood
                .iter()
                .copied()
                .filter(|&(a, b, _)| {
                    nearest(a, b, site.pos).distance_squared(site.pos) < close * close
                })
                .collect();
            for shrink in SMALLER {
                let length = length * shrink;
                let mut best: Option<(f32, Blade, Disc, Sheet)> = None;
                for (k, turn) in TURNS.into_iter().enumerate() {
                    let ways = RISES.into_iter().enumerate();
                    let ways = ways.flat_map(|way| {
                        LENGTHS.into_iter().enumerate().map(move |long| (way, long))
                    });
                    for ((i, rise), (j, long)) in ways {
                        let cost = 0.05 * k as f32 + 0.04 * j as f32 + 0.06 * i as f32;
                        if best.as_ref().is_some_and(|b| b.0 <= cost) {
                            continue;
                        }
                        let blade = held(
                            habit,
                            site,
                            sky,
                            loose,
                            (turn.to_radians(), rise),
                            stalk * long,
                            length,
                        );
                        let disc = Disc::of(&blade, site.pos);
                        // No leaf lies on the ground.
                        if disc.centre.y < disc.radius * 0.6 {
                            continue;
                        }
                        let Some(shaded) = disc.shaded(&mut near) else {
                            continue;
                        };
                        let cost = cost + 0.8 * shaded;
                        if best.as_ref().is_some_and(|b| b.0 <= cost) {
                            continue;
                        }
                        let mut sheet = Sheet::of(habit, &blade, site.pos);
                        if sheet.free(&mut sheets, &mut wood) {
                            best = Some((cost, blade, disc, sheet));
                        }
                    }
                }
                if let Some((_, blade, disc, sheet)) = best {
                    mosaic.blades.insert((site.twig, site.node), blade);
                    mosaic.discs.push(disc);
                    mosaic.sheets.push(sheet);
                    break;
                }
            }
        }
        mosaic
    }

    /// The leaf of bud `node` on branch `twig`, if it has one.
    pub fn blade(&self, twig: usize, node: u32) -> Option<Blade> {
        self.blades.get(&(twig, node)).copied()
    }

    /// Whether branch `twig` carries any leaf.
    pub fn feeds(&self, twig: usize) -> bool {
        (0..self.most).any(|node| self.blades.contains_key(&(twig, node)))
    }

    /// Whether a string of berries `width` across, hanging from `a` to `b`, touches a leaf
    /// or wood. Its topmost part is next to its own twig, and its berries leave room there.
    pub fn touched(&self, a: Vec3, b: Vec3, width: f32) -> bool {
        let down = (b - a).normalize_or(-Vec3::Y);
        let (top, radius) = (a + down * width * 0.5, width * 0.55);
        let (below, core) = (a + down * width * 0.6, width * 0.3);
        self.sheets
            .iter()
            .any(|s| s.touches(top, b, radius) || s.stalk_near(top, b, radius))
            || self
                .wood
                .iter()
                .any(|&(c, d, r)| apart(below, b, c, d) < core + r)
    }
}

/// The share of the buds that are taken to carry a leaf before their places are known.
pub(super) const KEPT: f32 = 0.6;
/// How much the light from the side counts, see [`Canopy::brighter`].
const SIDE_LIGHT: f32 = 4.0;
/// How far a blade dips away from its stalk.
const DIP: f32 = 0.14;
const MOSAIC_SEED: u64 = 0x4D4F_5341_4943_0001;

/// The leaf of `site` on a stalk of `stalk` metres, turned `turn` about the branch and up
/// by `rise`.
fn held(
    habit: &Habit,
    site: &Site,
    sky: Vec3,
    loose: Vec3,
    (turn, rise): (f32, f32),
    stalk: f32,
    length: f32,
) -> Blade {
    let out = Quat::from_axis_angle(site.along, turn) * site.out;
    // The stalk leaves the shoot at a wide angle, the lower ones wider, and one below a
    // level branch bends up round it.
    let wide = (50.0 + 30.0 * site.down).to_radians();
    let mut stem = out * wide.sin() + site.along * wide.cos();
    stem.y = stem.y.max(0.0) + rise;
    let stem = stem.normalize_or(Vec3::Y);
    let level = Vec3::new(stem.x, 0.0, stem.z);
    let level = level.normalize_or(Vec3::new(site.out.x, 0.0, site.out.z).normalize_or(Vec3::X));
    let mut normal = (sky + level * DIP + loose).normalize_or(Vec3::Y);
    if normal.y < STEEPEST {
        let flat = Vec3::new(normal.x, 0.0, normal.z).normalize_or(level);
        normal = flat * (1.0 - STEEPEST * STEEPEST).sqrt() + Vec3::Y * STEEPEST;
    }
    let dir = (level - normal * level.dot(normal)).normalize_or(level);
    let bare = (stalk - habit.drawn_stalk * length).max(0.12 * length);
    Blade {
        foot: stem * bare,
        dir,
        normal,
        length,
        width: length * habit.aspect * if site.dry { 0.8 } else { 1.0 },
        bend: -habit.droop - if site.dry { 0.6 } else { 0.0 },
        fold: if site.dry { 0.7 } else { 0.14 },
    }
}

impl Disc {
    fn of(blade: &Blade, bud: Vec3) -> Self {
        Self {
            centre: bud + blade.foot + blade.dir * blade.length * 0.52,
            normal: blade.normal,
            radius: blade.length * 0.45,
        }
    }

    /// The share of this blade that `others` further up shade. `None` when it lies over
    /// or under one of its own layer, which then goes to the front of the list: it is
    /// likely to be in the way of the next try as well.
    fn shaded(&self, others: &mut [Roof]) -> Option<f32> {
        let mut sum = 0.0;
        for i in 0..others.len() {
            let other = others[i];
            let between = other.centre - self.centre;
            let up = between.dot(other.light);
            let room = self.radius + other.radius;
            let aside = between.length_squared() - up * up;
            if aside >= room * room {
                continue;
            }
            let aside = aside.max(0.0).sqrt();
            let over = (room - aside) / self.radius.min(other.radius);
            if up.abs() < LAYER {
                if over > TOUCH {
                    others.swap(0, i);
                    return None;
                }
            } else if up > 0.0 && up < FAR {
                sum += (0.5 * over).min(1.0) * (1.0 - (up - LAYER) / (FAR - LAYER));
            }
        }
        Some(sum)
    }
}

/// A blade as it is built, and its stalk: two flat halves along the midrib, each folded
/// up about it.
struct Sheet {
    outline: &'static [(f32, f32)],
    centre: Vec3,
    /// How far any of the blade is from its centre.
    reach: f32,
    /// The foot of the card and the bend half way up.
    rows: [Vec3; 2],
    /// Which way each half runs and faces.
    dirs: [Vec3; 2],
    normals: [Vec3; 2],
    /// Which way the edges are folded up at the foot, the bend and the tip.
    lifts: [Vec3; 3],
    across: Vec3,
    /// The length of one half and half the width of the card.
    half: f32,
    wide: f32,
    fold: f32,
    /// The edge of the blade, all the way round.
    edge: Vec<Vec3>,
    /// From the bud to the foot of the blade.
    stalk: (Vec3, Vec3),
}

/// What is left free around a leaf, metres.
const GAP: f32 = 0.0025;
/// How far bark may stand out from a branch, metres.
const ROUGH: f32 = 0.003;
/// The radius of a stalk as the planner sees it.
const STALK: f32 = 0.0015;
/// The first stretch of a stalk sits on its own twig.
const SEATED: f32 = 0.008;
/// The steps in which a line is followed over a blade.
const STEP: f32 = 0.007;

impl Sheet {
    fn of(habit: &Habit, blade: &Blade, bud: Vec3) -> Self {
        let across = blade.dir.cross(blade.normal).normalize_or(Vec3::X);
        let turn = Quat::from_axis_angle(across, blade.bend * 0.5);
        let dirs = [turn * blade.dir, turn * (turn * blade.dir)];
        let normals = [turn * blade.normal, turn * (turn * blade.normal)];
        let half = blade.length * 0.5;
        let foot = bud + blade.foot;
        let rows = [foot, foot + dirs[0] * half];
        let wide = blade.width * 0.5;
        let reach = habit
            .outline
            .iter()
            .map(|&(v, w)| ((v * 2.0 - 1.0) * half).hypot(w * wide * (1.0 + blade.fold)))
            .fold(0.0, f32::max);
        Self {
            outline: habit.outline,
            centre: foot + dirs[0] * half,
            reach,
            rows,
            dirs,
            normals,
            lifts: [blade.normal, normals[0], normals[1]],
            across,
            half,
            wide,
            fold: blade.fold,
            edge: Vec::new(),
            stalk: (bud, foot),
        }
    }

    /// Works out the edge, which only a leaf that is clear of the wood needs.
    fn trace(&mut self) {
        let right = self.outline.iter().map(|&(v, w)| (v, w));
        let left = self.outline.iter().rev().map(|&(v, w)| (v, -w));
        self.edge = right.chain(left).map(|(v, w)| self.at(v, w)).collect();
    }

    /// The point of the blade at the height `v` of its card, `w` half-widths aside.
    fn at(&self, v: f32, w: f32) -> Vec3 {
        let part = usize::from(v > 0.5);
        let up = (v * 2.0 - part as f32) * self.half;
        let aside = w * self.wide;
        self.rows[part]
            + self.dirs[part] * up
            + self.across * aside
            + self.lift(v) * aside.abs() * self.fold
    }

    fn lift(&self, v: f32) -> Vec3 {
        let part = usize::from(v > 0.5);
        let up = (v * 2.0 - part as f32).clamp(0.0, 1.0);
        self.lifts[part].lerp(self.lifts[part + 1], up)
    }

    /// Where `p` is next to the blade: up its card, aside from the midrib, and over it.
    fn seen(&self, p: Vec3) -> Vec3 {
        let aside = (p - self.rows[1]).dot(self.across);
        // Laid flat, the point comes down by what the blade is folded up there.
        let mut seen = self.flat(p - self.normals[0] * aside.abs() * self.fold, aside);
        if self.fold > 0.3 {
            for _ in 0..3 {
                seen = self.flat(p - self.lift(seen.x) * aside.abs() * self.fold, aside);
            }
        }
        seen
    }

    /// [`Sheet::seen`] for a blade without a fold.
    fn flat(&self, p: Vec3, aside: f32) -> Vec3 {
        let part = usize::from((p - self.rows[1]).dot(self.dirs[0] + self.dirs[1]) > 0.0);
        let from = p - self.rows[part];
        Vec3::new(
            (from.dot(self.dirs[part]) + part as f32 * self.half) / (2.0 * self.half),
            aside,
            from.dot(self.normals[part]),
        )
    }

    /// Whether a point as [`Sheet::seen`] gives it is over or under the blade, or no
    /// further than `room` beside it.
    fn covers(&self, seen: Vec3, room: f32) -> bool {
        let spare = room / (2.0 * self.half);
        let (first, last) = (self.outline[0], self.outline[self.outline.len() - 1]);
        if seen.x < first.0 - spare || seen.x > last.0 + spare {
            return false;
        }
        // The widest the blade is within `room` up or down its card: beside a notch the
        // lobe next to it is what comes near.
        let (low, high) = (seen.x - spare, seen.x + spare);
        let at = |v: f32| {
            let v = v.clamp(first.0, last.0);
            let i = self.outline.partition_point(|&(at, _)| at < v).max(1);
            let ((a, from), (b, to)) = (self.outline[i - 1], self.outline[i]);
            from + (to - from) * ((v - a) / (b - a).max(1e-6))
        };
        let width = self
            .outline
            .iter()
            .filter(|&&(v, _)| v > low && v < high)
            .map(|&(_, w)| w)
            .fold(at(low).max(at(high)), f32::max);
        seen.y.abs() <= width * self.wide + room
    }

    /// Whether something round of `radius` from `a` to `b` goes through the blade or
    /// comes closer to it than [`GAP`].
    fn touches(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        let room = radius + GAP;
        let reach = self.reach + room;
        // Only what lies in the ball around the blade.
        let (along, from) = (b - a, a - self.centre);
        let (square, half) = (along.length_squared(), from.dot(along));
        let inside = half * half - square * (from.length_squared() - reach * reach);
        if inside < 0.0 {
            return false;
        }
        let (start, end) = if square > 1e-12 {
            let root = inside.sqrt();
            (
                ((-half - root) / square).max(0.0),
                ((-half + root) / square).min(1.0),
            )
        } else {
            (0.0, 0.0)
        };
        if start > end {
            return false;
        }
        let steps = (((end - start) * square.sqrt() / STEP).ceil() as u32).max(1);
        let mut before: Option<Vec3> = None;
        for k in 0..=steps {
            let t = start + (end - start) * k as f32 / steps as f32;
            let seen = self.seen(a + along * t);
            if seen.z.abs() < room && self.covers(seen, room) {
                return true;
            }
            if let Some(before) = before
                && before.z * seen.z < 0.0
                && self.covers(before.lerp(seen, before.z / (before.z - seen.z)), room)
            {
                return true;
            }
            before = Some(seen);
        }
        false
    }

    /// Whether the line from `a` to `b` comes within `radius` of the stalk, past the
    /// stretch that sits on its own twig.
    fn stalk_near(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        let (bud, foot) = self.stalk;
        let long = bud.distance(foot);
        if long <= SEATED {
            return false;
        }
        apart(bud.lerp(foot, SEATED / long), foot, a, b) < radius + STALK
    }

    /// Whether another leaf lies through this one or its stalk, or the other way round.
    fn meets(&self, other: &Self) -> bool {
        let ((a, b), (c, d)) = (self.stalk, other.stalk);
        self.touches(c, d, STALK)
            || other.touches(a, b, STALK)
            || self.stalk_near(c, d, STALK)
            || (self.centre.distance(other.centre) < self.reach + other.reach + GAP
                && (other.cut_by_edge_of(self) || self.cut_by_edge_of(other)))
    }

    fn cut_by_edge_of(&self, other: &Self) -> bool {
        let edge = &other.edge;
        (0..edge.len()).any(|i| self.touches(edge[i], edge[(i + 1) % edge.len()], 0.0))
    }

    /// Whether the leaf touches none of `others` and no `wood`. What it does touch goes to
    /// the front of its list, for it is likely to be in the way of the next try as well.
    fn free(&mut self, others: &mut [&Self], wood: &mut [Stretch]) -> bool {
        let met = wood
            .iter()
            .position(|&(a, b, r)| self.touches(a, b, r + ROUGH) || self.stalk_near(a, b, r));
        if let Some(i) = met {
            wood.swap(0, i);
            return false;
        }
        self.trace();
        if let Some(i) = others.iter().position(|other| self.meets(other)) {
            others.swap(0, i);
            return false;
        }
        true
    }
}

/// The point of the line from `a` to `b` that is nearest to `p`.
fn nearest(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let along = b - a;
    a + along * ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0)
}

/// How far the line from `a` to `b` is from the one from `c` to `d`.
fn apart(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f32 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv) = (u.length_squared(), u.dot(v), v.length_squared());
    let flat = uu * vv - uv * uv;
    let s = if flat > 1e-14 {
        ((uv * v.dot(w) - vv * u.dot(w)) / flat).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let other = nearest(c, d, a + u * s);
    nearest(a, b, other).distance(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three upright shoots a hand apart with a bud every 2 cm.
    fn shoots() -> Vec<Site> {
        let mut sites = Vec::new();
        for twig in 0..3usize {
            let foot = Vec3::new(twig as f32 * 0.1, 0.3, 0.0);
            for node in 0..20u32 {
                let a = node as f32 * 2.4;
                sites.push(Site {
                    twig,
                    node,
                    pos: foot + Vec3::Y * 0.02 * node as f32,
                    along: Vec3::Y,
                    out: Vec3::new(a.cos(), 0.0, a.sin()),
                    size: 1.0,
                    down: 1.0 - node as f32 / 19.0,
                    dry: false,
                });
            }
        }
        sites
    }

    const HABIT: Habit = Habit {
        leaf: 0.08,
        stalk: 0.045,
        drawn_stalk: 0.25,
        aspect: 1.04,
        droop: 0.3,
        outline: &[(0.0, 0.6), (0.5, 0.9), (0.95, 0.1)],
        area: 0.6,
        seed: 3,
    };

    #[test]
    fn blades_lie_side_by_side_in_the_light() {
        let sites = shoots();
        let mosaic = Mosaic::lay(&HABIT, &sites, &[]);
        let (kept, all) = (mosaic.discs.len(), sites.len());
        assert!(kept > 15 && kept < all, "{kept} of {all} buds have a leaf");
        for (i, a) in mosaic.discs.iter().enumerate() {
            assert!(
                a.normal.y >= STEEPEST - 1e-3,
                "a blade stands: {}",
                a.normal
            );
            for b in &mosaic.discs[..i] {
                let between = b.centre - a.centre;
                let aside = Vec3::new(between.x, 0.0, between.z).length();
                // Seen from above, within a layer; the light of a pair may lean a little.
                assert!(
                    between.y.abs() > 0.6 * LAYER || aside > 0.7 * (a.radius + b.radius),
                    "two blades {aside:.3} m apart, {:.3} m one over the other",
                    between.y
                );
            }
        }
        // The same buds carry the same leaves every time.
        let again = Mosaic::lay(&HABIT, &sites, &[]);
        assert_eq!(again.discs.len(), kept);
    }

    #[test]
    fn a_leaf_in_the_shade_is_larger_than_one_in_the_sun() {
        // One bud in the open over a roof of others, and one under it.
        let mut sites = shoots();
        sites.truncate(1);
        sites[0].pos = Vec3::new(0.0, 0.5, 0.0);
        for k in 0..400u32 {
            sites.push(Site {
                twig: 1,
                node: k,
                pos: Vec3::new((k % 20) as f32, 25.0, (k / 20) as f32) * 0.04
                    - Vec3::new(0.4, 0.0, 0.4),
                ..sites[0]
            });
        }
        let mosaic = Mosaic::lay(&HABIT, &sites, &[]);
        let under = mosaic.blade(0, 0).expect("a leaf in the half shade").length;
        let over: Vec<f32> = (0..400)
            .filter_map(|k| mosaic.blade(1, k))
            .map(|b| b.length)
            .collect();
        let mean = over.iter().sum::<f32>() / over.len() as f32;
        assert!(
            under > 1.08 * mean,
            "{under} in the shade, {mean} in the sun"
        );
    }
}
