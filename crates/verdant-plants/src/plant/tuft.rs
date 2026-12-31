//! Leaves crowded in tufts around the ends of short shoots, as an oak's: where the blades
//! are, so that none is laid through another.
//!
//! Two leaves of one tuft, or of two neighbours, may lie one above the other, and on a real
//! tree they do. They do not cut through each other. Each blade is taken as a few triangles
//! that meet at its midrib, posed as the leaf is, and a new one is laid where no edge of
//! either passes through a face of the other.

use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use glam::{IVec3, Vec2, Vec3};

use super::mosaic::{Cells, Stretch, apart, nearest};
use crate::meshdata::WordHasher;
use crate::relief::Pose;
use crate::texture::LeafShape;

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

/// How a species builds its tufts, and how far its roots feed what bears them.
pub(super) struct Habit {
    /// How long the way from the ground to the end of a branch can get, in heights of the
    /// stem.
    pub sap: f32,
    /// How far the leader ends above the highest limb, in heights of that limb.
    pub over: f32,
    /// How much shorter the lowest limb stays, for the shade of the ones above it.
    pub shaded: f32,
    /// The length of a tuft's own shoot, in lengths of a leaf.
    pub shoot: (f32, f32),
    /// Its radius, in lengths of a leaf.
    pub stout: f32,
    /// How far down the shoot the lowest leaf stands, in lengths of a leaf.
    pub step: f32,
    /// The angle between the shoot and its lowest and highest leaf, radians.
    pub open: (f32, f32),
    /// How much shorter the highest leaf is than the lowest, as a share of it.
    pub dwindle: f32,
    /// Where the blade starts, and two places up its edge that stand for its outline, each
    /// by how far out and how far up it is, in lengths of the card.
    pub blade: (f32, [(f32, f32); 2]),
    /// How far up the card the blade folds, for a species that is wary.
    pub rib: f32,
    /// How far its leaves turn their faces from the shoot to the sky.
    pub level: f32,
    /// Whether its leaves stand in pairs, each a quarter turn from the last.
    pub paired: bool,
    /// Whether its leaves and fruits keep clear of all the wood around them, and not only of
    /// their own twig. The plant is then grown once more, to see where that wood is.
    pub wary: bool,
    /// Whether its young shoots bend so far under their leaves that its leader is measured
    /// with the leaves on.
    pub limber: bool,
    /// Whether leaves keep clear of the short shoots as they do of the branches.
    pub shoots_block: bool,
}

const OAK: Habit = Habit {
    sap: 1.75,
    over: 0.05,
    shaded: 0.6,
    shoot: (0.3, 0.7),
    stout: 0.013,
    step: 0.16,
    open: (1.5, 0.6),
    dwindle: 0.42,
    // The ends of its longest lobes.
    blade: (0.12, [(0.27, 0.62); 2]),
    rib: 0.58,
    level: 0.6,
    paired: false,
    wary: false,
    limber: false,
    shoots_block: false,
};
/// A spur: a stub no longer than 3 cm that adds a few millimetres a year, with a rosette on
/// its end.
const APPLE: Habit = Habit {
    // Its stem ends where the crown begins, and its limbs go on from there.
    sap: 2.7,
    over: 0.035,
    shaded: 0.6,
    shoot: (0.12, 0.4),
    stout: 0.03,
    step: 0.13,
    open: (1.45, 0.5),
    dwindle: 0.35,
    blade: (0.24, [(0.22, 0.36), (0.25, 0.72)]),
    rib: 0.58,
    level: 0.6,
    paired: false,
    wary: true,
    limber: false,
    shoots_block: false,
};
/// The same spur, with fewer leaves on it. They spread on long limp stalks and hang. The
/// lowest limbs reach as far as any and carry the crown out wider than it is high.
const CHERRY: Habit = Habit {
    // It parts into its limbs before it is a man's height, and they make the tree.
    sap: 5.0,
    shaded: 0.1,
    over: 0.025,
    open: (1.5, 0.7),
    blade: (0.14, [(0.21, 0.32), (0.21, 0.7)]),
    level: 0.45,
    // A crown like an umbrella: no spire above limbs that sink under their blossom.
    limber: true,
    ..APPLE
};
/// A slender shoot of the year with two to four pairs of leaves. The stalks of the lower ones
/// are long and hold the blades out level, past those above.
const MAPLE: Habit = Habit {
    sap: 2.0,
    over: 0.05,
    shaded: 0.6,
    shoot: (0.5, 1.1),
    stout: 0.012,
    step: 0.7,
    open: (1.25, 0.75),
    dwindle: 0.4,
    blade: (0.2, [(0.36, 0.24), (0.42, 0.74)]),
    rib: 0.3,
    level: 1.3,
    paired: true,
    wary: true,
    limber: true,
    shoots_block: true,
};

impl Habit {
    pub fn of(shape: LeafShape) -> &'static Self {
        match shape {
            LeafShape::Serrate => &APPLE,
            LeafShape::FiveLobed => &MAPLE,
            LeafShape::DoubleSerrate => &CHERRY,
            _ => &OAK,
        }
    }
}

/// The share of full light above which a tuft grows as one in the open does.
pub(super) const SUNLIT: f32 = 0.55;
/// The share of its leaves a tuft in the deepest shade lacks, and how much larger the rest
/// are. A shade leaf of an oak is two and a half times as large as a sun leaf; that much
/// more would leave them no room here.
pub(super) const SPARSE: f32 = 0.6;
pub(super) const LARGER: f32 = 0.25;
/// The share of its leaves that a twig without length would lack.
pub(super) const SHORT: f32 = 0.6;
/// How far a head of flowers stands above the end of the shoot that bears it, in leaves.
pub(super) const HEAD: f32 = 0.42;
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

/// A blade for telling whether two cut through each other: its foot, its tip and two places
/// on each edge, from the foot up.
#[derive(Clone, Copy)]
pub(super) struct Kite {
    foot: Vec3,
    tip: Vec3,
    /// A place on its midrib, which arches. Its tip if it is taken as straight.
    rib: Vec3,
    sides: [[Vec3; 2]; 2],
    /// A ball around it.
    middle: Vec3,
    reach: f32,
}

impl Kite {
    /// The blade of a leaf `length` long whose stalk leaves the wood at `foot`, posed about
    /// the plane that `dir` and `normal` give: by `pose`, or as `drawn`, which is how high
    /// it lies over that plane, for a species that is wary. See [`Habit::blade`].
    pub fn new(
        foot: Vec3,
        (dir, normal): (Vec3, Vec3),
        length: f32,
        pose: &Pose,
        habit: &Habit,
        drawn: Option<&dyn Fn(Vec2) -> f32>,
    ) -> Self {
        let (start, edge) = habit.blade;
        let across = dir.cross(normal);
        let at = |x: f32, y: f32| {
            let far = x.hypot(y);
            let height = match drawn {
                Some(drawn) => drawn(Vec2::new(x, y)),
                None => pose.pleat * x.abs() + pose.cup * far - pose.droop * far * far,
            };
            foot + (across * x + dir * y + normal * height) * length
        };
        // The stalks of a tuft share their wood.
        let (foot, tip) = (at(0.0, start), at(0.0, 0.98));
        let sides = [1.0, -1.0].map(|side| edge.map(|(wide, up)| at(side * wide, up)));
        let rib = drawn.map_or(tip, |_| at(0.0, habit.rib));
        let middle = (foot + tip) * 0.5;
        let reach = [[foot; 2], sides[0], sides[1]]
            .as_flattened()
            .iter()
            .map(|at| at.distance_squared(middle))
            .fold(0.0, f32::max)
            .sqrt();
        Self {
            foot,
            tip,
            rib,
            sides,
            middle,
            reach,
        }
    }

    /// A flat card's picture: its foot, its tip and two places on each edge.
    pub fn flat(foot: Vec3, tip: Vec3, sides: [[Vec3; 2]; 2]) -> Self {
        let middle = (foot + tip) * 0.5;
        let reach = [[foot; 2], sides[0], sides[1]]
            .as_flattened()
            .iter()
            .map(|at| at.distance_squared(middle))
            .fold(0.0, f32::max)
            .sqrt();
        Self {
            foot,
            tip,
            rib: tip,
            sides,
            middle,
            reach,
        }
    }

    /// Its outline, round from the foot.
    pub fn outline(&self) -> [Vec3; 6] {
        let ([a, b], [c, d]) = (self.sides[0], self.sides[1]);
        [self.foot, a, b, self.tip, d, c]
    }

    /// The middle of a ball around it, and the ball's radius.
    pub fn middle(&self) -> Vec3 {
        self.middle
    }

    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// A ball of `radius` about `centre`, as three squares through its middle.
    pub fn ball(centre: Vec3, radius: f32) -> [Self; 3] {
        let square = |along: Vec3, across: Vec3| Self {
            foot: centre - along * radius,
            tip: centre + along * radius,
            rib: centre + along * radius,
            sides: [centre + across * radius, centre - across * radius].map(|at| [at; 2]),
            middle: centre,
            reach: radius,
        };
        [
            square(Vec3::X, Vec3::Y),
            square(Vec3::Y, Vec3::Z),
            square(Vec3::Z, Vec3::X),
        ]
    }

    fn faces(&self) -> [[Vec3; 3]; 6] {
        let ([a, b], [c, d]) = (self.sides[0], self.sides[1]);
        let (foot, tip) = (self.foot, self.tip);
        let rib = self.rib;
        [
            [foot, a, rib],
            [foot, c, rib],
            [a, b, rib],
            [c, d, rib],
            [b, tip, rib],
            [d, tip, rib],
        ]
    }

    /// The lines it is drawn with: its midrib and its outline.
    fn edges(&self) -> [(Vec3, Vec3); 8] {
        let ([a, b], [c, d]) = (self.sides[0], self.sides[1]);
        let (foot, tip) = (self.foot, self.tip);
        [
            (foot, self.rib),
            (self.rib, tip),
            (foot, a),
            (b, tip),
            (foot, c),
            (d, tip),
            (a, b),
            (c, d),
        ]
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

/// The six faces of a [`Kite`] side by side, a corner and the two sides that leave it, for
/// telling what passes through any of them in one go. The last two lanes repeat the first
/// face, so that the compiler has whole vectors to work with.
struct Faces {
    corner: [[f32; 8]; 3],
    along: [[f32; 8]; 3],
    across: [[f32; 8]; 3],
}

impl Faces {
    fn of(blade: &Kite) -> Self {
        let faces = blade.faces();
        let lanes = |at: &dyn Fn(&[Vec3; 3]) -> Vec3| {
            let all: [Vec3; 8] = std::array::from_fn(|i| at(&faces[if i < 6 { i } else { 0 }]));
            [all.map(|v| v.x), all.map(|v| v.y), all.map(|v| v.z)]
        };
        Self {
            corner: lanes(&|f| f[0]),
            along: lanes(&|f| f[1] - f[0]),
            across: lanes(&|f| f[2] - f[0]),
        }
    }

    /// [`pierces`], for all of them: the same sums in the same order, so that it finds the
    /// same to the last bit.
    fn pierced(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let ([px, py, pz], [ex, ey, ez], [fx, fy, fz]) = (&self.corner, &self.along, &self.across);
        let mut hit = [false; 8];
        for i in 0..8 {
            let hx = d.y * fz[i] - fy[i] * d.z;
            let hy = d.z * fx[i] - fz[i] * d.x;
            let hz = d.x * fy[i] - fx[i] * d.y;
            let det = ex[i] * hx + ey[i] * hy + ez[i] * hz;
            let (sx, sy, sz) = (a.x - px[i], a.y - py[i], a.z - pz[i]);
            let u = (sx * hx + sy * hy + sz * hz) / det;
            let qx = sy * ez[i] - ey[i] * sz;
            let qy = sz * ex[i] - ez[i] * sx;
            let qz = sx * ey[i] - ex[i] * sy;
            let v = (d.x * qx + d.y * qy + d.z * qz) / det;
            let t = (fx[i] * qx + fy[i] * qy + fz[i] * qz) / det;
            hit[i] = (det.abs() >= 1e-12)
                & (0.0..=1.0).contains(&u)
                & (v >= 0.0)
                & (u + v <= 1.0)
                & (0.0..=1.0).contains(&t);
        }
        hit.iter().fold(false, |any, &hit| any | hit)
    }
}

/// Whether a stretch of wood, as thick as it is, keeps off the triangle `face`.
fn off_wood(face: &[Vec3; 3], &(a, b, radius): &Stretch) -> bool {
    let [p, q, r] = *face;
    let normal = (q - p).cross(r - p).normalize_or_zero();
    let over = |end: Vec3| pierces(end - normal * radius, end + normal * radius, face);
    !pierces(a, b, face)
        && [(p, q), (q, r), (r, p)]
            .iter()
            .all(|&(c, d)| apart(a, b, c, d) > radius)
        && !over(a)
        && !over(b)
}

/// Whether the line from `a` to `b` passes through `blade`.
pub(super) fn through(blade: &Kite, a: Vec3, b: Vec3) -> bool {
    blade.faces().iter().any(|face| pierces(a, b, face))
}

/// Whether a stretch of wood keeps off `blade`.
pub(super) fn off(blade: &Kite, wood: &Stretch) -> bool {
    let &(a, b, thick) = wood;
    let far = nearest(a, b, blade.middle).distance(blade.middle);
    far > blade.reach + thick || blade.faces().iter().all(|face| off_wood(face, wood))
}

/// The wood of the whole plant, for leaves that keep clear of it.
pub(super) struct Wood {
    stretches: Vec<Stretch>,
    cells: Cells,
}

impl Wood {
    pub fn new(stretches: Vec<Stretch>) -> Self {
        let mut cells = Cells::default();
        for (i, stretch) in stretches.iter().enumerate() {
            cells.add(i, stretch);
        }
        Self { stretches, cells }
    }

    /// Whether no wood passes through `blade`.
    pub fn clears(&self, blade: &Kite) -> bool {
        self.cells.all(blade.middle, blade.reach, |i| {
            let wood @ &(a, b, thick) = &self.stretches[i];
            let far = nearest(a, b, blade.middle).distance(blade.middle);
            far > blade.reach + thick || blade.faces().iter().all(|face| off_wood(face, wood))
        })
    }

    /// Whether no wood reaches into a ball of `radius` about `centre`.
    pub fn clears_ball(&self, centre: Vec3, radius: f32) -> bool {
        self.cells.all(centre, radius, |i| {
            let (a, b, thick) = self.stretches[i];
            nearest(a, b, centre).distance(centre) > radius + thick
        })
    }
}

/// The blades laid so far, by the place of their middle.
pub(super) struct Tufts {
    cell: f32,
    laid: HashMap<IVec3, Vec<Kite>, BuildHasherDefault<WordHasher>>,
}

impl Tufts {
    /// For leaves that are `size` long.
    pub fn new(size: f32) -> Self {
        Self {
            cell: (size * 1.7).max(1e-3),
            laid: HashMap::default(),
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

    /// Fills `near` with the blades that wood from `a` to `b` could touch.
    pub fn along(&self, a: Vec3, b: Vec3, near: &mut Vec<Kite>) {
        near.clear();
        let (low, high) = (self.cell(a.min(b)), self.cell(a.max(b)));
        for x in low.x - 1..=high.x + 1 {
            for y in low.y - 1..=high.y + 1 {
                for z in low.z - 1..=high.z + 1 {
                    if let Some(blades) = self.laid.get(&IVec3::new(x, y, z)) {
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
    let (faces, edges) = (Faces::of(blade), blade.edges());
    near.iter().any(|other| {
        let reach = blade.reach + other.reach;
        if blade.middle.distance_squared(other.middle) >= reach * reach {
            return false;
        }
        let theirs = Faces::of(other);
        edges.iter().any(|&(a, b)| theirs.pierced(a, b))
            || other.edges().iter().any(|&(a, b)| faces.pierced(a, b))
    })
}
