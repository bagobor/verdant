//! Leaves crowded in tufts around the ends of short shoots, as an oak's: where the blades
//! are, so that none is laid through another.
//!
//! Two leaves of one tuft, or of two neighbours, may lie one above the other, and on a real
//! tree they do. They do not cut through each other. Each blade is taken as two triangles
//! that meet at its midrib, posed as the leaf is, and a new one is laid where no edge of
//! either passes through a face of the other.

use std::collections::HashMap;

use glam::{IVec3, Vec3};

use crate::relief::Pose;

/// Where a tuft sits on its twig.
pub(super) struct Stem {
    /// The bud it grows from and the way the twig runs there.
    pub seat: Vec3,
    pub twig: Vec3,
    /// The way its shoot sets off.
    pub dir: Vec3,
    /// Whether it ends the twig.
    pub terminal: bool,
    /// How far its bud swings, metres.
    pub swing: f32,
    /// How high in the crown it is, 0 to 1.
    pub top: f32,
}

/// The length of a tuft's own shoot, in lengths of a leaf.
pub(super) const SHOOT: (f32, f32) = (0.3, 0.7);
/// Its radius, in lengths of a leaf.
pub(super) const STOUT: f32 = 0.013;
/// How far down the shoot the lowest leaf stands, in lengths of a leaf.
pub(super) const STEP: f32 = 0.16;
/// The angle between the shoot and its lowest and highest leaf, radians.
pub(super) const OPEN: (f32, f32) = (1.5, 0.6);
/// The share of full light above which a tuft grows as one in the open does.
pub(super) const SUNLIT: f32 = 0.55;
/// The share of its leaves a tuft in the deepest shade lacks, and how much larger the rest
/// are. A shade leaf of an oak is two and a half times as large as a sun leaf; that much
/// more would leave them no room here.
pub(super) const SPARSE: f32 = 0.6;
pub(super) const LARGER: f32 = 0.25;
/// The share of its leaves that a twig without length would lack.
pub(super) const SHORT: f32 = 0.6;
/// The shade past which a leaf lies flat, on two triangles.
pub(super) const FLAT: f32 = 0.2;
/// What a leaf tries in turn where its place is taken: a turn about the shoot and a lift
/// towards it, radians, and its size.
pub(super) const TRIES: [(f32, f32, f32); 8] = [
    (0.0, 0.0, 1.0),
    (0.32, 0.0, 1.0),
    (-0.32, 0.0, 1.0),
    (0.0, 0.35, 0.95),
    (0.0, -0.32, 0.95),
    (0.25, 0.3, 0.8),
    (-0.25, -0.3, 0.8),
    (0.0, 0.12, 0.62),
];

/// A blade for telling whether two cut through each other: its foot, its tip and the ends
/// of its longest lobes.
#[derive(Clone, Copy)]
pub(super) struct Kite {
    foot: Vec3,
    tip: Vec3,
    sides: [Vec3; 2],
    /// A ball around it.
    middle: Vec3,
    reach: f32,
}

impl Kite {
    /// The blade of a leaf `length` long whose stalk leaves the wood at `foot`, posed by
    /// `pose` about the plane that `dir` and `normal` give.
    pub fn new(foot: Vec3, dir: Vec3, normal: Vec3, length: f32, pose: &Pose) -> Self {
        let across = dir.cross(normal);
        let at = |x: f32, y: f32| {
            let far = x.hypot(y);
            let height = pose.pleat * x.abs() + pose.cup * far - pose.droop * far * far;
            foot + (across * x + dir * y + normal * height) * length
        };
        // The stalks of a tuft share their wood.
        let (foot, tip) = (at(0.0, 0.12), at(0.0, 0.98));
        let sides = [at(0.27, 0.62), at(-0.27, 0.62)];
        let middle = (foot + tip) * 0.5;
        let reach = [foot, sides[0], sides[1]]
            .map(|at| at.distance_squared(middle))
            .into_iter()
            .fold(0.0, f32::max)
            .sqrt();
        Self {
            foot,
            tip,
            sides,
            middle,
            reach,
        }
    }

    fn faces(&self) -> [[Vec3; 3]; 2] {
        self.sides.map(|side| [self.foot, side, self.tip])
    }

    fn cuts(&self, other: &Self) -> bool {
        let [right, left] = self.sides;
        let edges = [
            (self.foot, self.tip),
            (self.foot, right),
            (right, self.tip),
            (self.foot, left),
            (left, self.tip),
        ];
        let faces = other.faces();
        edges
            .iter()
            .any(|&(a, b)| faces.iter().any(|face| pierces(a, b, face)))
    }

    /// Whether it keeps clear of the wood that runs through `seat` along `twig`.
    pub fn clear_of(&self, seat: Vec3, twig: Vec3) -> bool {
        let long = twig * (self.tip - self.foot).length() * 2.0;
        !self
            .faces()
            .iter()
            .any(|face| pierces(seat - long, seat + long, face))
    }
}

/// Whether the line from `a` to `b` passes through a triangle.
fn pierces(a: Vec3, b: Vec3, face: &[Vec3; 3]) -> bool {
    let [p, q, r] = *face;
    let (e, f, d) = (q - p, r - p, b - a);
    let h = d.cross(f);
    let det = e.dot(h);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = a - p;
    let u = s.dot(h) / det;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(e);
    let v = d.dot(q) / det;
    v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&(f.dot(q) / det))
}

/// The blades laid so far, by the place of their middle.
pub(super) struct Tufts {
    cell: f32,
    laid: HashMap<IVec3, Vec<Kite>>,
}

impl Tufts {
    /// For leaves that are `size` long.
    pub fn new(size: f32) -> Self {
        Self {
            cell: (size * 1.7).max(1e-3),
            laid: HashMap::new(),
        }
    }

    fn cell(&self, at: Vec3) -> IVec3 {
        (at / self.cell).floor().as_ivec3()
    }

    /// Fills `near` with the blades a leaf that grows at `foot` could touch.
    pub fn around(&self, foot: Vec3, near: &mut Vec<Kite>) {
        near.clear();
        let home = self.cell(foot);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if let Some(blades) = self.laid.get(&(home + IVec3::new(x, y, z))) {
                        near.extend(blades);
                    }
                }
            }
        }
    }

    pub fn add(&mut self, blade: Kite) {
        let cell = self.cell(blade.middle);
        self.laid.entry(cell).or_default().push(blade);
    }
}

/// Whether `blade` would cut through one of `near`.
pub(super) fn taken(blade: &Kite, near: &[Kite]) -> bool {
    near.iter().any(|other| {
        let reach = blade.reach + other.reach;
        blade.middle.distance_squared(other.middle) < reach * reach
            && (blade.cuts(other) || other.cuts(blade))
    })
}
