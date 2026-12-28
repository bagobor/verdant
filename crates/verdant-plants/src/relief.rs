//! The blade of a single leaf in relief.
//!
//! No blade is flat. A currant's main veins run in valleys that fan out from the end of
//! the stalk, and between two of them the blade rises to a ridge that runs out to the
//! notch. The tips of the lobes bend down, the middle is a shallow dish on most leaves,
//! and no two lobes lie alike. A [`Relief`] is the pattern of one shape of leaf cut into
//! triangles along those valleys and ridges; a [`Pose`] says how high one leaf's stand.
//!
//! Both the mesh ([`crate::meshdata::MeshData::blade`]) and the search for a free place
//! (`plant::mosaic`) take the heights from here, so a leaf is tested as it is built.

use glam::{Vec2, Vec3};

use crate::rng::Rng;
use crate::texture::{BRAMBLE_LEAFLETS, LeafShape, MAPLE_HUB, PALM_LEAFLETS, SPINDLE_WIDE};

/// The most points a pattern has.
pub const MOST: usize = 32;
/// How many parts of a blade lie on their own: the middle, then right and left by turns.
const LOBES: usize = 5;

/// A point of the pattern.
#[derive(Clone, Copy, Debug)]
struct Knot {
    /// Across and along from the end of the stalk, in lengths of the card.
    at: Vec2,
    /// How far it is from the nearest main vein, on a ridge between two of them.
    ridge: f32,
    /// The lobes it belongs to.
    lobes: (usize, usize),
}

/// How one leaf is shaped, all of it in lengths of its card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// How steep the blade rises from a vein to the ridge beside it.
    pub pleat: f32,
    /// How steep it rises all round from the end of the stalk: a dish.
    pub cup: f32,
    /// How far it bends down again, with the square of the distance from there.
    pub droop: f32,
    /// How much steeper each lobe lies than the rest.
    pub lobes: [f32; LOBES],
}

impl Pose {
    pub const FLAT: Self = Self {
        pleat: 0.0,
        cup: 0.0,
        droop: 0.0,
        lobes: [0.0; LOBES],
    };

    /// The pose of a leaf that gets `light` of the open sky's light, 0 to 1. `droop` is the
    /// plant's own, radians, and `amount` scales all of it. Leaves in the sun are pleated
    /// and cupped more; those in the shade lie open.
    pub fn of(amount: f32, droop: f32, light: f32, r: &mut Rng) -> Self {
        let light = light.clamp(0.0, 1.0);
        Self {
            pleat: amount * (0.34 + 0.2 * light) * r.range(0.6, 1.4),
            cup: amount * (0.06 + 0.2 * light + 0.16 * r.signed()),
            droop: amount * droop * r.range(0.7, 1.7),
            lobes: std::array::from_fn(|_| amount * 0.1 * r.signed()),
        }
    }

    /// The pose of a feather leaf, one stalk with leaflets to both sides, that gets
    /// `light` of the open sky's light. Its stalk arches with `droop`. In the sun the
    /// leaflets stand up from it in a V, in the shade they hang from it, and each stretch
    /// of them is turned about its own length (`lobes`).
    pub fn feather(amount: f32, droop: f32, light: f32, r: &mut Rng) -> Self {
        let light = light.clamp(0.0, 1.0);
        // No leaf lies flat: between sun and shade the leaflets stand or hang a little.
        let keel = 1.3 * light - 0.9;
        let keel = keel.abs().max(0.3).copysign(keel);
        Self {
            pleat: amount * keel * r.range(0.6, 1.4),
            cup: amount * 0.12 * r.signed(),
            droop: amount * droop * r.range(0.7, 1.7),
            lobes: std::array::from_fn(|_| amount * 0.3 * r.signed()),
        }
    }

    /// A leaf that has dried up: its edges curl up and its tips in.
    pub fn dry(r: &mut Rng) -> Self {
        Self {
            pleat: r.range(0.5, 0.8),
            cup: r.range(0.5, 0.9),
            droop: r.range(0.1, 0.5),
            lobes: std::array::from_fn(|_| 0.3 * r.signed()),
        }
    }

    /// Bends the two lobes at the foot away from the stalk, which passes between them and
    /// rises by `slope` over the plane of the blade as it goes back from the joint.
    /// `foot` is how far their edges beside it run, and how steep a pleat is along them.
    pub fn clear(&mut self, slope: f32, foot: (f32, f32)) {
        // The least slope that keeps them off it: the twig is drawn straighter than it was
        // planned, so the stalk may start a little off its bud.
        let ((far, rise), least) = (foot, 0.4);
        for lobe in &mut self.lobes[3..] {
            let own = self.pleat * rise + self.cup + *lobe - self.droop * far;
            let over = own - slope;
            if over.abs() < least {
                *lobe += least.copysign(over) - over;
            }
        }
    }

    fn height(&self, knot: &Knot) -> f32 {
        let far = knot.at.length();
        let own = 0.5 * (self.lobes[knot.lobes.0] + self.lobes[knot.lobes.1]);
        self.pleat * knot.ridge + (self.cup + own) * far - self.droop * far * far
    }
}

/// How finely a blade is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Along every main vein and every ridge between two, with a bend in each lobe.
    Full,
    /// A whole card folded about its midrib, its corners where the ridges run out.
    Folded,
    /// One flat card.
    Flat,
}

/// A leaf's pattern, see the top of the file.
#[derive(Clone, Debug)]
pub struct Relief {
    knots: Vec<Knot>,
    /// The faces by the numbers of their points, and the part of the blade each lies in.
    /// Parts meet at the veins, where the blade is creased; within one it is round.
    faces: Vec<[usize; 3]>,
    parts: Vec<usize>,
    /// The length of the card from its foot to where the stalk ends.
    pub joint: f32,
    /// How far up the midrib from its foot a blade lies still while it flutters. The lobes of
    /// a maple's leaf meet where the stalk ends: each flutters its own way, and with a hub
    /// that did too they would come apart there.
    pub hub: f32,
    /// Width of the card next to its length.
    aspect: f32,
    /// The valleys and ridges: the edges that two faces share, by the numbers of their
    /// points. And the seams: where the two stretches of a feather meet, each has an edge
    /// of its own, and the two part as soon as the stretches are turned.
    pub creases: Vec<(usize, usize)>,
    /// What [`Pose::clear`] needs to know of the lobes at the foot.
    pub foot: (f32, f32),
    /// How much freer the parts of the blade move than a currant's lobes: the leaflets of a
    /// bramble's leaf have stalks of their own.
    pub loose: f32,
    /// For each face what gives the shares its corners have in a point.
    shares: Vec<[Vec3; 3]>,
    /// Whether it is a stalk with leaflets to both sides, posed by [`Pose::feather`].
    pub feather: bool,
}

/// How the leaflets of a feather leaf lie on its card.
#[derive(Clone, Copy)]
struct Feather {
    /// Where the stalk bends, between two pairs of leaflets, in lengths of the card.
    bend: f32,
    /// How far along the stalk a leaflet's tip is ahead of its foot, next to half the
    /// width of the card: the leaflets point forward, and a stretch of them ends along one.
    sweep: f32,
    /// How far up the card's edge the lowest leaflet's stretch starts, and the last one
    /// ends.
    edge: (f32, f32),
}

/// An ash's leaf bends between its third and fourth pair; its leaflets stand at 58 degrees
/// to the stalk.
const ASH_FEATHER: Feather = Feather {
    bend: 0.554,
    sweep: 0.625,
    edge: (0.33, 0.95),
};

/// A rowan's bends between its fourth and fifth pair of seven; its leaflets stand at 72
/// degrees, and the lowest start a seventh of the way up.
const ROWAN_FEATHER: Feather = Feather {
    bend: 0.484,
    sweep: 0.325,
    edge: (0.12, 0.94),
};

/// A black locust's bends between its fifth and sixth pair of nine; its leaflets stand at
/// 78 degrees, and the lowest start a tenth of the way up.
const LOCUST_FEATHER: Feather = Feather {
    bend: 0.524,
    sweep: 0.213,
    edge: (0.09, 0.95),
};

/// One half of a currant's pattern: where a point is, from the end of the stalk, and the
/// direction of the vein it is a ridge to, degrees from the midrib.
const PALMATE: [(f32, f32, f32, (usize, usize)); 6] = [
    // The notch beside the middle lobe, the bend and the tip of the side lobe.
    (0.29, 0.5, 0.0, (0, 1)),
    (0.295, 0.232, f32::NAN, (1, 1)),
    (0.519, 0.43, f32::NAN, (1, 1)),
    // The notch below it, the lobe at the foot, and its edge beside the stalk.
    (0.495, 0.11, 52.0, (1, 2)),
    (0.35, -0.25, f32::NAN, (2, 2)),
    (0.014, -0.25, 126.0, (2, 2)),
];

/// Where along a leaflet of a bramble's leaf its blade bends, and where its card ends, in
/// lengths of the blade.
const LEAFLET_BEND: f32 = 0.5;
const LEAFLET_TIP: f32 = 1.01;
/// Two points of its edge: how far along the blade, and how far from the midrib next to
/// half its width.
const LEAFLET_EDGE: [(f32, f32); 2] = [(0.33, 1.04), (0.74, 0.97)];

/// How far beyond the leaflet at its foot a horse chestnut's leaf is cut, degrees.
const FAN_BEYOND: f32 = 25.0;
/// How far past the tip of a horse chestnut's leaflet its corner of the mesh lies, as a
/// share of the leaflet's length.
const FAN_PAST: f32 = 1.1;

/// Two points of the edge of a spindle's leaf: how far up the blade, and how far from the
/// midrib next to half its width.
const CRENATE_EDGE: [(f32, f32); 2] = [(0.31, 1.08), (0.7, 1.02)];

/// The two corners of an oak's leaf on one side, across from the midrib and up the card:
/// the lobes lie within the lines from the foot through them to the tip.
const LOBED_CORNERS: [(f32, f32); 2] = [(0.328, 0.325), (0.336, 0.935)];
/// Those of an apple's leaf.
const APPLE_CORNERS: [(f32, f32); 2] = [(0.264, 0.37), (0.264, 0.8)];
/// Those of a cherry's.
const CHERRY_CORNERS: [(f32, f32); 2] = [(0.275, 0.24), (0.265, 0.73)];
/// Those of a sugar maple's: beyond the point of the large lobe, and beyond that of the small
/// one at the foot. A line from the end of the stalk to each runs along the lobe's main vein.
/// The last number is how much a pleat lifts it.
const MAPLE_CORNERS: [(f32, f32, f32); 2] = [(0.475, 0.83, 0.26), (0.49, 0.2, 0.16)];

impl Relief {
    /// The pattern of `shape` on a card `aspect` times as wide as it is long.
    pub fn of(shape: LeafShape, aspect: f32, cut: Cut) -> Self {
        let half = aspect * 0.5;
        let palmate = shape == LeafShape::Palmate;
        let digitate = shape == LeafShape::Digitate;
        let fan = shape == LeafShape::PalmateCompound;
        let hand = palmate || digitate || fan;
        // The far levels leave most of an oak's leaves out and grow the others: a flat card
        // each will do.
        let cut = match cut {
            Cut::Folded if shape.tufted() => Cut::Flat,
            cut => cut,
        };
        let feather = match shape {
            LeafShape::PinnatePointed => Some(&ASH_FEATHER),
            LeafShape::PinnateNarrow => Some(&ROWAN_FEATHER),
            LeafShape::PinnateRound => Some(&LOCUST_FEATHER),
            _ => None,
        };
        let joint = if hand { shape.joint() } else { 0.0 };
        let top = 1.0 - joint;
        // Every point off the midrib has its like on the other side.
        let mut knots = vec![Knot {
            at: Vec2::ZERO,
            ridge: 0.0,
            lobes: (0, 0),
        }];
        let mut faces: Vec<[usize; 3]> = Vec::new();
        let mut parts: Vec<usize> = Vec::new();
        let middle = |knots: &mut Vec<Knot>, y: f32| {
            knots.push(Knot {
                at: Vec2::new(0.0, y),
                ridge: 0.0,
                lobes: (0, 0),
            });
        };
        let pair = |knots: &mut Vec<Knot>, x: f32, y: f32, ridge: f32, (a, b): (usize, usize)| {
            let left = |lobe: usize| if lobe == 0 { 0 } else { lobe * 2 };
            let right = |lobe: usize| if lobe == 0 { 0 } else { lobe * 2 - 1 };
            for (side, lobes) in [(1.0, (right(a), right(b))), (-1.0, (left(a), left(b)))] {
                knots.push(Knot {
                    at: Vec2::new(side * x, y),
                    ridge,
                    lobes,
                });
            }
        };
        // Faces of the right side by the numbers of `knots`, where a
        // point off the midrib is followed by its like on the left.
        let mut both = |right: &[([usize; 3], usize)], midrib: usize| {
            for &([a, b, c], part) in right {
                let like = |k: usize| if k < midrib { k } else { k + 1 };
                faces.push([a, b, c]);
                faces.push([like(a), like(c), like(b)]);
                parts.extend([2 * part, 2 * part + 1]);
            }
        };
        match cut {
            Cut::Full if palmate => {
                middle(&mut knots, 0.37);
                middle(&mut knots, 0.748);
                for (x, y, vein, lobes) in PALMATE {
                    let ridge = if vein.is_nan() {
                        0.0
                    } else {
                        let (sin, cos) = vein.to_radians().sin_cos();
                        (x * cos - y * sin).abs()
                    };
                    pair(&mut knots, x, y, ridge, lobes);
                }
                // 0 the joint, 1 and 2 the middle lobe, 3 notch, 5 bend, 7 tip, 9 notch,
                // 11 the lobe at the foot, 13 its edge.
                both(
                    &[
                        ([0, 3, 1], 0),
                        ([1, 3, 2], 0),
                        ([0, 5, 3], 0),
                        ([5, 7, 3], 0),
                        ([0, 9, 5], 1),
                        ([5, 9, 7], 1),
                        ([0, 11, 9], 1),
                        ([0, 13, 11], 2),
                    ],
                    3,
                );
            }
            Cut::Full if digitate => {
                let [(_, stalk, long, wide), others @ ..] = BRAMBLE_LEAFLETS;
                for share in [0.0, LEAFLET_BEND, LEAFLET_TIP] {
                    middle(&mut knots, stalk + share * long);
                }
                for (share, out) in LEAFLET_EDGE {
                    let x = out * wide;
                    pair(&mut knots, x, stalk + share * long, x, (0, 0));
                }
                for (k, (angle, stalk, long, wide)) in others.into_iter().enumerate() {
                    let dir = Vec2::from_angle((90.0 - angle).to_radians());
                    let mut put = |share: f32, x: f32| {
                        let at = dir * (stalk + share * long) - dir.perp() * x;
                        pair(&mut knots, at.x, at.y, x.abs(), (k + 1, k + 1));
                    };
                    put(LEAFLET_BEND, 0.0);
                    for (share, out) in LEAFLET_EDGE {
                        put(share, -out * wide);
                        put(share, out * wide);
                    }
                    put(LEAFLET_TIP, 0.0);
                }
                // 0 the end of the stalk; 1 to 3 the foot, the bend and the tip of the end
                // leaflet, 4 and 6 its edge. Then for each of the others its bend, its
                // edge before and behind the midrib, twice, and its tip.
                let mut right = vec![
                    ([0, 4, 1], 0),
                    ([1, 4, 2], 0),
                    ([2, 4, 6], 0),
                    ([2, 6, 3], 0),
                ];
                for k in 0..2 {
                    let [bend, before, behind, up, down, tip] =
                        std::array::from_fn(|i| 8 + 12 * k + 2 * i);
                    let part = 1 + 2 * k;
                    right.extend([
                        ([0, bend, before], part),
                        ([bend, up, before], part),
                        ([bend, tip, up], part),
                        ([0, behind, bend], part + 1),
                        ([bend, behind, down], part + 1),
                        ([bend, down, tip], part + 1),
                    ]);
                }
                both(&right, 4);
            }
            Cut::Full if fan => {
                // A half-open umbrella: a face between each two midribs, creased along
                // the midrib of every leaflet. A leaflet droops by itself, so its two
                // halves slope away from its midrib, and between two leaflets there is
                // no blade for the fold to show on. A tree carries thousands of these:
                // two faces to a leaflet took near twice the triangles.
                let [(_, long), sides @ ..] = PALM_LEAFLETS;
                middle(&mut knots, long);
                let on_card = |at: Vec2| {
                    let most = (0.995 * half / at.x.abs().max(1e-6))
                        .min(0.99 * joint / (-at.y).max(1e-6))
                        .min(1.0);
                    at * most
                };
                let mut last = (0.0f32, long);
                for (k, (angle, length)) in sides.into_iter().enumerate() {
                    // Past the tip, or the line to the next tip cuts the blade's corner.
                    let dir = Vec2::from_angle((90.0 - angle).to_radians());
                    let tip = on_card(dir * length * FAN_PAST);
                    pair(
                        &mut knots,
                        tip.x,
                        tip.y,
                        0.0,
                        (k.clamp(1, 2), (k + 1).min(2)),
                    );
                    last = (angle, length);
                }
                // The outer half of the last leaflet.
                let beyond = Vec2::from_angle((90.0 - last.0 - FAN_BEYOND).to_radians());
                let beyond = on_card(beyond * last.1 / FAN_BEYOND.to_radians().cos());
                pair(&mut knots, beyond.x, beyond.y, 0.0, (2, 2));
                // 0 the end of the stalk, 1 the tip of the middle leaflet, then on the
                // right the tips of the others, 2, 4 and 6, and the corner beyond the
                // last, 8. A face is a part: light breaks at each midrib.
                faces.extend([[0, 2, 1], [0, 1, 3]]);
                parts.extend([0, 1]);
                for k in 0..3 {
                    let [near, far] = [2 + 2 * k, 4 + 2 * k];
                    faces.extend([[0, far, near], [0, near + 1, far + 1]]);
                    parts.extend([2 + 2 * k, 3 + 2 * k]);
                }
            }
            Cut::Full if shape == LeafShape::Crenate => {
                middle(&mut knots, 0.5);
                middle(&mut knots, 1.0);
                for (y, out) in CRENATE_EDGE {
                    let x = out * SPINDLE_WIDE;
                    pair(&mut knots, x, y, x, (0, 0));
                }
                both(&[([0, 3, 1], 0), ([1, 3, 5], 0), ([1, 5, 2], 0)], 3);
            }
            Cut::Full if shape == LeafShape::FiveLobed => {
                // Three faces a side, creased along the five main veins, which meet at the
                // end of the stalk: the blade hangs from there, and each lobe at a slope
                // of its own.
                middle(&mut knots, MAPLE_HUB);
                middle(&mut knots, 1.0);
                for (lobe, (x, y, ridge)) in MAPLE_CORNERS.into_iter().enumerate() {
                    pair(&mut knots, x, y, ridge, (lobe + 1, lobe + 1));
                }
                both(&[([1, 3, 2], 0), ([1, 5, 3], 1), ([0, 5, 1], 2)], 3);
            }
            Cut::Full if shape.tufted() => {
                // Two faces a side from the foot, creased along the midrib. The corners
                // stand outside the lobes or the teeth, and each droops by its own distance, so the
                // blade is bent along its length as well without a point on the midrib. A
                // tree carries tens of thousands of these.
                middle(&mut knots, 1.0);
                let corners = match shape {
                    LeafShape::Lobed => LOBED_CORNERS,
                    LeafShape::DoubleSerrate => CHERRY_CORNERS,
                    _ => APPLE_CORNERS,
                };
                for (x, y) in corners {
                    pair(&mut knots, x, y, x, (1, 1));
                }
                both(&[([0, 2, 4], 0), ([0, 4, 1], 0)], 2);
            }
            Cut::Full if feather.is_some() => {
                // Two stretches of leaflets to each side, the lower pairs and the upper
                // ones with half of the end leaflet. They meet along a line between two
                // leaflets, and each has its own corners at the card's edge, so each
                // is turned about its own length: no leaflet is torn. The stalk bends
                // where they meet, and the foot of the card is a point: below the first
                // leaflets there is the stalk alone. A tree carries tens of thousands
                // of these.
                let Feather { bend, sweep, edge } = *feather.unwrap_or(&ASH_FEATHER);
                let meet = bend + sweep * half;
                middle(&mut knots, bend);
                middle(&mut knots, top);
                pair(&mut knots, half, edge.0, half, (1, 1));
                pair(&mut knots, half, meet, half, (2, 2));
                pair(&mut knots, half, meet, half, (0, 1));
                pair(&mut knots, half, edge.1, half, (0, 2));
                // 0 the foot, 1 the bend, 2 the tip; 3 and 5 the corners of the lower
                // stretch, 7 and 9 those of the upper. The two stretches of a side are
                // one part: they share the point at the bend, and in wind a point of
                // two parts flutters two ways, which tore the upper stretch off.
                both(
                    &[
                        ([0, 3, 5], 0),
                        ([0, 5, 1], 0),
                        ([1, 7, 9], 0),
                        ([1, 9, 2], 0),
                    ],
                    3,
                );
            }
            Cut::Full => {
                middle(&mut knots, 0.5 * top);
                middle(&mut knots, top);
                for y in [0.0, 0.5 * top, top] {
                    pair(&mut knots, half, y, half, (1, 1));
                }
                both(
                    &[
                        ([0, 3, 5], 0),
                        ([0, 5, 1], 0),
                        ([1, 5, 7], 0),
                        ([1, 7, 2], 0),
                    ],
                    3,
                );
            }
            Cut::Folded => {
                middle(&mut knots, top);
                pair(&mut knots, half, top, 0.5 * half, (0, 1));
                pair(&mut knots, half, -joint, 0.3 * half, (1, 2));
                both(&[([0, 2, 1], 0), ([0, 4, 2], 0)], 2);
                if hand {
                    faces.push([0, 5, 4]);
                    parts.push(2);
                }
            }
            Cut::Flat => {
                knots.clear();
                pair(&mut knots, half, top, 0.0, (0, 0));
                pair(&mut knots, half, -joint, 0.0, (0, 0));
                faces = vec![[2, 0, 1], [2, 1, 3]];
                parts = vec![0, 0];
            }
        }
        let mut relief = Self::with(
            (knots, faces, parts),
            (joint, aspect),
            if digitate {
                (0.2, 0.55)
            } else if fan {
                (0.3, FAN_BEYOND.to_radians().sin())
            } else {
                (0.25, 0.78)
            },
            if digitate {
                2.2
            } else if fan {
                1.6
            } else {
                1.0
            },
        );
        relief.feather = feather.is_some();
        if shape == LeafShape::FiveLobed {
            relief.hub = MAPLE_HUB;
        }
        relief
    }

    /// The same leaf without the pair of leaflets at its foot, where it has one: the leaves
    /// of a bramble's side shoots have three. A leaf that isn't cut into leaflets stays whole.
    pub fn of_three(&self) -> Self {
        let mut three = self.clone();
        if self.loose > 1.0 && self.knots.len() == MOST {
            let kept = |face: &[usize; 3]| face.iter().all(|&k| k < 20);
            let parts = self.faces().filter(|(face, _)| kept(face));
            let (faces, parts) = parts.unzip();
            let knots = self.knots[..20].to_vec();
            three = Self::with(
                (knots, faces, parts),
                (self.joint, self.aspect),
                self.foot,
                self.loose,
            );
        }
        three
    }

    fn with(
        (knots, faces, parts): (Vec<Knot>, Vec<[usize; 3]>, Vec<usize>),
        (joint, aspect): (f32, f32),
        foot: (f32, f32),
        loose: f32,
    ) -> Self {
        let creases = creases(&knots, &faces);
        let shares = faces
            .iter()
            .map(|&[a, b, c]| {
                let [a, b, c] = [a, b, c].map(|k| knots[k].at);
                let whole = (b - a).perp_dot(c - a);
                // The share of a corner is the area of the triangle over against it.
                [(b, c), (c, a), (a, b)].map(|(p, q)| {
                    let d = q - p;
                    Vec3::new(-d.y, d.x, d.y * p.x - d.x * p.y) / whole
                })
            })
            .collect();
        Self {
            knots,
            faces,
            parts,
            joint,
            hub: 0.0,
            aspect,
            creases,
            foot,
            loose,
            shares,
            feather: false,
        }
    }

    /// The height of every point over the plane of the blade, for a leaf in `pose`.
    pub fn heights(&self, pose: &Pose) -> [f32; MOST] {
        let mut heights = [0.0; MOST];
        if self.is_flat() {
            // A flat card lies at the mean height of the blade.
            let far = 0.45;
            let mean = pose.pleat * 0.07 + pose.cup * far - pose.droop * far * far;
            heights[..4].fill(mean);
            return heights;
        }
        for (height, knot) in heights.iter_mut().zip(&self.knots) {
            *height = pose.height(knot);
        }
        heights
    }

    /// Where every point of the pattern is, from the end of the stalk.
    pub fn points(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.knots.iter().map(|knot| knot.at)
    }

    /// The faces by the numbers of their points, and the part of the blade each lies in:
    /// the blade is creased where two parts meet and round within one.
    pub fn faces(&self) -> impl Iterator<Item = ([usize; 3], usize)> + '_ {
        self.faces.iter().copied().zip(self.parts.iter().copied())
    }

    /// Where the point `at` is on the picture of the leaf.
    pub fn uv(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x / self.aspect + 0.5, 1.0 - self.joint - at.y)
    }

    /// Whether it is one flat card ([`Cut::Flat`]), which has no point at the joint.
    pub fn is_flat(&self) -> bool {
        self.knots.len() == 4
    }

    /// How far the middle of the blade is from the end of the stalk, in lengths of the card.
    pub fn middle(&self) -> f32 {
        // The lobes of a hand reach back beside the stalk.
        if self.joint > 0.0 { 0.27 } else { 0.5 }
    }

    /// The share of the card that the pattern covers.
    pub fn cover(&self) -> f32 {
        let at = |k: usize| self.knots[k].at;
        let twice: f32 = self
            .faces
            .iter()
            .map(|&[a, b, c]| (at(b) - at(a)).perp_dot(at(c) - at(a)))
            .sum();
        0.5 * twice / self.aspect
    }

    /// The height of the blade at `at`, with `heights` at its points. Beside the pattern
    /// its nearest face goes on.
    pub fn height(&self, heights: &[f32; MOST], at: Vec2) -> f32 {
        let at = at.extend(1.0);
        let mut best = (f32::MIN, 0.0);
        for (face, shares) in self.faces.iter().zip(&self.shares) {
            let own = shares.map(|s| s.dot(at));
            let least = own[0].min(own[1]).min(own[2]);
            if least > best.0 {
                let height = (0..3).map(|k| own[k] * heights[face[k]]).sum();
                best = (least, height);
                if least >= 0.0 {
                    break;
                }
            }
        }
        best.1
    }

    /// Whether the mesh reaches the point `at`, or comes that close to it, in shares of a
    /// face.
    pub fn within(&self, at: Vec2, close: f32) -> bool {
        let at = at.extend(1.0);
        let mut shares = self.shares.iter();
        shares.any(|own| own.iter().all(|s| s.dot(at) >= -close))
    }
}

/// The edges that two of `faces` share, and the edges of one face that lie where an edge
/// of another does without being the same.
fn creases(knots: &[Knot], faces: &[[usize; 3]]) -> Vec<(usize, usize)> {
    let edges = |face: &[usize; 3]| [0, 1, 2].map(|k| (face[k], face[(k + 1) % 3]));
    let same = |a: usize, b: usize| knots[a].at.distance_squared(knots[b].at) < 1e-10;
    let mut lines: Vec<(usize, usize)> = Vec::new();
    for face in faces {
        for (a, b) in edges(face) {
            let line = (a.min(b), a.max(b));
            let sharing = faces.iter().filter(|f| f.contains(&a) && f.contains(&b));
            let seam = || {
                let others = faces.iter().filter(|f| *f != face).flat_map(edges);
                others.into_iter().any(|(c, d)| {
                    (c.min(d), c.max(d)) != line
                        && ((same(a, c) && same(b, d)) || (same(a, d) && same(b, c)))
                })
            };
            if !lines.contains(&line) && (sharing.count() == 2 || seam()) {
                lines.push(line);
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Relief {
        Relief::of(LeafShape::Palmate, LeafShape::Palmate.aspect(), Cut::Full)
    }

    #[test]
    fn faces_look_up_and_do_not_overlap() {
        for cut in [Cut::Full, Cut::Folded, Cut::Flat] {
            let shapes = [
                LeafShape::Palmate,
                LeafShape::Ovate,
                LeafShape::Digitate,
                LeafShape::PinnatePointed,
                LeafShape::PinnateNarrow,
                LeafShape::PinnateRound,
                LeafShape::Lobed,
                LeafShape::Serrate,
                LeafShape::FiveLobed,
                LeafShape::DoubleSerrate,
            ];
            let whole = shapes.map(|s| (s, Relief::of(s, s.aspect(), cut)));
            let three = Relief::of(LeafShape::Digitate, LeafShape::Digitate.aspect(), cut);
            let three = (LeafShape::Digitate, three.of_three());
            for (shape, relief) in whole.into_iter().chain([three]) {
                let at: Vec<Vec2> = relief.points().collect();
                let areas: Vec<f32> = relief
                    .faces
                    .iter()
                    .map(|&[a, b, c]| (at[b] - at[a]).perp_dot(at[c] - at[a]))
                    .collect();
                assert!(
                    areas.iter().all(|a| *a > 1e-4),
                    "{shape:?} {cut:?}: {areas:?}"
                );
            }
        }
    }

    #[test]
    fn veins_run_in_valleys() {
        let relief = full();
        let pose = Pose {
            pleat: 0.35,
            ..Pose::FLAT
        };
        let heights = relief.heights(&pose);
        let at = |degrees: f32, far: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            relief.height(&heights, Vec2::new(sin, cos) * far)
        };
        for vein in [0.0, 52.0, -52.0] {
            for beside in [-18.0, 18.0] {
                assert!(
                    at(vein + beside, 0.35) > at(vein, 0.35) + 0.02,
                    "no valley at {vein} degrees"
                );
            }
        }
    }
}
