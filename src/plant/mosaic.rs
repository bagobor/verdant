//! Where single leaves go: a leaf mosaic.
//!
//! A leaf on a stalk of its own is turned and moved by that stalk until its blade lies in
//! the light. The blades of a shrub therefore lie side by side, facing the sky or the open
//! side of the crown, with the stalks of the lower ones longer (Takenaka 1994; Yamada and
//! Suzuki 1996). [`Mosaic::lay`] does the same for a whole plant: it goes through the buds
//! from the brightest to the darkest, tries a set of stalks at each and keeps the blade
//! that lies in nobody's shade. A blade that finds no room grows smaller, and one that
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
}

/// A leaf that found its place.
#[derive(Clone, Copy)]
pub(super) struct Blade {
    /// From the bud to the foot of the leaf's card.
    pub foot: Vec3,
    /// Which way the midrib runs, and which way the blade faces.
    pub dir: Vec3,
    pub normal: Vec3,
    /// The length of its card.
    pub length: f32,
}

/// What the leaves of a plant are like.
pub(super) struct Habit {
    /// The length of a leaf's card and of its stalk.
    pub leaf: f32,
    pub stalk: f32,
    /// The share of the card that shows the end of the stalk.
    pub drawn_stalk: f32,
    /// Its blade's area, as a share of the square of the card's length.
    pub area: f32,
    pub seed: u32,
}

pub(super) struct Mosaic {
    blades: HashMap<(usize, u32), Blade>,
    discs: Vec<Disc>,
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
/// What it grows to where a full one finds no room.
const SMALLER: [f32; 3] = [1.0, 0.82, 0.66];

impl Mosaic {
    /// Places the leaves of all `sites`, clear of the `wood` (the two ends of every
    /// stretch of every branch).
    pub fn lay(habit: &Habit, sites: &[Site], wood: &[(Vec3, Vec3)]) -> Self {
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
            let reach = habit.stalk * 2.5 + 1.5 * length + FAR;
            let near: Vec<Disc> = mosaic
                .discs
                .iter()
                .copied()
                .filter(|d| d.centre.distance_squared(site.pos) < reach * reach)
                .collect();
            let close = habit.stalk * 2.5 + 1.5 * length;
            let wood: Vec<(Vec3, Vec3)> = wood
                .iter()
                .copied()
                .filter(|&(a, b)| {
                    let t = ((site.pos - a).dot(b - a) / (b - a).length_squared().max(1e-12))
                        .clamp(0.0, 1.0);
                    a.lerp(b, t).distance_squared(site.pos) < close * close
                })
                .collect();
            for shrink in SMALLER {
                let length = length * shrink;
                let mut best: Option<(f32, Blade, Disc)> = None;
                for (k, turn) in TURNS.into_iter().enumerate() {
                    for (j, long) in LENGTHS.into_iter().enumerate() {
                        let cost = 0.05 * k as f32 + 0.04 * j as f32;
                        if best.as_ref().is_some_and(|b| b.0 <= cost) {
                            continue;
                        }
                        let blade = held(
                            habit,
                            site,
                            sky,
                            loose,
                            turn.to_radians(),
                            stalk * long,
                            length,
                        );
                        let disc = Disc::of(&blade, site.pos);
                        // No leaf lies on the ground.
                        if disc.centre.y < disc.radius * 0.6 {
                            continue;
                        }
                        let Some(shaded) = disc.shaded(&near, sky) else {
                            continue;
                        };
                        let pierced = wood.iter().any(|&(a, b)| disc.cut_by(a, b));
                        let cost = cost + 0.8 * shaded + if pierced { 0.7 } else { 0.0 };
                        if best.as_ref().is_none_or(|b| cost < b.0) {
                            best = Some((cost, blade, disc));
                        }
                    }
                }
                if let Some((_, blade, disc)) = best {
                    mosaic.blades.insert((site.twig, site.node), blade);
                    mosaic.discs.push(disc);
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

    /// How many blades the line from `a` to `b` goes through.
    pub fn crossed(&self, a: Vec3, b: Vec3) -> usize {
        self.discs.iter().filter(|d| d.cut_by(a, b)).count()
    }
}

/// The share of the buds that are taken to carry a leaf before their places are known.
pub(super) const KEPT: f32 = 0.6;
/// How much the light from the side counts, see [`Canopy::brighter`].
const SIDE_LIGHT: f32 = 4.0;
/// How far a blade dips away from its stalk.
const DIP: f32 = 0.14;
const MOSAIC_SEED: u64 = 0x4D4F_5341_4943_0001;

/// The leaf of `site` on a stalk of `stalk` metres, turned `turn` about the branch.
fn held(
    habit: &Habit,
    site: &Site,
    sky: Vec3,
    loose: Vec3,
    turn: f32,
    stalk: f32,
    length: f32,
) -> Blade {
    let out = Quat::from_axis_angle(site.along, turn) * site.out;
    // The stalk leaves the shoot at a wide angle, the lower ones wider, and one below a
    // level branch bends up round it.
    let wide = (50.0 + 30.0 * site.down).to_radians();
    let mut stem = out * wide.sin() + site.along * wide.cos();
    stem.y = stem.y.max(0.0) + 0.15;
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

    /// The share of this blade that those further up shade, seen along the light from
    /// `sky`. `None` when it lies over or under one of its own layer.
    fn shaded(&self, others: &[Disc], sky: Vec3) -> Option<f32> {
        let mut sum = 0.0;
        for other in others {
            let between = other.centre - self.centre;
            let light = (sky + other.normal).normalize_or(sky);
            let up = between.dot(light);
            let aside = (between - light * up).length();
            let room = self.radius + other.radius;
            if aside >= room {
                continue;
            }
            let over = (room - aside) / self.radius.min(other.radius);
            if up.abs() < LAYER {
                if over > TOUCH {
                    return None;
                }
            } else if up > 0.0 && up < FAR {
                sum += (0.5 * over).min(1.0) * (1.0 - (up - LAYER) / (FAR - LAYER));
            }
        }
        Some(sum)
    }

    /// Whether the line from `a` to `b` goes through the blade.
    fn cut_by(&self, a: Vec3, b: Vec3) -> bool {
        let (u, v) = (
            (a - self.centre).dot(self.normal),
            (b - self.centre).dot(self.normal),
        );
        if u * v > 0.0 || u == v {
            return false;
        }
        let at = a.lerp(b, u / (u - v));
        at.distance_squared(self.centre) < (0.85 * self.radius).powi(2)
    }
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
                });
            }
        }
        sites
    }

    const HABIT: Habit = Habit {
        leaf: 0.08,
        stalk: 0.045,
        drawn_stalk: 0.25,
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
