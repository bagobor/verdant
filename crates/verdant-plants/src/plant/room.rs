//! Room for the sprays of a fir whose needles stand round their shoots (`brush` in
//! `ConiferParams`): where the sprays laid so far and the wood drawn so far are, so that
//! a new spray is laid through none of them and new wood is drawn through no spray.
//!
//! A spray counts as the outline of its picture ([`BODY`]), flat. Two of them may touch
//! along an edge; neither may pass through the other, and two that lie level do not lie
//! one on the other, where one would show through.

use glam::Vec3;

use super::mosaic::{Cells, Stretch, apart, nearest};
use super::tuft::{self, Kite, Tufts};
use crate::meshdata::{Leaf, perpendicular};

/// The outline of the picture of a fir's spray on its card: where up the card its shoots
/// begin and end, and two places on each edge between, each by how far out it is, in half
/// widths of the card, and how far up, in lengths.
const BODY: (f32, [(f32, f32); 2], f32) = (0.04, [(0.94, 0.08), (0.67, 0.62)], 0.98);

/// What a spray tries in turn where its place is taken: a turn in its own plane, a lift of
/// its tip and a roll about its length, radians, and its size. The small ones come last:
/// they are the short shoots of the inside of the crown, where the branches are close.
const TRIES: [(f32, f32, f32, f32); 20] = [
    (0.0, 0.0, 0.0, 1.0),
    (0.0, 0.1, 0.0, 1.0),
    (0.0, -0.1, 0.0, 1.0),
    (0.0, 0.0, 0.15, 1.0),
    (0.0, 0.0, -0.15, 1.0),
    (0.25, 0.0, 0.0, 1.0),
    (-0.25, 0.0, 0.0, 1.0),
    (0.0, 0.22, 0.0, 0.85),
    (0.0, -0.22, 0.0, 0.85),
    (0.3, 0.12, 0.0, 0.85),
    (-0.3, -0.12, 0.0, 0.85),
    (0.0, 0.0, 0.0, 0.7),
    (0.0, 0.15, 0.2, 0.7),
    (0.0, -0.15, -0.2, 0.7),
    (0.0, 0.0, 0.0, 0.55),
    (0.0, 0.18, 0.0, 0.55),
    (0.0, -0.18, 0.0, 0.55),
    (0.0, 0.0, 0.0, 0.4),
    (0.0, 0.2, 0.0, 0.4),
    (0.0, -0.2, 0.0, 0.4),
];

/// How far apart two pieces of wood stay, metres, and how near its foot a spray's own
/// wood passes.
const GAP: f32 = 0.002;
const HELD: f32 = 0.02;

/// How near two sprays that lie nearly level with each other may come, metres, and the
/// cosine of the angle between them under which they count as level: nearer, one shows
/// through the other.
const CLOSE: (f32, f32) = (0.003, 0.9986);

/// Whether the flat spray `a` lies on `b` where they are nearly level: a corner of it
/// over `b`'s outline, nearer than [`CLOSE`].
fn lies_on(a: &Kite, b: &Kite) -> bool {
    let (ours, theirs) = (a.outline(), b.outline());
    let face = |o: &[Vec3; 6]| (o[1] - o[0]).cross(o[5] - o[0]).normalize_or_zero();
    let normal = face(&theirs);
    if face(&ours).dot(normal).abs() < CLOSE.1 {
        return false;
    }
    let inside = |q: Vec3| {
        (0..6).all(|i| {
            let (from, to) = (theirs[i], theirs[(i + 1) % 6]);
            (to - from).cross(q - from).dot(normal) >= 0.0
        })
    };
    ours.iter()
        .chain(std::iter::once(&a.middle()))
        .any(|&q| (q - theirs[0]).dot(normal).abs() < CLOSE.0 && inside(q))
}

/// Whether `spray` would cut through one of `near`, or lie on one.
fn taken(spray: &Kite, near: &[Kite]) -> bool {
    tuft::taken(spray, near)
        || near.iter().any(|other| {
            let reach = spray.reach() + other.reach();
            spray.middle().distance_squared(other.middle()) < reach * reach
                && (lies_on(spray, other) || lies_on(other, spray))
        })
}

/// The outline of the spray that `leaf` draws.
pub(super) fn body(leaf: &Leaf) -> Kite {
    let dir = leaf.dir.normalize_or(Vec3::Y);
    let normal = (leaf.normal - dir * leaf.normal.dot(dir)).normalize_or(perpendicular(dir));
    let across = dir.cross(normal).normalize();
    let at = |out: f32, up: f32| {
        leaf.base + across * (out * 0.5 * leaf.width) + dir * (up * leaf.length)
    };
    let (foot, edge, tip) = BODY;
    Kite::flat(
        at(0.0, foot),
        at(0.0, tip),
        [1.0, -1.0].map(|side| edge.map(|(out, up)| at(side * out, up))),
    )
}

/// What a pass of a fir leaves for the next (see `kept_apart` in `conifer.rs`): its room,
/// how each branch leaves the trunk (see `APART_TILTS` there), and, once the second pass
/// is through, how each spray along a branch lies, with the number of its branch, or that
/// it has no room.
pub(super) struct Sketch {
    pub room: Room,
    pub tilts: Vec<Option<f32>>,
    pub plates: Option<Vec<Option<(Leaf, u32)>>>,
}

/// The sprays laid and the wood drawn so far. A piece of wood has a number, its owner:
/// 0 is the trunk, and a spray may lie against the wood it grows on.
pub(super) struct Room {
    laid: Tufts,
    near: Vec<Kite>,
    wood: Vec<(Stretch, u32)>,
    cells: Cells,
    /// Every spray, with its foot and the wood it grows on.
    #[cfg(test)]
    sprays: Vec<(Kite, Vec3, [u32; 2])>,
}

impl Room {
    /// For sprays `size` long.
    pub fn new(size: f32) -> Self {
        Self {
            laid: Tufts::new(size),
            near: Vec::new(),
            wood: Vec::new(),
            cells: Cells::default(),
            #[cfg(test)]
            sprays: Vec::new(),
        }
    }

    /// The room that the passes before leave: their wood drawn, and their sprays laid.
    pub fn seeded(size: f32, known: &Sketch) -> Self {
        let mut room = Self::new(size);
        for &((a, b, radius), owner) in &known.room.wood {
            room.wood(a, b, radius, owner);
        }
        for (leaf, owner) in known.plates.iter().flatten().flatten() {
            room.lay(body(leaf), leaf.base, [*owner; 2]);
        }
        room
    }

    fn lay(&mut self, spray: Kite, _foot: Vec3, _own: [u32; 2]) {
        self.laid.add(spray);
        #[cfg(test)]
        self.sprays.push((spray, _foot, _own));
    }

    /// A stretch of the wood numbered `owner`.
    pub fn wood(&mut self, a: Vec3, b: Vec3, radius: f32, owner: u32) {
        let stretch = (a, b, radius);
        self.cells.add(self.wood.len(), &stretch);
        self.wood.push((stretch, owner));
    }

    /// Whether wood from `a` to `b`, `radius` thick, would cross no wood but its `own`
    /// and run through no spray laid so far.
    pub fn wood_free(&mut self, a: Vec3, b: Vec3, radius: f32, own: [u32; 2]) -> bool {
        let clear = self
            .cells
            .all((a + b) * 0.5, a.distance(b) * 0.5 + radius, |i| {
                let ((c, d, thick), owner) = self.wood[i];
                own.contains(&owner) || apart(a, b, c, d) > radius + thick + GAP
            });
        clear && self.spray_free(a, b, radius)
    }

    /// Whether wood from `a` to `b`, `radius` thick, would run through no spray laid so
    /// far.
    pub fn spray_free(&mut self, a: Vec3, b: Vec3, radius: f32) -> bool {
        let stretch = (a, b, radius);
        let mut near = std::mem::take(&mut self.near);
        self.laid.along(a, b, &mut near);
        let clear = near.iter().all(|spray| tuft::off(spray, &stretch));
        self.near = near;
        clear
    }

    /// Whether `spray`, which grows at `foot` on the wood `own`, keeps clear of the
    /// stretch `wood` of `owner`. It lies against its own wood where it grows from it;
    /// further along, that wood does not come up through it.
    fn clear_of(spray: &Kite, foot: Vec3, own: [u32; 2], wood: &Stretch, owner: u32) -> bool {
        let &(a, b, thick) = wood;
        if !own.contains(&owner) {
            return tuft::off(spray, wood);
        }
        nearest(a, b, foot).distance(foot) < thick + HELD || !tuft::through(spray, a, b)
    }

    /// `leaf` as it lies where it cuts through no spray laid before it and no wood but
    /// its `own`: as asked, or turned about its foot and smaller, the first of [`TRIES`]
    /// that has room. `None` where none has.
    pub fn fit(&mut self, leaf: &Leaf, own: [u32; 2]) -> Option<Leaf> {
        let dir = leaf.dir.normalize_or(Vec3::Y);
        let normal = (leaf.normal - dir * leaf.normal.dot(dir)).normalize_or(perpendicular(dir));
        let across = dir.cross(normal).normalize();
        let mut near = std::mem::take(&mut self.near);
        self.laid.around(leaf.base, &mut near);
        let found = TRIES.iter().find_map(|&(yaw, pitch, roll, scale)| {
            let turned = dir * yaw.cos() + across * yaw.sin();
            let lifted = turned * pitch.cos() + normal * pitch.sin();
            let up = normal * pitch.cos() - turned * pitch.sin();
            let side = lifted.cross(up);
            let posed = Leaf {
                dir: lifted,
                normal: up * roll.cos() + side * roll.sin(),
                length: leaf.length * scale,
                width: leaf.width * scale,
                ..*leaf
            };
            let kite = body(&posed);
            let free = !taken(&kite, &near)
                && self.cells.all(kite.middle(), kite.reach(), |i| {
                    let (wood, owner) = &self.wood[i];
                    Self::clear_of(&kite, leaf.base, own, wood, *owner)
                });
            free.then_some((posed, kite))
        });
        self.near = near;
        let (posed, kite) = found?;
        self.lay(kite, leaf.base, own);
        Some(posed)
    }

    /// How many sprays there are, how many pairs of them cut through each other or lie
    /// on each other, and how many times wood runs through a spray. It tries every pair,
    /// without the grids.
    #[cfg(test)]
    pub fn crossings(&self) -> (usize, usize, usize) {
        let mut cuts = 0;
        for (i, (a, ..)) in self.sprays.iter().enumerate() {
            for (b, ..) in &self.sprays[i + 1..] {
                cuts += usize::from(taken(a, std::slice::from_ref(b)));
            }
        }
        let pierced = self
            .sprays
            .iter()
            .map(|(spray, foot, own)| {
                let hit = |(wood, owner): &&(Stretch, u32)| {
                    !Self::clear_of(spray, *foot, *own, wood, *owner)
                };
                self.wood.iter().filter(hit).count()
            })
            .sum();
        (self.sprays.len(), cuts, pierced)
    }
}
