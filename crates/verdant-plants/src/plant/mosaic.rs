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

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::rc::Rc;

use glam::{IVec3, Quat, Vec2, Vec3};

use super::light::{Canopy, Foliage};
use crate::meshdata::WordHasher;
use crate::relief::{MOST, Pose, Relief};
use crate::rng::Rng;

/// A bud that can carry a leaf.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Site {
    /// The branch it sits on, by the order in which branches are grown, and its number
    /// along that branch.
    pub twig: usize,
    /// With [`LENT`] set for a bud the branch had as a twig.
    pub node: u32,
    pub pos: Vec3,
    /// How thick the branch is there, as its radius, on a tree: `pos` is on its middle
    /// line, and the stalk has that much wood to come out of. A bush gives 0: its leaves
    /// stand on thin shoots, and a stalk on one starts on the middle line.
    pub radius: f32,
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
    /// Whether its leaf goes without the pair of leaflets at the foot, see
    /// [`Relief::of_three`].
    pub three: bool,
}

/// The end of a side shoot that bears a panicle, or a bud that bears a cyme.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bearer {
    /// The branch, as in [`Site::twig`], and the bud on it.
    pub twig: usize,
    pub node: u32,
    pub pos: Vec3,
    /// Which way the panicle or the stalk of the cyme would like to point.
    pub dir: Vec3,
    /// The length of that, and how far its berries or flowers reach from its axis.
    pub length: f32,
    pub reach: f32,
    /// How far it may turn aside from `dir` to find its room, as the tangent of the
    /// angle: [`ASIDE_MOST`] for what a stiff stalk holds out, next to nothing for
    /// what hangs by its own weight.
    pub aside: f32,
    /// For a cyme, how far below the end of its stalk its fruits hang: from the middle of the
    /// highest to that of the lowest.
    pub hang: Option<(f32, f32)>,
}

/// A leaf that found its place.
#[derive(Clone, Copy)]
pub(super) struct Blade {
    /// From the bud to the end of the stalk.
    pub stalk: Vec3,
    /// Which way the midrib runs, and which way the blade faces.
    pub dir: Vec3,
    pub normal: Vec3,
    /// The length of its card.
    pub length: f32,
    pub pose: Pose,
    /// As [`Site::three`].
    pub three: bool,
}

/// A stretch of wood: its two ends and its radius.
pub(super) type Stretch = (Vec3, Vec3, f32);

/// What the leaves of a plant are like.
pub(super) struct Habit {
    /// The length of a leaf's card and of its stalk.
    pub leaf: f32,
    pub stalk: f32,
    /// The pattern of a blade, that of a leaf of three, and how much of their relief the
    /// leaves have.
    pub relief: Rc<Relief>,
    pub three: Rc<Relief>,
    pub amount: f32,
    /// The width of the card, as a share of its length.
    pub aspect: f32,
    /// How far a blade bends down from the end of its stalk to its tip, radians.
    pub droop: f32,
    /// Half the width of the blade on its card at heights from 0, the foot, to 1.
    pub outline: &'static [(f32, f32)],
    /// That of a leaf of three.
    pub outline_three: &'static [(f32, f32)],
    /// Its blade's area, as a share of the square of the card's length.
    pub area: f32,
    /// How far a blade may turn from the sky to the open side, see [`BUSH`] and [`MOUND`].
    pub stance: Stance,
    /// The share of the open sky's light below which a bud grows no leaf: [`DARKEST`], or
    /// more on a plant that sheds what stands in deeper shade than that.
    pub darkest: f32,
    /// Follows a line at a quarter of the step where it runs close to a blade. Between
    /// two samples that are both over a folded blade a line can pass through the ridge
    /// of the fold: a stalk went through another leaf's midrib that way. On for the
    /// black locust's leaf. The ash and the rowan have the same hole and keep the
    /// places their leaves have.
    pub fine: bool,
    pub seed: u32,
}

/// The most the side counts next to the sky for a blade, and the steepest one stands at its
/// foot, as the rise of its normal.
#[derive(Clone, Copy)]
pub(super) struct Stance {
    side: f32,
    steepest: f32,
    /// The steps in which a line is followed over a blade, metres: short ones where blades
    /// are steep, for a line could go in and out of a fold between two long ones.
    step: f32,
}

/// On a bush that light gets into from all sides: 40 degrees.
pub(super) const BUSH: Stance = Stance {
    side: 0.6,
    steepest: 0.766,
    step: 0.007,
};
/// On a closed mound, whose flanks see only half of the sky: 60 degrees.
pub(super) const MOUND: Stance = Stance {
    side: 1.5,
    steepest: 0.5,
    step: 0.0035,
};
/// On the crown of a tree, which is closed as a mound is: its flanks see half of the sky
/// and their leaves face out to it. Its leaves are large, and a line over one is followed
/// in longer steps.
pub(super) const CROWN: Stance = Stance {
    side: 1.5,
    steepest: 0.5,
    step: 0.02,
};

/// Marks the buds a branch had as a twig and holds until its shoots have come out, among
/// those it has as a branch. Its leaves are the ones the twig had.
pub(super) const LENT: u32 = 1 << 31;

pub(super) struct Mosaic {
    blades: HashMap<(usize, u32), Blade>,
    discs: Vec<Disc>,
    sheets: Vec<Sheet>,
    wood: Vec<Stretch>,
    /// Where the sheets and the wood are, by their numbers.
    sheets_at: Cells,
    wood_at: Cells,
    /// Where the panicles and cymes point and how long they are, by their branch and bud.
    panicles: HashMap<(usize, u32), (Vec3, f32)>,
    /// The branches that carry a leaf.
    fed: HashSet<usize>,
    /// The highest bud.
    pub top: f32,
}

/// A blade as the planner sees it.
#[derive(Clone, Copy)]
struct Disc {
    centre: Vec3,
    normal: Vec3,
    radius: f32,
    /// A narrow blade is a disc drawn out along its midrib: from its middle to the last place
    /// the middle of the disc gets to.
    half: Vec3,
}

/// A blade that may shade a new one, and the way the light between the two comes.
#[derive(Clone, Copy)]
struct Roof {
    centre: Vec3,
    light: Vec3,
    radius: f32,
    half: Vec3,
    /// The length of `half`.
    long: f32,
}

/// The size of a leaf in full light and in deep shade, next to the mean: shade leaves are
/// larger and thinner.
const SUN_LEAF: f32 = 0.86;
const SHADE_LEAF: f32 = 1.25;
/// Below this share of the open sky's light a leaf costs more than it earns.
pub(super) const DARKEST: f32 = 0.08;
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
    /// Places the panicles of all `bearers` clear of the `wood` and of each other, then the
    /// leaves of all `sites`, clear of both.
    pub fn lay(habit: &Habit, sites: &[Site], wood: &[Stretch], bearers: &[Bearer]) -> Self {
        let (panicles, room) = stand(bearers, wood);
        let wood: Vec<Stretch> = wood.iter().copied().chain(room).collect();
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
        let mut discs_at = Cells::default();
        let mut wood_at = Cells::default();
        for (i, stretch) in wood.iter().enumerate() {
            wood_at.add(i, stretch);
        }
        let mut mosaic = Self {
            blades: HashMap::with_capacity(sites.len()),
            discs: Vec::with_capacity(sites.len()),
            sheets: Vec::with_capacity(sites.len()),
            sheets_at: Cells::default(),
            wood,
            wood_at,
            panicles,
            fed: HashSet::new(),
            top: sites.iter().map(|s| s.pos.y).fold(0.0, f32::max),
        };
        for (light, i) in order {
            if light < habit.darkest {
                break;
            }
            let site = &sites[i];
            let mut r = Rng::new(
                (u64::from(habit.seed) << 32)
                    ^ (site.twig as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(site.node & !LENT).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                    ^ MOSAIC_SEED,
            );
            // The brighter side: up, and out of the crown on its flanks.
            let side = canopy.brighter(site.pos);
            let side = Vec3::new(side.x, 0.0, side.z) * SIDE_LIGHT;
            let sky = (Vec3::Y + side.clamp_length_max(habit.stance.side)).normalize();
            let shade = (1.0 - light).clamp(0.0, 1.0);
            let length = habit.leaf
                * site.size
                * (SUN_LEAF + (SHADE_LEAF - SUN_LEAF) * shade)
                * r.range(0.9, 1.1);
            let stalk = habit.stalk * site.size.sqrt() * (0.7 + 0.6 * site.down);
            let loose = r.unit_vec3() * 0.12;
            let mut pose = if site.dry {
                Pose::dry(&mut r)
            } else if habit.relief.feather {
                Pose::feather(habit.amount, habit.droop, light, &mut r)
            } else {
                Pose::of(habit.amount, habit.droop, light, &mut r)
            };
            for lobe in &mut pose.lobes {
                *lobe *= habit.relief.loose;
            }
            // The centre of its blade comes no further than this from the bud.
            let span =
                stalk * LENGTHS[LENGTHS.len() - 1] + (site.radius - THIN).max(0.0) + 0.6 * length;
            let far = (span + FAR).hypot(span + 0.5 * length);
            let mut near: Vec<Roof> = discs_at
                .near(site.pos, far)
                .into_iter()
                .filter_map(|i| {
                    let d = &mosaic.discs[i];
                    let light = (sky + d.normal).normalize_or(sky);
                    let between = d.centre - site.pos;
                    let up = between.dot(light);
                    let aside = (between - light * up).length_squared();
                    let room = span + 0.5 * length + d.radius + d.half.length();
                    (up > -span - LAYER && up < span + FAR && aside < room * room).then_some(Roof {
                        centre: d.centre,
                        light,
                        radius: d.radius,
                        half: d.half,
                        long: d.half.length(),
                    })
                })
                .collect();
            let close = span + length;
            let mut sheets: Vec<&Sheet> = mosaic
                .sheets_at
                .near(site.pos, close)
                .into_iter()
                .map(|i| &mosaic.sheets[i])
                .filter(|s| {
                    let room = span + length + s.reach.max(s.stalk.0.distance(s.centre));
                    s.centre.distance_squared(site.pos) < room * room
                })
                .collect();
            let mut wood: Vec<Stretch> = mosaic
                .wood_at
                .near(site.pos, close)
                .into_iter()
                .map(|i| mosaic.wood[i])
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
                            (site, pose, habit),
                            sky,
                            loose,
                            (turn.to_radians(), rise),
                            stalk * long,
                            length,
                        );
                        let disc = Disc::of(habit, &blade, site.pos);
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
                        sheet.stout = site.radius > THIN;
                        if sheet.free(&mut sheets, &mut wood) {
                            best = Some((cost, blade, disc, sheet));
                        }
                    }
                }
                if let Some((_, blade, disc, sheet)) = best {
                    mosaic.blades.insert((site.twig, site.node), blade);
                    mosaic.fed.insert(site.twig);
                    let wide = disc.radius + disc.half.length();
                    discs_at.add_ball(mosaic.discs.len(), disc.centre, wide);
                    let wide = sheet.around();
                    let sheets_at = &mut mosaic.sheets_at;
                    sheets_at.add_ball(mosaic.sheets.len(), sheet.centre, wide);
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

    /// Which way the panicle or cyme of bud `node` on branch `twig` points and how long it is,
    /// if there is room for it.
    pub fn panicle(&self, twig: usize, node: u32) -> Option<(Vec3, f32)> {
        self.panicles.get(&(twig, node)).copied()
    }

    /// Whether branch `twig` carries any leaf.
    pub fn feeds(&self, twig: usize) -> bool {
        self.fed.contains(&twig)
    }

    /// The leaves and the wood that come within `reach` of `p`.
    pub fn near(&self, p: Vec3, reach: f32) -> Near<'_> {
        let by = |&(a, b, r): &Stretch| nearest(a, b, p).distance(p) < reach + r;
        Near {
            sheets: self
                .sheets_at
                .near(p, reach + GAP)
                .into_iter()
                .map(|i| &self.sheets[i])
                .filter(|s| {
                    let (bud, joint) = s.stalk;
                    s.centre.distance(p) < s.reach + GAP + reach
                        || nearest(bud, joint, p).distance(p) < reach + STALK
                })
                .collect(),
            wood: self
                .wood_at
                .near(p, reach)
                .into_iter()
                .map(|i| self.wood[i])
                .filter(by)
                .collect(),
        }
    }
}

/// The directions a panicle tries about the one it would like, and how far it turns aside.
const ASIDE: u32 = 12;
pub(super) const ASIDE_MOST: f32 = 0.8;
/// The share of a panicle, from its foot, that is bare stalk.
pub(super) const BARE_STALK: f32 = 0.2;

/// Finds each of the `bearers` a direction in which its panicle touches neither `wood` nor
/// another panicle, and tells what room they take.
fn stand(
    bearers: &[Bearer],
    wood: &[Stretch],
) -> (HashMap<(usize, u32), (Vec3, f32)>, Vec<Stretch>) {
    let mut panicles = HashMap::with_capacity(bearers.len());
    let mut room: Vec<Stretch> = Vec::with_capacity(bearers.len());
    // A tree hangs thousands of racemes: each looks only at what is near it.
    let mut cells = Cells::default();
    for (i, stretch) in wood.iter().enumerate() {
        cells.add(i, stretch);
    }
    for (number, bearer) in bearers.iter().enumerate() {
        let spin = number as f32 * 2.399_963;
        if let Some(hang) = bearer.hang {
            if let Some((dir, taken)) = hung(bearer, hang, spin, (wood, &room), &cells) {
                panicles.insert((bearer.twig, bearer.node), (dir, bearer.length));
                let end = bearer.pos + dir * bearer.length;
                // What stands looks for its room among the cells, see below.
                for taken in [taken, (bearer.pos + dir * bearer.length * 0.3, end, 0.002)] {
                    cells.add(wood.len() + room.len(), &taken);
                    room.push(taken);
                }
            }
            continue;
        }
        let found = [1.0, 0.75].into_iter().find_map(|share| {
            let length = bearer.length * share;
            (0..ASIDE).find_map(|k| {
                let a = spin + k as f32 * 2.399_963;
                let aside =
                    Vec3::new(a.cos(), 0.0, a.sin()) * bearer.aside * k as f32 / ASIDE as f32;
                let dir = (bearer.dir + aside).normalize_or(Vec3::Y);
                let from = bearer.pos + dir * length * (BARE_STALK + 0.1);
                let to = bearer.pos + dir * length;
                let clear = |&(a, b, r): &Stretch| apart(from, to, a, b) > bearer.reach + r;
                let all = |i: usize| clear(wood.get(i).unwrap_or_else(|| &room[i - wood.len()]));
                (from.y.min(to.y) > bearer.reach
                    && cells.all(bearer.pos, bearer.length + bearer.reach, all))
                .then_some((dir, length, (from, to, bearer.reach)))
            })
        });
        if let Some((dir, length, taken)) = found {
            panicles.insert((bearer.twig, bearer.node), (dir, length));
            // Leaves keep off its bare stalk too, which bends a little.
            let foot = bearer.pos + dir * length * 0.1;
            for taken in [taken, (foot, taken.0, 0.04 * length)] {
                cells.add(wood.len() + room.len(), &taken);
                room.push(taken);
            }
        }
    }
    (panicles, room)
}

/// Stretches and balls by the cells of a grid, to find those near a place without asking
/// each.
#[derive(Default)]
pub(super) struct Cells {
    cells: HashMap<IVec3, Vec<usize>, BuildHasherDefault<WordHasher>>,
    /// Those too thick for the grid: every search asks them.
    thick: Vec<usize>,
    /// The radius of the largest ball: they are filed by their middles.
    widest: f32,
}

impl Cells {
    /// The edge of a cell, metres.
    const EDGE: f32 = 0.5;

    fn cell(p: Vec3) -> IVec3 {
        (p / Self::EDGE).floor().as_ivec3()
    }

    /// Files stretch number `index`.
    pub(super) fn add(&mut self, index: usize, &(a, b, r): &Stretch) {
        // Piece by piece, or a long one that runs askew would fill a block of cells.
        let pieces = (a.distance(b) / Self::EDGE).ceil().max(1.0);
        let r = Vec3::splat(r * 1.001 + 1e-4);
        if r.x > 4.0 * Self::EDGE {
            self.thick.push(index);
            return;
        }
        for k in 0..pieces as u32 {
            let from = a.lerp(b, k as f32 / pieces);
            let to = a.lerp(b, (k + 1) as f32 / pieces);
            let (low, high) = (from.min(to) - r, from.max(to) + r);
            for cell in block(Self::cell(low), Self::cell(high)) {
                let filed = self.cells.entry(cell).or_default();
                if filed.last() != Some(&index) {
                    filed.push(index);
                }
            }
        }
    }

    /// Files ball number `index`.
    fn add_ball(&mut self, index: usize, centre: Vec3, radius: f32) {
        let cell = Self::cell(centre);
        self.cells.entry(cell).or_default().push(index);
        self.widest = self.widest.max(radius);
    }

    /// The numbers of those that come within `reach` of `at`, and of some others, each
    /// once and from the first up: what is made of them does not depend on the grid.
    pub(super) fn near(&self, at: Vec3, reach: f32) -> Vec<usize> {
        // A little more than asked, for the rounding.
        let reach = Vec3::splat((reach + self.widest) * 1.001 + 1e-4);
        let mut found = self.thick.clone();
        for cell in block(Self::cell(at - reach), Self::cell(at + reach)) {
            if let Some(filed) = self.cells.get(&cell) {
                found.extend_from_slice(filed);
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Whether `ok` holds for every one that comes within `reach` of `at`. It may be asked
    /// about others too, and about one more than once.
    pub(super) fn all(&self, at: Vec3, reach: f32, ok: impl Fn(usize) -> bool) -> bool {
        // A little more than asked, for the rounding.
        let reach = Vec3::splat((reach + self.widest) * 1.001 + 1e-4);
        self.thick.iter().all(|&i| ok(i))
            && block(Self::cell(at - reach), Self::cell(at + reach))
                .filter_map(|cell| self.cells.get(&cell))
                .all(|filed| filed.iter().all(|&i| ok(i)))
    }
}

/// The cells from `low` to `high`.
fn block(low: IVec3, high: IVec3) -> impl Iterator<Item = IVec3> {
    (low.x..=high.x).flat_map(move |x| {
        (low.y..=high.y).flat_map(move |y| (low.z..=high.z).map(move |z| IVec3::new(x, y, z)))
    })
}

/// How far a cyme's stalk turns aside at most.
const ASIDE_HUNG: f32 = 1.8;

/// Finds the stalk of a cyme a direction in which the fruits that hang from its end, from
/// `high` to `low` under it, touch neither `wood` nor those of another, and tells the room
/// they take.
fn hung(
    bearer: &Bearer,
    (high, low): (f32, f32),
    spin: f32,
    (wood, room): (&[Stretch], &[Stretch]),
    cells: &Cells,
) -> Option<(Vec3, Stretch)> {
    let reach = bearer.length + low + bearer.reach;
    let near = |&(a, b, r): &Stretch| nearest(a, b, bearer.pos).distance(bearer.pos) < reach + r;
    let numbered = |i: usize| *wood.get(i).unwrap_or_else(|| &room[i - wood.len()]);
    let found = cells.near(bearer.pos, reach).into_iter();
    let around: Vec<Stretch> = found.map(numbered).filter(near).collect();
    (0..2 * ASIDE).find_map(|k| {
        let a = spin + k as f32 * 2.399_963;
        let share = k as f32 / (2 * ASIDE) as f32;
        let aside = Vec3::new(a.cos(), 0.0, a.sin()) * ASIDE_HUNG * share;
        let dir = (bearer.dir + aside).normalize_or(Vec3::Y);
        let end = bearer.pos + dir * bearer.length;
        let (from, to) = (end - Vec3::Y * high, end - Vec3::Y * low);
        let clear = |&(a, b, r): &Stretch| apart(from, to, a, b) > bearer.reach + r;
        (to.y > 2.0 * bearer.reach && around.iter().all(clear))
            .then_some((dir, (from, to, bearer.reach)))
    })
}

/// What is around a place, see [`Mosaic::near`].
pub(super) struct Near<'a> {
    sheets: Vec<&'a Sheet>,
    wood: Vec<Stretch>,
}

impl Near<'_> {
    /// Whether a leaf or its stalk comes within `radius` of the line from `a` to `b`.
    pub fn leaf_at(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        self.sheets
            .iter()
            .any(|s| s.touches(a, b, radius) || s.stalk_near(a, b, radius))
    }

    /// Whether a leaf or its stalk goes into the ball of `radius` about `p`. A steep part of
    /// a blade is nearer than it looks along the way the leaf faces, so lines through the
    /// ball are followed too.
    pub fn leaf_in(&self, p: Vec3, radius: f32) -> bool {
        self.leaf_at(p, p, radius)
            || Vec3::AXES
                .iter()
                .any(|&way| self.leaf_at(p - way * radius, p + way * radius, 0.0))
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
    (site, mut pose, habit): (&Site, Pose, &Habit),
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
    let steepest = habit.stance.steepest;
    if normal.y < steepest {
        let flat = Vec3::new(normal.x, 0.0, normal.z).normalize_or(level);
        normal = flat * (1.0 - steepest * steepest).sqrt() + Vec3::Y * steepest;
    }
    let dir = (level - normal * level.dot(normal)).normalize_or(level);
    // A dried leaf hangs from the end of its stalk, shrunk.
    let (dir, normal, length) = if site.dry {
        let turn = Quat::from_axis_angle(dir.cross(normal).normalize_or(Vec3::X), -0.7);
        (turn * dir, turn * normal, length * 0.8)
    } else {
        (dir, normal, length)
    };
    let back = Vec3::new(
        -stem.dot(dir),
        stem.dot(dir.cross(normal)),
        -stem.dot(normal),
    );
    // A feather has no lobes at its foot, and the corners of its stretches are its own.
    if !habit.relief.feather {
        pose.clear(back.z / back.x.hypot(back.y).max(0.1), habit.relief.foot);
    }
    // Out of a stout twig on the side the stalk leaves to.
    let sunk = (site.radius - THIN).max(0.0);
    let bark = if sunk > 0.0 {
        (stem - site.along * stem.dot(site.along)).normalize_or(out) * sunk
    } else {
        Vec3::ZERO
    };
    Blade {
        // The lobes at the foot reach back beside the stalk and need room there.
        stalk: bark
            + stem
                * stalk.max(if habit.relief.joint <= 0.0 {
                    0.0
                } else if site.three {
                    0.2 * length
                } else {
                    0.4 * length
                }),
        dir,
        normal,
        length,
        pose,
        three: site.three,
    }
}

impl Disc {
    fn of(habit: &Habit, blade: &Blade, bud: Vec3) -> Self {
        let narrow = habit.relief.joint <= 0.0;
        let wide = if narrow {
            (0.46 * habit.aspect).min(0.45)
        } else {
            0.45
        };
        Self {
            centre: bud + blade.stalk + blade.dir * blade.length * habit.relief.middle(),
            normal: blade.normal,
            radius: blade.length * wide,
            half: if narrow {
                blade.dir * blade.length * (0.42 - wide).max(0.0)
            } else {
                Vec3::ZERO
            },
        }
    }

    /// The share of this blade that `others` further up shade. `None` when it lies over
    /// or under one of its own layer, which then goes to the front of the list: it is
    /// likely to be in the way of the next try as well.
    fn shaded(&self, others: &mut [Roof]) -> Option<f32> {
        let mut sum = 0.0;
        let long = self.half.length();
        for i in 0..others.len() {
            let other = others[i];
            let between = other.centre - self.centre;
            let up = between.dot(other.light);
            if up <= -LAYER || up >= FAR {
                continue;
            }
            let room = self.radius + other.radius;
            // Too far aside even if the midribs pointed at each other; a little more than
            // that, for the rounding.
            let most = (room + long + other.long) * 1.001 + 1e-4;
            if between.length_squared() - up * up > most * most {
                continue;
            }
            let aside = if self.half == Vec3::ZERO {
                between.length_squared() - up * up
            } else {
                // How far the two midribs are apart as the light sees them.
                let flat = |v: Vec3| v - other.light * v.dot(other.light);
                let (own, its, to) = (flat(self.half), flat(other.half), flat(between));
                apart(-own, own, to - its, to + its).powi(2)
            };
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

/// A blade as it is built, and its stalk.
struct Sheet {
    outline: &'static [(f32, f32)],
    relief: Rc<Relief>,
    /// The heights of the points of the relief over the plane through `joint`.
    heights: [f32; MOST],
    /// The lowest and the highest of them, metres.
    span: (f32, f32),
    /// The middle of the blade, and how far any of it is from there.
    centre: Vec3,
    reach: f32,
    /// Where the stalk ends, and the axes of the blade.
    joint: Vec3,
    dir: Vec3,
    normal: Vec3,
    across: Vec3,
    /// The length of the card and half its width, and how far aside the blade gets.
    length: f32,
    wide: f32,
    widest: f32,
    /// As [`Stance::step`].
    step: f32,
    /// See [`Habit::fine`].
    fine: bool,
    /// The edge of the blade, all the way round, and its valleys and ridges.
    lines: Vec<(Vec3, Vec3)>,
    /// From the bud to the end of the stalk.
    stalk: (Vec3, Vec3),
    /// Whether it grows from a stout twig, see [`THIN`].
    stout: bool,
}

/// What is left free around a leaf, metres.
const GAP: f32 = 0.0025;
/// How far bark may stand out from a branch, metres.
const ROUGH: f32 = 0.003;
/// The radius of a stalk as the planner sees it.
const STALK: f32 = 0.0015;
/// The first stretch of a stalk sits on its own twig: this much of it on a thin one.
const SEATED: f32 = 0.008;
/// A twig up to this thick, as its radius, is thin: a stalk starts on its middle line.
/// On a stouter one it starts this far under the bark, on the side it leaves to.
const THIN: f32 = 0.004;

impl Sheet {
    fn of(habit: &Habit, blade: &Blade, bud: Vec3) -> Self {
        let relief = if blade.three {
            Rc::clone(&habit.three)
        } else {
            Rc::clone(&habit.relief)
        };
        let heights = relief.heights(&blade.pose);
        let joint = bud + blade.stalk;
        let reach = relief
            .points()
            .zip(heights)
            .map(|(at, height)| (at - Vec2::Y * relief.middle()).extend(height).length())
            .fold(0.0, f32::max);
        let outline = if blade.three {
            habit.outline_three
        } else {
            habit.outline
        };
        let wide = blade.length * habit.aspect * 0.5;
        let used = &heights[..relief.points().count()];
        let low = used.iter().copied().fold(f32::MAX, f32::min);
        let high = used.iter().copied().fold(f32::MIN, f32::max);
        Self {
            outline,
            heights,
            // A little more for what is beside the pattern.
            span: ((low - 0.03) * blade.length, (high + 0.03) * blade.length),
            centre: joint + blade.dir * blade.length * relief.middle(),
            reach: reach * blade.length,
            joint,
            dir: blade.dir,
            normal: blade.normal,
            across: blade.dir.cross(blade.normal).normalize_or(Vec3::X),
            length: blade.length,
            wide,
            widest: wide * outline.iter().map(|&(_, w)| w).fold(0.0, f32::max),
            lines: Vec::new(),
            step: habit.stance.step,
            fine: habit.fine,
            stalk: (bud, joint),
            stout: false,
            relief,
        }
    }

    /// The radius of a ball about its middle that holds the blade and its stalk.
    fn around(&self) -> f32 {
        let (bud, joint) = self.stalk;
        let stalk = bud.distance(self.centre).max(joint.distance(self.centre));
        self.reach.max(stalk)
    }

    /// Works out the edge and the creases, which only a leaf that is clear of the wood
    /// needs.
    fn trace(&mut self) {
        let right = self.outline.iter().map(|&(v, w)| (v, w));
        let left = self.outline.iter().rev().map(|&(v, w)| (v, -w));
        let edge: Vec<Vec2> = right
            .chain(left)
            .map(|(v, w)| Vec2::new(w * self.wide / self.length, v - self.relief.joint))
            .collect();
        let mut lines = Vec::with_capacity(2 * edge.len() + 20);
        for (i, &from) in edge.iter().enumerate() {
            let to = edge[(i + 1) % edge.len()];
            // The edge goes up and down between two points of the outline.
            let middle = self.at((from + to) * 0.5);
            lines.push((self.at(from), middle));
            lines.push((middle, self.at(to)));
        }
        // On a feather each point at its own height: where it folds, the two stretches of
        // a side part, and the point at the edge is there twice, once for each.
        let own = self.relief.feather;
        let lifted = |(at, &height): (Vec2, &f32)| {
            if own {
                let flat = self.across * at.x + self.dir * at.y;
                self.joint + (flat + self.normal * height) * self.length
            } else {
                self.at(at)
            }
        };
        let points: Vec<Vec3> = self
            .relief
            .points()
            .zip(&self.heights)
            .map(lifted)
            .collect();
        let creases = self.relief.creases.iter();
        lines.extend(creases.map(|&(a, b)| (points[a], points[b])));
        self.lines = lines;
    }

    /// The point of the blade at `at`, across and along from the joint, in card lengths.
    fn at(&self, at: Vec2) -> Vec3 {
        let height = self.relief.height(&self.heights, at);
        self.joint + (self.across * at.x + self.dir * at.y + self.normal * height) * self.length
    }

    /// Where `p` is next to the blade: up its card, aside from the midrib, and over it.
    fn seen(&self, p: Vec3) -> Vec3 {
        let from = p - self.joint;
        let (aside, up) = (from.dot(self.across), from.dot(self.dir) / self.length);
        let height = self
            .relief
            .height(&self.heights, Vec2::new(aside / self.length, up));
        Vec3::new(
            up + self.relief.joint,
            aside,
            from.dot(self.normal) - height * self.length,
        )
    }

    /// Whether a point as [`Sheet::seen`] gives it is over or under the blade, or no
    /// further than `room` beside it.
    fn covers(&self, seen: Vec3, room: f32) -> bool {
        let spare = room / self.length;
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
        // Most of what comes near passes over the whole blade or under it.
        let over = (a - self.joint).dot(self.normal);
        let rise = along.dot(self.normal);
        let (first, last) = (over + rise * start, over + rise * end);
        if first.min(last) > self.span.1 + room || first.max(last) < self.span.0 - room {
            return false;
        }
        // Much of the rest passes beside it: the same along the other two axes.
        let (first, last) = (a + along * start - self.joint, a + along * end - self.joint);
        let beside = |axis: Vec3, low: f32, high: f32| {
            let (first, last) = (first.dot(axis), last.dot(axis));
            first.min(last) > high + 1e-4 || first.max(last) < low - 1e-4
        };
        let (foot, tip) = (self.outline[0].0, self.outline[self.outline.len() - 1].0);
        let up = |v: f32| (v - self.relief.joint) * self.length;
        if beside(self.across, -self.widest - room, self.widest + room)
            || beside(self.dir, up(foot) - room, up(tip) + room)
        {
            return false;
        }
        let steps = (((end - start) * square.sqrt() / self.step).ceil() as u32).max(1);
        let mut before: Option<Vec3> = None;
        for k in 0..=steps {
            let t = start + (end - start) * k as f32 / steps as f32;
            let seen = self.seen(a + along * t);
            if seen.z.abs() < room && self.covers(seen, room) {
                return true;
            }
            // Where the line goes through the blade between two points on it.
            let through = |from: Vec3, to: Vec3| {
                from.z * to.z < 0.0 && self.covers(from.lerp(to, from.z / (from.z - to.z)), room)
            };
            if let Some(before) = before {
                if through(before, seen) {
                    return true;
                }
                if self.fine && before.z.abs().min(seen.z.abs()) < self.step * 0.5 {
                    let back = (end - start) / steps as f32;
                    let mut last = before;
                    for q in (1..4).rev() {
                        let between = self.seen(a + along * (t - back * q as f32 / 4.0));
                        if (between.z.abs() < room && self.covers(between, room))
                            || through(last, between)
                        {
                            return true;
                        }
                        last = between;
                    }
                    if through(last, seen) {
                        return true;
                    }
                }
            }
            before = Some(seen);
        }
        false
    }

    /// Whether the line from `a` to `b` comes within `radius` of the stalk, past the
    /// stretch that sits on its own twig.
    fn stalk_near(&self, a: Vec3, b: Vec3, radius: f32) -> bool {
        let (bud, foot) = self.stalk;
        // A stalk that starts inside wood stouter than that stretch is long grows out
        // of it: it is clear of that wood once its end is.
        if self.stout && radius + STALK > SEATED && nearest(a, b, bud).distance(bud) < radius {
            return nearest(a, b, foot).distance(foot) < radius + STALK;
        }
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
                && (other.cut_by_lines_of(self) || self.cut_by_lines_of(other)))
    }

    fn cut_by_lines_of(&self, other: &Self) -> bool {
        other.lines.iter().any(|&(a, b)| self.touches(a, b, 0.0))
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
pub(super) fn nearest(a: Vec3, b: Vec3, p: Vec3) -> Vec3 {
    let along = b - a;
    a + along * ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0)
}

/// How far the line from `a` to `b` is from the one from `c` to `d`.
pub(super) fn apart(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f32 {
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
    use crate::relief::Cut;
    use crate::texture::LeafShape;

    #[test]
    fn a_grid_finds_all_that_comes_near() {
        let mut rng = Rng::new(5);
        let mut place = |wide: f32| {
            Vec3::new(
                rng.range(-wide, wide),
                rng.range(-wide, wide),
                rng.range(-wide, wide),
            )
        };
        let (mut wood, mut balls) = (Cells::default(), Cells::default());
        let mut stretches: Vec<Stretch> = Vec::new();
        for i in 0..400 {
            let foot = place(4.0);
            let long = [0.02, 0.4, 3.0][i % 3];
            let thick = if i % 50 == 0 { 2.5 } else { place(0.2).x.abs() };
            let stretch = (foot, foot + place(long), thick);
            wood.add(i, &stretch);
            balls.add_ball(i, foot, thick);
            stretches.push(stretch);
        }
        for i in 0..400 {
            let (at, reach) = (place(5.0), [0.01, 0.2, 1.1][i % 3]);
            let (found, held) = (wood.near(at, reach), balls.near(at, reach));
            assert!(found.is_sorted() && held.is_sorted());
            for (k, &(a, b, thick)) in stretches.iter().enumerate() {
                if nearest(a, b, at).distance(at) <= reach + thick {
                    assert!(found.contains(&k), "stretch {k} is near {at}");
                    assert!(!wood.all(at, reach, |i| i != k), "stretch {k} is near {at}");
                }
                if a.distance(at) <= reach + thick {
                    assert!(held.contains(&k), "ball {k} is near {at}");
                }
            }
        }
    }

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
                    radius: 0.0,
                    along: Vec3::Y,
                    out: Vec3::new(a.cos(), 0.0, a.sin()),
                    size: 1.0,
                    down: 1.0 - node as f32 / 19.0,
                    dry: false,
                    three: false,
                });
            }
        }
        sites
    }

    fn habit() -> Habit {
        let shape = LeafShape::Palmate;
        Habit {
            leaf: 0.08,
            stalk: 0.045,
            relief: Rc::new(Relief::of(shape, shape.aspect(), Cut::Full)),
            three: Rc::new(Relief::of(shape, shape.aspect(), Cut::Full)),
            amount: 1.0,
            aspect: shape.aspect(),
            droop: 0.3,
            outline: shape.outline(),
            outline_three: shape.outline(),
            area: 0.6,
            stance: BUSH,
            darkest: DARKEST,
            fine: false,
            seed: 3,
        }
    }

    #[test]
    fn blades_lie_side_by_side_in_the_light() {
        let sites = shoots();
        let mosaic = Mosaic::lay(&habit(), &sites, &[], &[]);
        let (kept, all) = (mosaic.discs.len(), sites.len());
        assert!(kept > 15 && kept < all, "{kept} of {all} buds have a leaf");
        for (i, a) in mosaic.discs.iter().enumerate() {
            assert!(
                a.normal.y >= BUSH.steepest - 1e-3,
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
        let again = Mosaic::lay(&habit(), &sites, &[], &[]);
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
        let mosaic = Mosaic::lay(&habit(), &sites, &[], &[]);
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

    /// What stands keeps clear of what hangs: a panicle that can only grow straight up
    /// through the fruits of a cyme is given no place.
    #[test]
    fn a_panicle_keeps_clear_of_a_hung_head() {
        let bearer = |twig, pos, dir, hang| Bearer {
            twig,
            node: 0,
            pos,
            dir,
            length: 0.1,
            reach: 0.03,
            aside: 0.0,
            hang,
        };
        // The fruits hang 2 cm under the end of a level stalk, at 0.1, 0.98, 0.
        let hung = bearer(0, Vec3::new(0.0, 1.0, 0.0), Vec3::X, Some((0.02, 0.02)));
        let under = bearer(1, Vec3::new(0.1, 0.9, 0.0), Vec3::Y, None);
        let aside = bearer(2, Vec3::new(0.4, 0.9, 0.0), Vec3::Y, None);
        let (placed, _) = stand(&[hung, under, aside], &[]);
        assert!(placed.contains_key(&(0, 0)), "the cyme has no place");
        assert!(
            placed.contains_key(&(2, 0)),
            "the panicle in the open has none"
        );
        assert!(
            !placed.contains_key(&(1, 0)),
            "a panicle stands through the fruits of a cyme"
        );
    }
}
