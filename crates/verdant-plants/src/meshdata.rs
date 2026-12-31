//! Engine-independent mesh buffers and the few primitives every plant is assembled from:
//! tubes (trunks, branches, stems), strips (blades, leaves, petals, fronds), flat cards
//! (blossoms) and ellipsoids (fruits, berries, flower centres).
//!
//! Every vertex carries a wind weight, see [`Wind`].

use crate::relief::{Pose, Relief};
use crate::texture::POME_STALK;
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Per-vertex wind weights, exported as one RGBA vertex attribute.
///
/// * `bend` (R): how far the vertex follows the bending of the whole plant; 0 at the
///   ground, 1 at the top. Filled in by [`MeshData::bake_bend`].
/// * `sway` (G): how far it follows the slower, independent swaying of its branch;
///   grows along each branch from where the branch leaves the trunk.
/// * `flutter` (B): the small, fast trembling of leaf and petal edges.
/// * `phase` (A): a random number per branch or leaf so that neighbours don't move in step.
///
/// `limb` says which way the limbs between the vertex and the ground point; it goes into
/// two more vertex attributes, see [`Limb`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Wind {
    pub sway: f32,
    pub flutter: f32,
    pub phase: f32,
    pub limb: Limb,
}

impl Wind {
    pub const fn new(sway: f32, flutter: f32, phase: f32) -> Self {
        Self {
            sway,
            flutter,
            phase,
            limb: Limb::ZERO,
        }
    }

    /// The same wind on a vertex whose limbs point as `limb` says.
    pub const fn with_limb(self, limb: Limb) -> Self {
        Self { limb, ..self }
    }
}

/// Which way the limbs a vertex hangs from point, weighted by how much each adds to its
/// sway: the sum of `a aᵀ Δsway` over every stretch of limb between the ground and the
/// vertex, where `a` is the stretch's direction and `Δsway` how much the sway weight
/// grows along it. A symmetric 3×3 matrix, stored as `[xx, yy, zz, xy, xz, yz]`.
///
/// The shader moves a vertex by `sway · o − limb · o` for a swing `o`: each stretch of
/// limb passes on only the part of the swing across it, so a limb turns about its foot
/// instead of being pushed along itself and drawn out. Zero (the default) moves the
/// vertex by the whole swing, as for grass and flowers. What grows from a limb starts
/// with the limb's value where it is fixed, so that it moves with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limb(pub [f32; 6]);

impl Limb {
    pub const ZERO: Self = Self([0.0; 6]);

    /// This, and a stretch pointing along `dir` over which the sway weight grows by `grows`.
    pub fn and(self, dir: Vec3, grows: f32) -> Self {
        let a = dir.normalize_or_zero();
        let m = &self.0;
        Self([
            m[0] + a.x * a.x * grows,
            m[1] + a.y * a.y * grows,
            m[2] + a.z * a.z * grows,
            m[3] + a.x * a.y * grows,
            m[4] + a.x * a.z * grows,
            m[5] + a.y * a.z * grows,
        ])
    }

    /// The value `k` of the way from this one to `other`.
    pub fn lerp(self, other: Self, k: f32) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] + (other.0[i] - self.0[i]) * k
        }))
    }

    /// The matrix times `v`.
    pub fn times(&self, v: Vec3) -> Vec3 {
        let m = &self.0;
        Vec3::new(
            m[0] * v.x + m[3] * v.y + m[4] * v.z,
            m[3] * v.x + m[1] * v.y + m[5] * v.z,
            m[4] * v.x + m[5] * v.y + m[2] * v.z,
        )
    }

    /// Fills in the `limb` of every point of a limb that starts as `start`, from the
    /// points' positions and sway weights.
    pub fn fill(path: &mut [TubePoint], start: Self) {
        let mut limb = start;
        for i in 0..path.len() {
            if i > 0 {
                let (a, b) = (path[i - 1], path[i]);
                limb = limb.and(b.pos - a.pos, b.sway - a.sway);
            }
            path[i].limb = limb;
        }
    }
}

/// How a mesh is thinned out for a lower level of detail, see [`crate::plant::Lod`].
///
/// None of it draws random numbers, so every level of a plant has the same shape.
#[derive(Clone, Copy, Debug)]
pub struct Thinning {
    /// Multiplies the faces around tubes and balls and the segments along leaves.
    pub mesh: f32,
    /// Share of the leaves and cards that are built at all.
    pub keep: f32,
    /// The built ones are this much longer and wider, to cover for the missing ones.
    pub grow_length: f32,
    pub grow_width: f32,
    /// No leaf is grown past this length; one that is longer already stays as it is.
    /// A leaf a metre long at the top of a tree, grown threefold, would stand metres
    /// above the full plant.
    pub longest: f32,
    /// Leaves and cards asked for so far.
    count: u32,
}

impl Default for Thinning {
    fn default() -> Self {
        Self {
            mesh: 1.0,
            keep: 1.0,
            grow_length: 1.0,
            grow_width: 1.0,
            longest: f32::INFINITY,
            count: 0,
        }
    }
}

impl Thinning {
    /// Fewer faces, every leaf kept.
    pub fn coarse(mesh: f32) -> Self {
        Self {
            mesh: mesh.clamp(0.05, 1.0),
            ..Self::default()
        }
    }

    /// `keep` of the leaves, each grown to cover for the ones that are gone: all of it
    /// in width for blades (`widen`), or evenly in length and width. `left` is the
    /// share of the leaves that is left on the whole plant, which is less than `keep`
    /// where twigs go as well.
    pub fn fewer(mesh: f32, keep: f32, left: f32, widen: bool) -> Self {
        let keep = keep.clamp(0.02, 1.0);
        let left = left.clamp(0.02, 1.0);
        let (grow_length, grow_width) = if widen {
            (1.0, (1.0 / left).min(4.0))
        } else {
            let grow = left.powf(-0.5).min(3.0);
            (grow, grow)
        };
        Self {
            keep,
            grow_length,
            grow_width,
            ..Self::coarse(mesh)
        }
    }

    fn scaled(&self, count: u32, min: u32) -> u32 {
        if self.mesh >= 1.0 {
            count
        } else {
            ((count as f32 * self.mesh).round() as u32).clamp(min.min(count), count)
        }
    }

    /// Whether the next leaf is built. The kept ones are spread evenly over the plant,
    /// and a level that keeps fewer keeps a subset of what the level above it kept.
    fn next(&mut self) -> bool {
        let i = self.count;
        self.count += 1;
        self.keep >= 1.0 || (i as f32 * 0.618_034 + 0.5).fract() < self.keep
    }
}

/// How the leaves of a mesh are shaped beyond a bent strip. The default shapes
/// nothing, and a leaf is then built exactly as it was before this existed.
///
/// None of it draws random numbers: the same plant has the same branches whatever its
/// leaves look like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeafForm {
    /// Turns the leaf about its midrib between foot and tip, radians.
    pub twist: f32,
    /// Rolls the last stretch of the leaf up, radians: positive towards its face,
    /// negative under.
    pub roll: f32,
    /// Height of the waves along its edges, as a share of the leaf's half-width.
    pub wave: f32,
    /// Waves along each edge.
    pub waves: f32,
    /// Strips across the leaf. 0 takes as few as the shape needs; a leaf a metre wide
    /// wants more, so that waves and folds are round.
    pub columns: u32,
}

impl LeafForm {
    /// Whether leaves are left as the plant builds them.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// Segments along a leaf the plant would build with `segments`: enough for the
    /// roll, the twist and the waves to be round.
    fn segments(&self, segments: u32) -> u32 {
        if self.is_plain() {
            return segments;
        }
        let roll = (self.roll.abs() / 0.14).ceil() as u32;
        let twist = (self.twist.abs() / 0.3).ceil() as u32;
        let waves = if self.wave != 0.0 {
            (self.waves.abs() * 5.0).ceil() as u32
        } else {
            0
        };
        segments.max(roll).max(twist).max(waves).clamp(2, 28)
    }

    /// Strips across a leaf, an even number so that one row of vertices is the midrib.
    fn strips(&self) -> u32 {
        let wanted = match self.columns {
            0 if self.wave != 0.0 => 4,
            0 => 2,
            n => n,
        };
        wanted.clamp(2, 16).div_ceil(2) * 2
    }
}

/// What [`MeshData::blade`] builds.
pub struct ReliefLeaf<'a> {
    pub relief: &'a Relief,
    pub pose: &'a Pose,
    /// Where the stalk ends and the veins start.
    pub joint: Vec3,
    /// Which way the midrib runs and which way the blade faces, square to each other.
    pub dir: Vec3,
    pub normal: Vec3,
    /// The length of its card.
    pub length: f32,
    pub wind: Wind,
    /// How much more the blade sways a card's length from the joint.
    pub sway_gain: f32,
    /// See [`Leaf::puff`].
    pub puff: Option<(Vec3, f32)>,
    /// No part of it goes below this height.
    pub floor: f32,
}

/// Half the width of a leaf's stalk, as a share of the length of its card.
const STALK_RADIUS: f32 = 0.0095;

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// `[bend, sway, flutter, phase]`, each in `[0, 1]`.
    pub wind: Vec<[f32; 4]>,
    /// The [`Limb`] of every vertex.
    pub limb: Vec<[f32; 6]>,
    pub indices: Vec<u32>,
    /// How much of its material's glow each vertex gives off, 0 to 1; empty when the
    /// glow is the same everywhere. Set by `grow` once the vertices are final, see
    /// [`crate::plant::Glow::along`].
    pub glow: Vec<f32>,
    /// How far each vertex has turned to its material's gradient colour, 0 to 1; empty
    /// when no gradient runs along the plant. Set by `grow` like `glow`, see
    /// [`crate::plant::Look::tint`].
    pub tint: Vec<f32>,
    /// How much of the light from the sky reaches each vertex past the plant's own
    /// crown, 0 to 1, to multiply the ambient light by; empty when the plant has no
    /// crown shade. Set once the vertices are final, see
    /// [`crate::plant::PlantLook::crown_shade`].
    pub shade: Vec<f32>,
    /// How leaves built from here on are shaped.
    pub form: LeafForm,
    /// Volume of the solid shapes in the mesh (tubes, ellipsoids, domes), m³. Weights
    /// are estimated from it.
    pub volume: f32,
    /// Level of detail the primitives below are built at.
    pub thinning: Thinning,
    /// Vertices that bend with the plant as if they were at another height, see
    /// [`MeshData::bake_bend`]: `(vertex, height)`.
    pub(crate) pinned: Vec<(u32, f32)>,
    /// Points where something is fixed to the plant: the foot of a leaf, the ends of a
    /// branch, the poles of a fruit. [`MeshData::simplify`] leaves the mesh around
    /// them as it is.
    pub(crate) anchors: Vec<Anchor>,
    /// The tubes in the mesh, in the order they were built.
    pub(crate) tubes: Vec<Tube>,
    /// The spikes in the mesh: the vertices of each, and the radius of its foot.
    pub(crate) spikes: Vec<(std::ops::Range<u32>, f32)>,
    /// Vertices of small solid shapes (fruits, seeds, flower centres), which are not
    /// simplified.
    pub(crate) fixed: Vec<u32>,
    /// Set on the scrap mesh a muted builder hands out (see `Builder::mute`): what is
    /// built into it would be thrown away, so the primitives return at once. Nothing
    /// that grows a plant reads a mesh back, so the plant stays the same.
    pub(crate) discards: bool,
    /// Room for the cross-sections of a leaf while [`MeshData::leaf`] builds it, kept
    /// so that a plant of a hundred thousand needles doesn't ask for memory three times
    /// a needle.
    pub(crate) strip_points: Vec<StripPoint>,
}

/// A point where something is fixed to the plant.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub pos: Vec3,
    /// What is fixed here is a branch or a fruit, which is as thick as what it is fixed
    /// to and can pass through its surface some way from this point; a leaf doesn't.
    pub thick: bool,
}

/// Where a tube is in its mesh.
#[derive(Clone, Debug)]
pub(crate) struct Tube {
    /// Its first vertex; every ring is `ring` vertices, one ring after the other.
    first: u32,
    ring: u32,
    /// Where its triangles start in the index list: two per side between each pair of
    /// rings, then one per side that closes the end.
    index: usize,
    /// Centre and radius of every ring.
    path: Vec<(Vec3, f32)>,
}

/// One vertex with all it carries, laid out for the mesh optimizer.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Packed([f32; 20]);

impl meshopt::DecodePosition for Packed {
    fn decode_position(&self) -> [f32; 3] {
        [self.0[0], self.0[1], self.0[2]]
    }
}

/// Whether no two of `vertices` are at the same position, zero and minus zero counted
/// as one (`Packed` holds no minus zero).
fn positions_differ(vertices: &[Packed]) -> bool {
    let mut seen = std::collections::HashSet::with_capacity_and_hasher(
        vertices.len(),
        std::hash::BuildHasherDefault::<WordHasher>::default(),
    );
    vertices
        .iter()
        .all(|v| seen.insert([v.0[0], v.0[1], v.0[2]].map(f32::to_bits)))
}

/// The remap meshoptimizer's `generate_vertex_remap` makes, bit for bit: in the order
/// `indices` first use them, a vertex the same in every bit as one met before takes its
/// number, any other the next one; those never used get `u32::MAX`. Also the number of
/// vertices left. A quarter faster than meshoptimizer's on these meshes, as it hashes
/// the words of a vertex in one pass.
fn merge_copies(vertices: &[Packed], indices: &[u32]) -> (usize, Vec<u32>) {
    let mut first = std::collections::HashMap::with_capacity_and_hasher(
        vertices.len(),
        std::hash::BuildHasherDefault::<WordHasher>::default(),
    );
    let mut remap = vec![u32::MAX; vertices.len()];
    let mut next = 0u32;
    for &i in indices {
        if remap[i as usize] != u32::MAX {
            continue;
        }
        let same = *first
            .entry(vertices[i as usize].0.map(f32::to_bits))
            .or_insert(i);
        remap[i as usize] = if same == i {
            next += 1;
            next - 1
        } else {
            remap[same as usize]
        };
    }
    (next as usize, remap)
}

/// [`merge_copies`] when no two vertices are the same: every vertex numbered in the
/// order `indices` first use it, those never used `u32::MAX`. Also the number of
/// vertices used.
fn first_use(indices: &[u32], vertex_count: usize) -> (usize, Vec<u32>) {
    let mut remap = vec![u32::MAX; vertex_count];
    let mut next = 0u32;
    for &i in indices {
        let new = &mut remap[i as usize];
        if *new == u32::MAX {
            *new = next;
            next += 1;
        }
    }
    (next as usize, remap)
}

/// A quick hash of a few 32-bit words, for [`positions_differ`], [`merge_copies`] and the
/// grids things are looked up in. The standard hasher is built to withstand chosen keys,
/// which a mesh's own positions are not.
#[derive(Default)]
pub(crate) struct WordHasher(u64);

impl std::hash::Hasher for WordHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(4) {
            let mut word = [0u8; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u32(u32::from_le_bytes(word));
        }
    }

    fn write_u32(&mut self, word: u32) {
        self.0 = (self.0.rotate_left(5) ^ word as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u32(n as u32);
    }
}

/// A repeatable value in `[-1, 1]` for a pair of numbers.
fn hash_signed(a: u32, b: u32) -> f32 {
    let h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h >> 8) & 0xFFFF) as f32 / 32767.5 - 1.0
}

/// One cross-section of a tube.
#[derive(Clone, Copy, Debug)]
pub struct TubePoint {
    pub pos: Vec3,
    pub radius: f32,
    pub sway: f32,
    /// See [`Limb`]; [`Limb::fill`] works it out along a path.
    pub limb: Limb,
}

/// One cross-section of a strip: its centre, half-width vector and facing.
#[derive(Clone, Copy, Debug)]
pub struct StripPoint {
    pub pos: Vec3,
    pub side: Vec3,
    pub normal: Vec3,
    /// Texture coordinate along the strip (0 at the tip, 1 at the base, like a leaf image).
    pub v: f32,
    pub wind: Wind,
}

/// Any vector at right angles to `v`.
pub fn perpendicular(v: Vec3) -> Vec3 {
    let other = if v.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    v.cross(other).normalize_or(Vec3::X)
}

impl MeshData {
    /// Surface area of the mesh (one side), m².
    pub fn area(&self) -> f32 {
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| Vec3::from_array(self.positions[i as usize]));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }

    /// Whether `other` has the same vertices and triangles, to the bit: everything a
    /// file of the mesh holds.
    pub fn same_vertices(&self, other: &MeshData) -> bool {
        self.positions == other.positions
            && self.normals == other.normals
            && self.uvs == other.uvs
            && self.wind == other.wind
            && self.limb == other.limb
            && self.indices == other.indices
            && self.glow == other.glow
            && self.tint == other.tint
            && self.shade == other.shade
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// The centre and radius of every ring of every tube, tube by tube. Empty once the
    /// mesh is optimized.
    pub(crate) fn tube_paths(&self) -> impl Iterator<Item = &[(Vec3, f32)]> {
        self.tubes.iter().map(|t| t.path.as_slice())
    }

    /// Reorders the mesh for the graphics card, without changing how it looks: vertices
    /// that are the same in every way become one, triangles are put in the order that
    /// reuses the most recent vertices and draws the outside of the plant first, and
    /// vertices are stored in the order the triangles ask for them. The triangles stay
    /// the same; only their order and the number of vertices change.
    ///
    /// This is [meshoptimizer](https://github.com/zeux/meshoptimizer)'s FIFO vertex
    /// cache, overdraw and vertex fetch passes, after merging equal vertices as its
    /// indexing does. Call it after [`MeshData::bake_bend`].
    pub fn optimize(&mut self) {
        // Vertex numbers change, so what was pinned can no longer be found.
        self.pinned.clear();
        // Building is over: the leaves' scratch buffer is not carried along.
        self.strip_points = Vec::new();
        self.fixed.clear();
        self.tubes.clear();
        self.spikes.clear();
        if self.indices.is_empty() {
            return;
        }
        // Glow and tint are carried along when they are set already (a plant's remains
        // are cut after they are); otherwise they are 0 for every vertex, which changes
        // nothing.
        let (glows, tints) = (
            self.glow.len() == self.positions.len(),
            self.tint.len() == self.positions.len(),
        );
        let packed: Vec<Packed> = (0..self.positions.len())
            .map(|i| {
                let (p, n, uv, w, l) = (
                    self.positions[i],
                    self.normals[i],
                    self.uvs[i],
                    self.wind[i],
                    self.limb[i],
                );
                let glow = if glows { self.glow[i] } else { 0.0 };
                let tint = if tints { self.tint[i] } else { 0.0 };
                // Zero and minus zero are the same place.
                Packed(
                    [
                        p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1], w[0], w[1], w[2], w[3],
                        l[0], l[1], l[2], l[3], l[4], l[5], glow, tint,
                    ]
                    .map(|v| v + 0.0),
                )
            })
            .collect();
        // Vertices that are the same in every way share a position. Where none do,
        // nothing is merged and the vertices are only numbered in the order the
        // triangles first use them, without hashing whole vertices: that took a fifth of
        // the time of a plant of 300 000 of them.
        let (count, remap) = if positions_differ(&packed) {
            first_use(&self.indices, packed.len())
        } else {
            merge_copies(&packed, &self.indices)
        };
        let mut indices = meshopt::remap_index_buffer(Some(&self.indices), count, &remap);
        let packed = meshopt::remap_vertex_buffer(&packed, count, &remap);
        // The FIFO pass, not meshoptimizer's general one: over every preset it leaves
        // 0.968 vertex cache misses per triangle against 0.955, and generating a plant
        // takes an eighth less time. These meshes are strips and needles, with little to
        // reuse either way (0.997 without the pass).
        meshopt::optimize_vertex_cache_fifo_in_place(&mut indices, count, 16);
        meshopt::optimize_overdraw_in_place_decoder(&mut indices, &packed, 1.05);
        let packed = meshopt::optimize_vertex_fetch(&mut indices, &packed);

        self.indices = indices;
        self.positions = packed.iter().map(|v| [v.0[0], v.0[1], v.0[2]]).collect();
        self.normals = packed.iter().map(|v| [v.0[3], v.0[4], v.0[5]]).collect();
        self.uvs = packed.iter().map(|v| [v.0[6], v.0[7]]).collect();
        self.wind = packed
            .iter()
            .map(|v| [v.0[8], v.0[9], v.0[10], v.0[11]])
            .collect();
        self.limb = packed
            .iter()
            .map(|v| std::array::from_fn(|i| v.0[12 + i]))
            .collect();
        if glows {
            self.glow = packed.iter().map(|v| v.0[18]).collect();
        }
        if tints {
            self.tint = packed.iter().map(|v| v.0[19]).collect();
        }
    }

    /// The centre and radius of every ring of every tube, to move them with the mesh.
    pub(crate) fn tube_paths_mut(&mut self) -> impl Iterator<Item = &mut Vec<(Vec3, f32)>> {
        self.tubes.iter_mut().map(|t| &mut t.path)
    }

    /// Every tube: its first vertex, the vertices to a ring, and the centre and radius
    /// of every ring. The ring after the last is the vertex that closes its end.
    pub(crate) fn tube_layout(&self) -> impl Iterator<Item = (u32, u32, &[(Vec3, f32)])> {
        self.tubes
            .iter()
            .map(|t| (t.first, t.ring, t.path.as_slice()))
    }

    /// A new vertex `t` of the way from vertex `a` to vertex `b`, with all that they
    /// carry in between.
    pub(crate) fn between(&mut self, a: u32, b: u32, t: f32) -> u32 {
        if self.discards {
            return 0;
        }
        let (a, b) = (a as usize, b as usize);
        let index = self.positions.len() as u32;
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        let pos: [f32; 3] =
            std::array::from_fn(|k| lerp(self.positions[a][k], self.positions[b][k]));
        let normal = Vec3::from_array(self.normals[a])
            .lerp(Vec3::from_array(self.normals[b]), t)
            .normalize_or(Vec3::from_array(self.normals[a]));
        let uv = std::array::from_fn(|k| lerp(self.uvs[a][k], self.uvs[b][k]));
        let wind: [f32; 4] = std::array::from_fn(|k| lerp(self.wind[a][k], self.wind[b][k]));
        let limb = std::array::from_fn(|k| lerp(self.limb[a][k], self.limb[b][k]));
        self.positions.push(pos);
        self.normals.push(normal.to_array());
        self.uvs.push(uv);
        // A phase is not a quantity in between: keep the nearer one.
        self.wind.push(if t < 0.5 {
            [wind[0], wind[1], wind[2], self.wind[a][3]]
        } else {
            [wind[0], wind[1], wind[2], self.wind[b][3]]
        });
        self.limb.push(limb);
        for list in [&mut self.glow, &mut self.tint, &mut self.shade] {
            if list.len() > a.max(b) {
                let value = lerp(list[a], list[b]);
                list.push(value);
            }
        }
        index
    }

    /// Drops the vertices no triangle uses and keeps the order of the rest. What was
    /// noted by vertex number (tubes, pins, fixed vertices) and the anchors are
    /// forgotten: call it only once the mesh is simplified.
    pub(crate) fn compact(&mut self) {
        let mut new = vec![u32::MAX; self.positions.len()];
        let mut kept = 0u32;
        for &i in &self.indices {
            if new[i as usize] == u32::MAX {
                new[i as usize] = 0;
            }
        }
        let used: Vec<usize> = (0..self.positions.len())
            .filter(|&i| new[i] != u32::MAX)
            .collect();
        for &i in &used {
            new[i] = kept;
            kept += 1;
        }
        fn pick<T: Copy>(list: &[T], used: &[usize]) -> Vec<T> {
            if list.is_empty() {
                Vec::new()
            } else {
                used.iter().map(|&i| list[i]).collect()
            }
        }
        self.positions = pick(&self.positions, &used);
        self.normals = pick(&self.normals, &used);
        self.uvs = pick(&self.uvs, &used);
        self.wind = pick(&self.wind, &used);
        self.limb = pick(&self.limb, &used);
        self.glow = pick(&self.glow, &used);
        self.tint = pick(&self.tint, &used);
        self.shade = pick(&self.shade, &used);
        for i in &mut self.indices {
            *i = new[*i as usize];
        }
        self.tubes.clear();
        self.spikes.clear();
        self.pinned.clear();
        self.fixed.clear();
        self.anchors.clear();
    }

    /// Adds the triangles of `other` to this mesh. Per-vertex lists that only one of
    /// the two has are filled for the other's vertices with what an empty list stands
    /// for: glow and shade 1, tint 0.
    pub(crate) fn append(&mut self, other: &MeshData) {
        if self.discards {
            return;
        }
        let offset = self.positions.len() as u32;
        let (mine, theirs) = (self.positions.len(), other.positions.len());
        for (list, more, none) in [
            (&mut self.glow, &other.glow, 1.0),
            (&mut self.tint, &other.tint, 0.0),
            (&mut self.shade, &other.shade, 1.0),
        ] {
            if list.is_empty() && more.is_empty() {
                continue;
            }
            list.resize(mine, none);
            if more.len() == theirs {
                list.extend_from_slice(more);
            } else {
                list.resize(mine + theirs, none);
            }
        }
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.wind.extend_from_slice(&other.wind);
        self.limb.extend_from_slice(&other.limb);
        self.indices
            .extend(other.indices.iter().map(|i| i + offset));
        self.volume += other.volume;
    }

    /// Takes triangles out of the mesh where that moves its surface by no more than
    /// `error` metres: what is flat, or finer than can be seen from where this level of
    /// detail is shown. Open edges (the ends of branches, the outlines of leaves) stay
    /// where they are, and so does the mesh around every one of `anchors`, the points
    /// where something is fixed to the plant (see [`MeshData::anchors`]): a branch
    /// keeps its ring of vertices where a twig, leaf or fruit sits on it, so nothing
    /// comes off. Vertices are only removed, never moved, so those left keep their wind
    /// weights. Call it after
    /// [`MeshData::bake_bend`] and before [`MeshData::optimize`], which drops the
    /// vertices that are no longer used. This is meshoptimizer's simplifier.
    pub fn simplify(&mut self, error: f32, anchors: &[Anchor]) {
        if self.indices.is_empty() || error <= 0.0 {
            return;
        }
        // Triangles on either side of a removed vertex should agree on which way they
        // face, on how they move in wind and on where they are in the texture, or the
        // mesh would shade, sway and be painted differently from the full one.
        const NORMAL: f32 = 0.5;
        const WIND: f32 = 1.5;
        const TEXTURE: f32 = 1.0;
        let attributes: Vec<f32> = (0..self.positions.len())
            .flat_map(|i| {
                let (n, w, uv) = (self.normals[i], self.wind[i], self.uvs[i]);
                [n[0], n[1], n[2], w[0], w[1], w[2], w[3], uv[0], uv[1]]
            })
            .collect();
        let weights = [
            NORMAL, NORMAL, NORMAL, WIND, WIND, WIND, WIND, TEXTURE, TEXTURE,
        ];
        let mut locks = vec![false; self.positions.len()];
        for &v in &self.fixed {
            locks[v as usize] = true;
        }
        self.thin_tubes(error, anchors, &mut locks);
        let simplified = meshopt::simplify_with_attributes_and_locks_decoder(
            &self.indices,
            &self.positions,
            &attributes,
            &weights,
            weights.len() * std::mem::size_of::<f32>(),
            &locks,
            0,
            error,
            meshopt::SimplifyOptions::LockBorder | meshopt::SimplifyOptions::ErrorAbsolute,
            None,
        );
        if !simplified.is_empty() {
            self.indices = simplified;
        }
    }

    /// The points where something is fixed to this mesh or this mesh to something.
    pub fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    /// Simplifies the tubes ring by ring, which keeps a thin twig a tube where taking
    /// single vertices out would pinch it apart.
    ///
    /// The rings at both ends of every stretch of tube that an anchor is in or on are
    /// held. For a branch or fruit fixed at a joint that is the stretch before it and
    /// the one after: a twig that leaves its branch at a shallow angle comes out of it
    /// well past the joint it starts at. A leaf at a joint holds that ring only. Of the other rings, those go that the tube passes within
    /// `error` of without them. What is left of a tube is locked for the simplifier
    /// that follows, unless the tube is thick enough there to lose single vertices.
    fn thin_tubes(&mut self, error: f32, anchors: &[Anchor], locks: &mut [bool]) {
        let mut indices = Vec::with_capacity(self.indices.len());
        let mut copied = 0;
        // In order from one side of the plant to the other: a tube looks only at those
        // between its own two sides.
        let mut across: Vec<&Anchor> = anchors.iter().collect();
        across.sort_unstable_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
        for tube in &self.tubes {
            let (first, ring, path) = (tube.first, tube.ring, &tube.path);
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for (pos, radius) in path {
                lo = lo.min(*pos - radius * 1.5 - 1e-3);
                hi = hi.max(*pos + radius * 1.5 + 1e-3);
            }
            let mut held = vec![false; path.len()];
            let start = across.partition_point(|a| a.pos.x < lo.x);
            for anchor in across[start..].iter().take_while(|a| a.pos.x <= hi.x) {
                let a = anchor.pos;
                if a.cmplt(lo).any() || a.cmpgt(hi).any() {
                    continue;
                }
                for (k, pair) in path.windows(2).enumerate() {
                    let ((p, rp), (q, rq)) = (pair[0], pair[1]);
                    let along = q - p;
                    let t =
                        ((a - p).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    if a.distance(p + along * t) <= rp.max(rq) * 1.5 + 1e-3 {
                        held[k] |= anchor.thick || t < 0.95;
                        held[k + 1] |= anchor.thick || t > 0.05;
                    }
                }
            }

            // From each ring that stays, skip as many as the tube can do without.
            let last = path.len() - 1;
            let mut kept = vec![0usize];
            while kept[kept.len() - 1] < last {
                let from = kept[kept.len() - 1];
                let mut to = from + 1;
                while to < last && !held[to] {
                    let next = to + 1;
                    let ((p, rp), (q, rq)) = (path[from], path[next]);
                    let straight = (from + 1..next).all(|m| {
                        let (c, r) = path[m];
                        let along = q - p;
                        let t = ((c - p).dot(along) / along.length_squared().max(1e-12))
                            .clamp(0.0, 1.0);
                        c.distance(p + along * t) + (r - (rp + (rq - rp) * t)).abs() <= error
                    });
                    if !straight {
                        break;
                    }
                    to = next;
                }
                kept.push(to);
            }

            let sides = ring - 1;
            let walls = tube.index + last * sides as usize * 6;
            indices.extend_from_slice(&self.indices[copied..tube.index]);
            for pair in kept.windows(2) {
                for s in 0..sides {
                    let a = first + pair[0] as u32 * ring + s;
                    let d = first + pair[1] as u32 * ring + s;
                    indices.extend_from_slice(&[a, a + 1, d + 1, a, d + 1, d]);
                }
            }
            copied = walls;

            for &k in &kept {
                // Twice the error across is the least that still has an inside once a
                // vertex has gone from a ring.
                if held[k] || path[k].1 < error * 2.0 {
                    let from = (first + ring * k as u32) as usize;
                    locks[from..from + ring as usize].fill(true);
                }
            }
            if path[last].1 < error * 2.0 {
                locks[(first + ring * path.len() as u32) as usize] = true;
            }
        }
        indices.extend_from_slice(&self.indices[copied..]);
        self.indices = indices;
    }

    /// How many vertices the graphics card has to work out per triangle, with a cache
    /// of 16 vertices: 3 is the worst, about 0.5 the best a closed mesh can reach.
    pub fn cache_misses_per_triangle(&self) -> f32 {
        if self.indices.is_empty() {
            return 0.0;
        }
        meshopt::analyze_vertex_cache(&self.indices, self.positions.len(), 16, 0, 0).acmr
    }

    /// Adds a vertex and returns its number. A mesh that discards what is built into it
    /// (a muted builder's, see `Builder::mute`) adds nothing and returns 0, which is no
    /// vertex: don't look it up.
    pub fn vertex(&mut self, pos: Vec3, normal: Vec3, uv: Vec2, wind: Wind) -> u32 {
        if self.discards {
            return 0;
        }
        let index = self.positions.len() as u32;
        self.positions.push(pos.to_array());
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        self.uvs.push(uv.to_array());
        self.wind.push([
            0.0,
            wind.sway.clamp(0.0, 1.0),
            wind.flutter.clamp(0.0, 1.0),
            wind.phase.rem_euclid(1.0),
        ]);
        self.limb.push(wind.limb.0);
        index
    }

    /// The `[xx, yy, zz]` of every vertex's [`Limb`].
    pub fn limb_diagonal(&self) -> Vec<[f32; 3]> {
        self.limb.iter().map(|l| [l[0], l[1], l[2]]).collect()
    }

    /// The `[xy, xz, yz]` of every vertex's [`Limb`].
    pub fn limb_across(&self) -> Vec<[f32; 3]> {
        self.limb.iter().map(|l| [l[3], l[4], l[5]]).collect()
    }

    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        if self.discards {
            return;
        }
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Two triangles for the quad `a b c d` (counter-clockwise).
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        if self.discards {
            return;
        }
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Sets the whole-plant bend weight of every vertex from its height. The base of a
    /// leaf that was grown for a lower level of detail takes the height of the point it
    /// is fixed at: it is wide, and its corners would otherwise lean ahead of or behind
    /// the twig that holds it.
    pub fn bake_bend(&mut self, plant_height: f32) {
        let h = plant_height.max(1e-4);
        for (p, w) in self.positions.iter().zip(self.wind.iter_mut()) {
            w[0] = (p[1] / h).clamp(0.0, 1.0);
        }
        for &(vertex, y) in &self.pinned {
            self.wind[vertex as usize][0] = (y / h).clamp(0.0, 1.0);
        }
    }

    /// Smallest and largest corner of the bounding box.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut it = self.positions.iter().map(|p| Vec3::from_array(*p));
        let first = it.next()?;
        Some(it.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
    }

    /// A tube along `path`, `sides` faces around. `uv_repeat.x` is how many times the
    /// texture wraps around, `uv_repeat.y` how many times per metre of length. A tube
    /// that ends thin is closed with a point.
    pub fn tube(
        &mut self,
        path: &[TubePoint],
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
        v_start: f32,
    ) {
        if self.discards {
            return;
        }
        self.tube_rough(path, &[], sides, uv_repeat, phase, v_start);
    }

    /// A tube that starts at the ground and goes on `sink` metres straight down into it,
    /// as thick as at its foot. The texture above the ground is where it would be without
    /// the sunk part, and the sunk part adds nothing to the volume. With `sink` 0 this is
    /// [`tube_rough`](Self::tube_rough).
    #[allow(clippy::too_many_arguments)]
    pub fn tube_sunk(
        &mut self,
        path: &[TubePoint],
        rough: &[f32],
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
        v_start: f32,
        sink: f32,
    ) {
        if self.discards {
            return;
        }
        if sink <= 0.0 || path.len() < 2 {
            return self.tube_rough(path, rough, sides, uv_repeat, phase, v_start);
        }
        let foot = path[0];
        let sunk: Vec<TubePoint> = std::iter::once(TubePoint {
            pos: foot.pos - Vec3::Y * sink,
            ..foot
        })
        .chain(path.iter().copied())
        .collect();
        let bumps: Vec<f32> = rough.first().into_iter().chain(rough).copied().collect();
        self.tube_rough(
            &sunk,
            &bumps,
            sides,
            uv_repeat,
            phase,
            v_start - sink * uv_repeat.y,
        );
        self.volume -= std::f32::consts::PI * foot.radius * foot.radius * sink;
        // Levels of detail keep the ring at the ground, as they keep a tube's first.
        self.anchors.push(Anchor {
            pos: foot.pos,
            thick: true,
        });
    }

    /// A tube with an uneven surface: `rough[i]` is how far, in metres, the ridges and
    /// furrows of thick bark stand out at `path[i]`.
    pub fn tube_rough(
        &mut self,
        path: &[TubePoint],
        rough: &[f32],
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
        v_start: f32,
    ) {
        self.tube_built(path, rough, sides, uv_repeat, phase, v_start, false);
    }

    /// A thin twig along `path`, drawn to a point at its last joint: one triangle a side
    /// takes the place of the last ring and of the face that closes a tube. For wood so
    /// thin at its end that nobody can tell the point from the ring.
    pub fn twig(
        &mut self,
        path: &[TubePoint],
        rough: &[f32],
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
        v_start: f32,
    ) {
        self.tube_built(path, rough, sides, uv_repeat, phase, v_start, true);
    }

    /// A tube, or with `pointed` one whose last joint is a point in place of a ring.
    #[allow(clippy::too_many_arguments)]
    fn tube_built(
        &mut self,
        path: &[TubePoint],
        rough: &[f32],
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
        v_start: f32,
        pointed: bool,
    ) {
        if self.discards {
            return;
        }
        if path.len() < 2 {
            return;
        }
        // The rings that are drawn: all of them, or all but the last.
        let rings = path.len() - usize::from(pointed);
        for (i, pair) in path.windows(2).enumerate() {
            let (a, mut b) = (pair[0], pair[1]);
            if pointed && i + 2 == path.len() {
                b.radius = 0.0;
            }
            self.volume += std::f32::consts::FRAC_PI_3
                * (b.pos - a.pos).length()
                * (a.radius * a.radius + a.radius * b.radius + b.radius * b.radius);
        }
        // Twigs and fruits start inside the tube they sit on, and a tube with few
        // sides is a good deal thinner between its edges: thick ones keep four.
        let sides = self.thinning.scaled(sides.max(3), 4);
        let first = self.positions.len() as u32;
        let ring = sides + 1;
        for pos in [path[0].pos, path[path.len() - 1].pos] {
            self.anchors.push(Anchor { pos, thick: true });
        }
        self.tubes.push(Tube {
            first,
            ring,
            index: self.indices.len(),
            path: path[..rings]
                .iter()
                .enumerate()
                .map(|(i, p)| (p.pos, p.radius + rough.get(i).copied().unwrap_or(0.0)))
                .collect(),
        });

        // Parallel transport of the frame keeps the tube from twisting.
        let tangent_at = |i: usize| -> Vec3 {
            let a = path[i.saturating_sub(1)].pos;
            let b = path[(i + 1).min(path.len() - 1)].pos;
            (b - a).normalize_or(Vec3::Y)
        };
        let mut tangent = tangent_at(0);
        let mut side = perpendicular(tangent);
        let mut v = v_start;
        for (i, point) in path.iter().enumerate() {
            let t = tangent_at(i);
            side = (Quat::from_rotation_arc(tangent, t) * side).normalize_or(perpendicular(t));
            tangent = t;
            let up = tangent.cross(side);
            if i > 0 {
                v += (point.pos - path[i - 1].pos).length() * uv_repeat.y;
            }
            if i >= rings {
                break;
            }
            for s in 0..ring {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                let normal = side * a.cos() + up * a.sin();
                // Ridges run up the tube, wandering a little from ring to ring.
                let ridge = match rough.get(i) {
                    Some(&depth) if depth > 0.0 => {
                        depth
                            * (0.7 * hash_signed(0, s % sides)
                                + 0.3 * hash_signed(i as u32 + 1, s % sides))
                    }
                    _ => 0.0,
                };
                self.vertex(
                    point.pos + normal * (point.radius + ridge),
                    normal,
                    Vec2::new(s as f32 / sides as f32 * uv_repeat.x, v),
                    Wind::new(point.sway, 0.0, phase).with_limb(point.limb),
                );
            }
        }
        for i in 0..rings as u32 - 1 {
            for s in 0..sides {
                let a = first + i * ring + s;
                let b = a + 1;
                let c = a + ring + 1;
                let d = a + ring;
                self.quad(a, b, c, d);
            }
        }
        // Close the end.
        let last = path[path.len() - 1];
        let beyond = if pointed { 0.0 } else { last.radius };
        let tip = self.vertex(
            last.pos + tangent * beyond * 0.5,
            tangent,
            Vec2::new(uv_repeat.x * 0.5, v + beyond * uv_repeat.y),
            Wind::new(last.sway, 0.0, phase).with_limb(last.limb),
        );
        let base = first + (rings as u32 - 1) * ring;
        for s in 0..sides {
            self.triangle(base + s, base + s + 1, tip);
        }
    }

    /// A twig at its cheapest: a ring of `sides` corners at `foot` drawn to a point at
    /// `tip`, one triangle a side. Its wood is counted; it is no limb of the plant.
    pub fn spike(
        &mut self,
        foot: TubePoint,
        tip: TubePoint,
        sides: u32,
        uv_repeat: Vec2,
        phase: f32,
    ) {
        if self.discards {
            return;
        }
        let along = tip.pos - foot.pos;
        let length = along.length();
        if length <= 0.0 {
            return;
        }
        self.volume += std::f32::consts::FRAC_PI_3 * length * foot.radius * foot.radius;
        // Levels of detail keep what it stands on and what it carries where they are.
        for pos in [foot.pos, tip.pos] {
            self.anchors.push(Anchor { pos, thick: true });
        }
        let tangent = along / length;
        let side = perpendicular(tangent);
        let up = tangent.cross(side);
        let sides = sides.max(3);
        let first = self.positions.len() as u32;
        for s in 0..=sides {
            let a = s as f32 / sides as f32 * std::f32::consts::TAU;
            let normal = side * a.cos() + up * a.sin();
            self.vertex(
                foot.pos + normal * foot.radius,
                normal,
                Vec2::new(s as f32 / sides as f32 * uv_repeat.x, 0.0),
                Wind::new(foot.sway, 0.0, phase).with_limb(foot.limb),
            );
        }
        let point = self.vertex(
            tip.pos,
            tangent,
            Vec2::new(uv_repeat.x * 0.5, length * uv_repeat.y),
            Wind::new(tip.sway, 0.0, phase).with_limb(tip.limb),
        );
        for s in 0..sides {
            self.triangle(first + s, first + s + 1, point);
        }
        self.spikes.push((first..point + 1, foot.radius));
    }

    /// A ribbon through `points`; `u` runs from `u_range.0` on the left edge to
    /// `u_range.1` on the right.
    pub fn strip(&mut self, points: &[StripPoint], u_range: (f32, f32)) {
        if self.discards {
            return;
        }
        if points.len() < 2 {
            return;
        }
        let first = self.positions.len() as u32;
        for p in points {
            self.vertex(p.pos - p.side, p.normal, Vec2::new(u_range.0, p.v), p.wind);
            self.vertex(p.pos + p.side, p.normal, Vec2::new(u_range.1, p.v), p.wind);
        }
        for i in 0..points.len() as u32 - 1 {
            let a = first + i * 2;
            self.quad(a, a + 1, a + 3, a + 2);
        }
    }

    /// A leaf, petal or frond: a textured strip that starts at `base`, grows along `dir`
    /// facing `normal`, and curls by `bend` radians over its length (positive curls towards
    /// `normal`; a leaf that faces up droops with a negative bend). `fold` lifts the edges into a
    /// V. The image's bottom centre is the leaf's base.
    ///
    /// Returns the length it is built at and in how many stretches, for what sits on it:
    /// a level of detail grows and straightens the leaves it keeps. `None` for one that
    /// it leaves out. A mesh that discards what is built into it answers as a full plant's
    /// would: the weight of what sits on the leaf is reckoned from it.
    pub fn leaf(&mut self, leaf: &Leaf) -> Option<(f32, u32)> {
        if self.discards {
            return Some((leaf.length, leaf.segments.max(1)));
        }
        if !self.thinning.next() {
            return None;
        }
        let thinning = self.thinning;
        let grown = thinning.grow_length > 1.0 || thinning.grow_width > 1.0;
        let room = (thinning.longest / leaf.length).max(1.0);
        let leaf = &Leaf {
            length: leaf.length * thinning.grow_length.min(room),
            width: leaf.width * thinning.grow_width.min(room),
            segments: thinning.scaled(self.form.segments(leaf.segments.max(1)), 1),
            ..*leaf
        };
        if !self.form.is_plain() {
            self.sheet(leaf, grown);
            return Some((leaf.length, leaf.segments));
        }
        let made = self.leaf_card(leaf, grown);
        if leaf.crest > 0.0 {
            self.crests(leaf);
        }
        Some(made)
    }

    /// Counts a leaf that is not built, as [`leaf`](Self::leaf) counts one it builds:
    /// a level of detail then keeps the same ones of the leaves that follow.
    pub fn pass_leaf(&mut self) {
        if !self.discards {
            self.thinning.next();
        }
    }

    /// The crests of a [`Leaf`]: on each shoot of its picture a card on edge, which
    /// shows the needles that lie to both sides of that shoot, standing.
    fn crests(&mut self, leaf: &Leaf) {
        let dir = leaf.dir.normalize_or(Vec3::Y);
        let normal = (leaf.normal - dir * leaf.normal.dot(dir)).normalize_or(perpendicular(dir));
        let across = dir.cross(normal).normalize();
        // A bent card turns a little more at each of its stretches; the crests stand
        // on the straight line from its foot to its tip.
        let segments = leaf.segments.max(1);
        let tip: Vec3 = (1..=segments)
            .map(|i| Quat::from_axis_angle(across, leaf.bend * i as f32 / segments as f32) * dir)
            .sum();
        let chord = tip / segments as f32;
        let (dir, length) = (chord.normalize_or(dir), leaf.length * chord.length());
        let up = across.cross(dir).normalize_or(normal);
        let (u, v) = (leaf.u_range, leaf.v_range);
        let (wide, long) = (u.1 - u.0, v.1 - v.0);
        // A card that shows a part of its picture has a part of its shoots: the one
        // the others stand by may be missing, so it bears none.
        if (u, v) != ((0.0, 1.0), (1.0, 0.0)) {
            return;
        }
        let tip_limb = leaf.wind.limb.and(dir, leaf.sway_gain);
        for crest in leaf.crests {
            // A side shoot's crest starts a needle's reach before its shoot does, on
            // the far side of the shoot it leaves: the two cross, and hold together.
            let back = (crest.to - crest.from).normalize_or_zero() * crest.reach;
            let starts = if crest.from.y >= 1.0 - 1e-4 {
                crest.from
            } else {
                crest.from - Vec2::new(back.x * leaf.length / leaf.width.max(1e-6), back.y)
            };
            // Where the two ends of the shoot lie on the card, and how far along it.
            let ends = [starts, crest.to].map(|uv| {
                let (s, t) = ((uv.x - (u.0 + u.1) * 0.5) / wide, (uv.y - v.0) / long);
                (
                    leaf.base + dir * length * t + across * leaf.width * s,
                    t,
                    uv,
                )
            });
            if ends.iter().any(|&(_, t, _)| !(-0.01..=1.01).contains(&t)) {
                continue;
            }
            let along = (ends[1].0 - ends[0].0).normalize_or(dir);
            let facing = along.cross(up).normalize_or(across);
            let reach = crest.reach * leaf.length;
            // The same reach on the picture, to the side the crest faces.
            let aside = Vec2::new(
                facing.dot(across) * reach / leaf.width.max(1e-6) * wide,
                facing.dot(dir) * reach / length.max(1e-6) * long,
            );
            let first = self.positions.len() as u32;
            for (pos, t, uv) in ends {
                let shaded = match leaf.puff {
                    Some((centre, amount)) => {
                        let out = (pos - centre).normalize_or(facing);
                        facing.lerp(out, amount).normalize_or(facing)
                    }
                    None => facing,
                };
                let t = t.clamp(0.0, 1.0);
                // The crests sway as the card does where they stand, and do not
                // flutter. Flutter moves each vertex in a rhythm of its own, by more
                // than a crest is high: a crest that fluttered, or that stood only
                // on the fluttering card, came off it in a wind. They hold to one
                // another, and the leading shoot's holds to the foot of the card,
                // which does not flutter either.
                let wind = Wind::new(leaf.wind.sway + leaf.sway_gain * t, 0.0, leaf.wind.phase)
                    .with_limb(leaf.wind.limb.lerp(tip_limb, t));
                for side in [-1.0f32, 1.0] {
                    self.vertex(
                        pos + up * reach * leaf.crest * side,
                        shaded,
                        uv + aside * side,
                        wind,
                    );
                }
            }
            // Two triangles that are not a strip's quad (`a, a + 1, a + 3, a, a + 3,
            // a + 2`): snow finds the cards to lie on by that, and none lies on a
            // crest.
            self.triangle(first, first + 1, first + 3);
            self.triangle(first + 3, first + 2, first);
        }
    }

    /// The card of a [`Leaf`] that its level of detail keeps, at the size it has there.
    fn leaf_card(&mut self, leaf: &Leaf, grown: bool) -> (f32, u32) {
        let dir = leaf.dir.normalize_or(Vec3::Y);
        let mut normal =
            (leaf.normal - dir * leaf.normal.dot(dir)).normalize_or(perpendicular(dir));
        let across = dir.cross(normal).normalize();
        let segments = leaf.segments.max(1);
        let step = leaf.length / segments as f32;
        let turn = Quat::from_axis_angle(across, leaf.bend / segments as f32);
        self.anchors.push(Anchor {
            pos: leaf.base,
            thick: false,
        });
        let mut d = dir;
        let mut pos = leaf.base;
        let mut points = std::mem::take(&mut self.strip_points);
        points.clear();
        let mut limb = leaf.wind.limb;
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            let width = leaf.width * 0.5 * leaf.taper.map_or(1.0, |f| f(t));
            let shaded = match leaf.puff {
                Some((centre, amount)) => {
                    let out = (pos - centre).normalize_or(normal);
                    normal.lerp(out, amount).normalize_or(normal)
                }
                None => normal,
            };
            points.push(StripPoint {
                pos,
                side: across * width,
                normal: shaded,
                v: leaf.v_range.0 + (leaf.v_range.1 - leaf.v_range.0) * t,
                wind: Wind::new(
                    leaf.wind.sway + leaf.sway_gain * t,
                    leaf.wind.flutter * t,
                    leaf.wind.phase,
                )
                .with_limb(limb),
            });
            d = turn * d;
            normal = turn * normal;
            if let Some(floor) = leaf.floor
                && d.y < 0.0
                && pos.y + d.y * step < floor
            {
                let flat =
                    Vec3::new(d.x, ((floor - pos.y) / step).clamp(d.y, 0.0), d.z).normalize_or(d);
                normal = Quat::from_rotation_arc(d, flat) * normal;
                d = flat;
            }
            limb = limb.and(d, leaf.sway_gain / segments as f32);
            pos += d * step;
        }
        if leaf.fold > 0.0 && points.len() >= 2 {
            // A folded leaf is two strips sharing the midrib.
            // The left half's points follow the midrib's, then the right half's.
            let lift = leaf.fold;
            let count = points.len();
            for k in 0..count {
                let p = points[k];
                let n = p.normal;
                points.push(StripPoint {
                    pos: p.pos - p.side * 0.5 + n * p.side.length() * lift * 0.5,
                    side: p.side * 0.5 - n * p.side.length() * lift * 0.5,
                    normal: (n - p.side.normalize_or_zero() * lift).normalize_or(n),
                    ..p
                });
            }
            for k in 0..count {
                let p = points[k];
                let n = p.normal;
                points.push(StripPoint {
                    pos: p.pos + p.side * 0.5 + n * p.side.length() * lift * 0.5,
                    side: p.side * 0.5 + n * p.side.length() * lift * 0.5,
                    normal: (n + p.side.normalize_or_zero() * lift).normalize_or(n),
                    ..p
                });
            }
            let mid = (leaf.u_range.0 + leaf.u_range.1) * 0.5;
            let first = self.positions.len() as u32;
            self.strip(&points[count..2 * count], (leaf.u_range.0, mid));
            let second = self.positions.len() as u32;
            self.strip(&points[2 * count..], (mid, leaf.u_range.1));
            if grown {
                self.pinned
                    .extend([first, first + 1, second, second + 1].map(|v| (v, leaf.base.y)));
            }
        } else {
            let first = self.positions.len() as u32;
            self.strip(&points, leaf.u_range);
            if grown {
                self.pinned
                    .extend([first, first + 1].map(|v| (v, leaf.base.y)));
            }
        }
        self.strip_points = points;
        (leaf.length, segments)
    }

    /// A leaf in relief on a stalk of its own (see [`crate::relief`]). The stalk runs from
    /// `from` on the twig to the joint of the blade and has `sides` faces, or is one
    /// triangle with fewer than 3. It takes its colour from the midline of the leaf's
    /// picture between the two heights in `paint`, see
    /// [`crate::texture::LeafShape::stalk_paint`]. Its foot moves with the twig, in the
    /// wind `held`. With no `sides` the blade sits on the twig itself, at its joint.
    ///
    /// A level of detail that keeps fewer leaves grows those it keeps. Returns whether this
    /// one is built.
    pub fn blade(
        &mut self,
        blade: &ReliefLeaf,
        (from, held): (Vec3, Wind),
        paint: (f32, f32),
        sides: u32,
    ) -> bool {
        if self.discards || !self.thinning.next() {
            return false;
        }
        let room = (self.thinning.longest / blade.length).max(1.0);
        let blade = &ReliefLeaf {
            length: blade.length * self.thinning.grow_length.min(room),
            ..*blade
        };
        let relief = blade.relief;
        let mut heights = relief.heights(blade.pose);
        if sides == 0 {
            // A flat card lies off its joint, where a stalk would end. Without one the
            // blade itself has to reach the twig.
            let off = relief.height(&heights, Vec2::ZERO);
            heights.iter_mut().for_each(|h| *h -= off);
        }
        let (dir, normal) = (blade.dir, blade.normal);
        let across = dir.cross(normal).normalize_or(perpendicular(dir));
        let place = |at: Vec2, height: f32| {
            let pos = blade.joint + (across * at.x + dir * at.y + normal * height) * blade.length;
            pos.with_y(pos.y.max(blade.floor))
        };
        let points: Vec<(Vec2, Vec3)> = relief
            .points()
            .zip(heights)
            .map(|(at, height)| (at, place(at, height)))
            .collect();
        // Light runs smoothly over a ridge and breaks at a vein: a point on one has a
        // vertex for each part of the blade that meets there.
        let mut corners: Vec<(usize, usize, Vec3)> = Vec::with_capacity(2 * points.len());
        let first = self.positions.len() as u32;
        for (face, part) in relief.faces() {
            let [a, b, c] = face.map(|k| points[k].1);
            let n = (b - a).cross(c - a);
            for k in face {
                let known = corners.iter().position(|c| (c.0, c.1) == (k, part));
                let i = known.unwrap_or_else(|| {
                    corners.push((k, part, Vec3::ZERO));
                    corners.len() - 1
                });
                corners[i].2 += n;
                self.indices.push(first + i as u32);
            }
        }
        for (k, _, own) in corners {
            let (at, pos) = points[k];
            // Light goes through a blade, so a fold is softer to the eye than it is, and a
            // face turned from the sky isn't black.
            let own = own.normalize_or(normal).lerp(normal, 0.18) + Vec3::Y * 0.25;
            let shaded = blade.puff.map_or(own, |(centre, amount)| {
                let out = (pos - centre).normalize_or(own);
                own.lerp(out, amount).normalize_or(own)
            });
            // A blade turns about its joint: the lobes behind it swing the other way. A flat
            // card has no point there and moves as the joint does all over.
            let (far, turn) = if relief.is_flat() {
                (0.0, 0.0)
            } else {
                let out = (at.length() - relief.hub).max(0.0);
                ((out / 0.75).min(1.0), at.y)
            };
            let gain = (blade.sway_gain * turn).max(-blade.wind.sway);
            let wind = Wind::new(
                blade.wind.sway + gain,
                blade.wind.flutter * far,
                blade.wind.phase,
            )
            .with_limb(blade.wind.limb.and(dir * at.y * blade.length, gain));
            self.vertex(pos, shaded, relief.uv(at), wind);
        }

        // It stays on its twig: only the blade flutters.
        let still = |wind: Wind| Wind {
            flutter: 0.0,
            ..wind
        };
        self.anchors.push(Anchor {
            pos: from,
            thick: false,
        });
        if sides == 0 {
            return true;
        }
        let joint = place(Vec2::ZERO, relief.height(&heights, Vec2::ZERO));
        let along = (joint - from).normalize_or(Vec3::Y);
        let x = along.cross(Vec3::Y).normalize_or(perpendicular(along));
        let y = x.cross(along);
        let radius = blade.length * STALK_RADIUS;
        let ring = if sides < 3 { 2 } else { sides };
        // A blade that begins at the end of its stalk is as wide there as the stalk.
        let pointed = sides < 3 || relief.joint <= 0.0;
        let start = self.positions.len() as u32;
        for (pos, v, wind) in [
            (from, paint.0, still(held)),
            (joint, paint.1, still(blade.wind)),
        ] {
            let ring = if pointed && pos == joint { 1 } else { ring };
            for k in 0..ring {
                let (normal, side) = if ring == 1 {
                    (y, Vec3::ZERO)
                } else if sides < 3 {
                    (y, x * (k as f32 * 2.0 - 1.0))
                } else {
                    let a = (k as f32 / ring as f32 + 0.25) * std::f32::consts::TAU;
                    let out = x * a.cos() + y * a.sin();
                    // As thin as it is, light goes round it and through it.
                    ((out + Vec3::Y * 1.6).normalize_or(out), out)
                };
                self.vertex(pos + side * radius, normal, Vec2::new(0.5, v), wind);
            }
        }
        if sides < 3 {
            self.indices.extend([start, start + 1, start + 2]);
        }
        for k in 0..if sides < 3 { 0 } else { ring } {
            let next = (k + 1) % ring;
            if pointed {
                let end = start + ring;
                self.indices.extend([start + next, start + k, end]);
                continue;
            }
            // Outwards: a face from behind is drawn as the underside of a leaf.
            self.quad(
                start + next,
                start + k,
                start + ring + k,
                start + ring + next,
            );
        }
        true
    }

    /// A leaf as [`MeshData::leaf`] builds it, shaped by `self.form`: a sheet several
    /// strips wide that can twist, roll up at the tip and wave along its edges. `leaf`
    /// is already at this level's size and segments.
    fn sheet(&mut self, leaf: &Leaf, grown: bool) {
        use std::f32::consts::TAU;
        let form = self.form;
        let dir = leaf.dir.normalize_or(Vec3::Y);
        let mut normal =
            (leaf.normal - dir * leaf.normal.dot(dir)).normalize_or(perpendicular(dir));
        let across = dir.cross(normal).normalize();
        let segments = leaf.segments.max(2);
        let strips = {
            let wanted = form.strips();
            (self.thinning.scaled(wanted, 2) / 2 * 2).max(2)
        };
        let step = leaf.length / segments as f32;
        // The roll is a curl of its own, all of it in the last stretch of the leaf.
        let rolled = |t: f32| {
            let k = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
            k * k * (3.0 - 2.0 * k)
        };
        let weights: Vec<f32> = (0..segments)
            .map(|i| rolled((i as f32 + 0.5) / segments as f32))
            .collect();
        let whole: f32 = weights.iter().sum::<f32>().max(1e-6);
        self.anchors.push(Anchor {
            pos: leaf.base,
            thick: false,
        });
        let columns = strips + 1;
        let mut d = dir;
        let mut pos = leaf.base;
        let mut limb = leaf.wind.limb;
        // Position, the facing of its row, texture coordinate and wind of every vertex,
        // row by row.
        let mut grid: Vec<(Vec3, Vec3, Vec2, Wind)> =
            Vec::with_capacity((columns * (segments + 1)) as usize);
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            let half = leaf.width * 0.5 * leaf.taper.map_or(1.0, |f| f(t));
            let (sin, cos) = (form.twist * t).sin_cos();
            let side = across * cos + normal * sin;
            let face = normal * cos - across * sin;
            let shaded = match leaf.puff {
                Some((centre, amount)) => {
                    let out = (pos - centre).normalize_or(face);
                    face.lerp(out, amount).normalize_or(face)
                }
                None => face,
            };
            let wind = Wind::new(
                leaf.wind.sway + leaf.sway_gain * t,
                leaf.wind.flutter * t,
                leaf.wind.phase,
            )
            .with_limb(limb);
            // Waves start a little way up the leaf: its foot stays where it is fixed.
            let ramp = (t / 0.15).clamp(0.0, 1.0);
            for j in 0..columns {
                let x = j as f32 / strips as f32 * 2.0 - 1.0;
                let out = x.abs();
                let wave = form.wave
                    * out.powf(1.5)
                    * ramp
                    * (TAU * form.waves * t + if x < 0.0 { 1.9 } else { 0.0 }).sin();
                let lift = (leaf.fold * out + wave) * half;
                let u =
                    leaf.u_range.0 + (leaf.u_range.1 - leaf.u_range.0) * j as f32 / strips as f32;
                grid.push((
                    pos + side * (half * x) + face * lift,
                    shaded,
                    Vec2::new(u, leaf.v_range.0 + (leaf.v_range.1 - leaf.v_range.0) * t),
                    wind,
                ));
            }
            if i == segments {
                break;
            }
            let turn = Quat::from_axis_angle(
                across,
                leaf.bend / segments as f32 + form.roll * weights[i as usize] / whole,
            );
            d = turn * d;
            normal = turn * normal;
            if let Some(floor) = leaf.floor
                && d.y < 0.0
                && pos.y + d.y * step < floor
            {
                let flat =
                    Vec3::new(d.x, ((floor - pos.y) / step).clamp(d.y, 0.0), d.z).normalize_or(d);
                normal = Quat::from_rotation_arc(d, flat) * normal;
                d = flat;
            }
            limb = limb.and(d, leaf.sway_gain / segments as f32);
            pos += d * step;
        }
        let at = |i: u32, j: u32| grid[(i * columns + j) as usize].0;
        let first = self.positions.len() as u32;
        for i in 0..=segments {
            for j in 0..columns {
                let (pos, facing, uv, wind) = grid[(i * columns + j) as usize];
                // The surface's own normal, from its neighbours, so that light shows
                // the waves and the roll.
                let along = at((i + 1).min(segments), j) - at(i.saturating_sub(1), j);
                let over = at(i, (j + 1).min(strips)) - at(i, j.saturating_sub(1));
                let surface = over.cross(along).normalize_or(facing);
                let normal = match leaf.puff {
                    Some((_, amount)) => surface.lerp(facing, amount).normalize_or(surface),
                    None => surface,
                };
                self.vertex(pos, normal, uv, wind);
            }
        }
        for i in 0..segments {
            for j in 0..strips {
                let a = first + i * columns + j;
                self.quad(a, a + 1, a + columns + 1, a + columns);
            }
        }
        if grown {
            self.pinned
                .extend((0..columns).map(|j| (first + j, leaf.base.y)));
        }
    }

    /// A square card, `size` wide, folded along a diagonal: two triangles that show a round
    /// bunch of flowers from every side but straight along the fold. The fold runs `along`
    /// from the wood at `anchor`, which it goes through, and the middle of the card lies
    /// `seat` widths off it. The two halves bend `fold` radians back from `normal` each.
    /// `quarter` turns the picture on the card by quarters of a turn. A level of detail
    /// leaves some of these cards out and grows the others. `puff` bends the shading as
    /// [`Leaf::puff`] does a leaf's.
    #[allow(clippy::too_many_arguments)]
    pub fn bunch_card(
        &mut self,
        anchor: Vec3,
        along: Vec3,
        normal: Vec3,
        (size, seat, fold): (f32, f32, f32),
        quarter: u32,
        wind: Wind,
        (middle, amount): (Vec3, f32),
    ) {
        if self.discards || !self.thinning.next() {
            return;
        }
        // It grows about the wood it sits on, which stays in its fold.
        let size = size * self.thinning.grow_length;
        let u = along.normalize_or(Vec3::Y);
        let n = (normal - u * normal.dot(u)).normalize_or(perpendicular(u));
        let side = u.cross(n);
        let centre = anchor + u * size * seat;
        let half = size * std::f32::consts::FRAC_1_SQRT_2;
        let (sin, cos) = fold.sin_cos();
        self.anchors.push(Anchor {
            pos: anchor,
            thick: false,
        });
        let first = self.positions.len() as u32;
        let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        for (i, (off, own)) in [
            (u, n),
            (side * cos - n * sin, n * cos + side * sin),
            (-u, n),
            (-side * cos - n * sin, n * cos - side * sin),
        ]
        .into_iter()
        .enumerate()
        {
            let pos = centre + off * half;
            let facing = (pos - middle).normalize_or(own);
            let normal = own.lerp(facing, amount).normalize_or(own);
            let (x, y) = uvs[(i + quarter as usize) % 4];
            self.vertex(pos, normal, Vec2::new(x, y), wind);
        }
        self.triangle(first, first + 2, first + 1);
        self.triangle(first, first + 3, first + 2);
    }

    /// A square card bent into a low roof: its corners lie `size` apart around `centre`
    /// and its middle stands `rise` over them along `normal`. Four triangles that show a
    /// domed flower head from the side as well as from above. A level of detail builds
    /// every one it is asked for: the caller leaves out those whose leaf is not there.
    #[allow(clippy::too_many_arguments)]
    pub fn domed_card(
        &mut self,
        anchor: Vec3,
        centre: Vec3,
        normal: Vec3,
        size: f32,
        rise: f32,
        spin: f32,
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        let grow = self.thinning.grow_length;
        let (size, rise) = (size * grow, rise * grow);
        let n = normal.normalize_or(Vec3::Y);
        let x = Quat::from_axis_angle(n, spin) * perpendicular(n);
        let y = n.cross(x);
        let h = size * 0.5;
        self.anchors.push(Anchor {
            pos: anchor,
            thick: false,
        });
        let first = self.positions.len() as u32;
        for (cx, cy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let out = x * cx + y * cy;
            self.vertex(
                centre + out * h,
                (n + out * 0.35).normalize(),
                Vec2::new(cx * 0.5 + 0.5, 0.5 - cy * 0.5),
                wind,
            );
        }
        self.vertex(centre + n * rise, n, Vec2::splat(0.5), wind);
        for i in 0..4 {
            self.triangle(first + 4, first + i, first + (i + 1) % 4);
        }
    }

    /// A card `width` wide that hangs `length` from its fixed point `anchor` along
    /// `down`: `sides` of them, crossed, two triangles each, so that a string of berries
    /// shows from all round. A level of detail builds every one it is asked for, as with
    /// [`MeshData::domed_card`].
    #[allow(clippy::too_many_arguments)]
    pub fn hung_card(
        &mut self,
        anchor: Vec3,
        down: Vec3,
        (width, length): (f32, f32),
        spin: f32,
        sides: u32,
        wind: Wind,
    ) {
        self.crossed_card(anchor, (down, -0.6), (width, length), spin, sides, wind);
    }

    /// [`MeshData::hung_card`] for what stands on its stalk: a panicle that rises
    /// `up` from `anchor`, the top edge of its picture at its foot, lit from above.
    pub fn stood_card(
        &mut self,
        anchor: Vec3,
        up: Vec3,
        (width, length): (f32, f32),
        spin: f32,
        sides: u32,
        wind: Wind,
    ) {
        self.crossed_card(anchor, (up, 0.6), (width, length), spin, sides, wind);
    }

    /// `sides` cards that cross along the line from `anchor` towards `down`, their
    /// normals leaning `lean` along that line.
    fn crossed_card(
        &mut self,
        anchor: Vec3,
        (down, lean): (Vec3, f32),
        (width, length): (f32, f32),
        spin: f32,
        sides: u32,
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        let grow = self.thinning.grow_length;
        let (half, length) = (width * grow * 0.5, length * grow);
        let down = down.normalize_or(-Vec3::Y);
        self.anchors.push(Anchor {
            pos: anchor,
            thick: false,
        });
        for side in 0..sides {
            let turn = spin + side as f32 * std::f32::consts::PI / sides as f32;
            let x = Quat::from_axis_angle(down, turn) * perpendicular(down);
            // Lit as a bunch of balls is: more from above than a flat card that stands.
            let n = (x.cross(down) + down * lean).normalize();
            let first = self.positions.len() as u32;
            for (cx, v) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
                self.vertex(
                    anchor + x * cx * half + down * v * length,
                    n,
                    Vec2::new(cx * 0.5 + 0.5, v),
                    wind,
                );
            }
            self.quad(first, first + 3, first + 2, first + 1);
        }
    }

    /// A flat square card centred on `centre`, facing `normal`.
    ///
    /// `anchor` is the point of the card that is fixed to the plant (it has to lie on
    /// the card): the corners flutter, the anchor only moves with what it sits on.
    pub fn card(
        &mut self,
        anchor: Vec3,
        centre: Vec3,
        normal: Vec3,
        size: f32,
        spin: f32,
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        if !self.thinning.next() {
            return;
        }
        // A bigger card grows away from the point it is fixed at.
        let grow = self.thinning.grow_length;
        let (centre, size) = (anchor + (centre - anchor) * grow, size * grow);
        let n = normal.normalize_or(Vec3::Y);
        let x = Quat::from_axis_angle(n, spin) * perpendicular(n);
        let y = n.cross(x);
        let h = size * 0.5;
        self.anchors.push(Anchor {
            pos: anchor,
            thick: false,
        });
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let first = self.positions.len() as u32;
        for (cx, cy) in corners {
            self.vertex(
                centre + x * cx * h + y * cy * h,
                n,
                Vec2::new(cx * 0.5 + 0.5, 0.5 - cy * 0.5),
                wind,
            );
        }
        let offset = anchor - centre;
        let (ax, ay) = (
            (offset.dot(x) / h).clamp(-0.9, 0.9),
            (offset.dot(y) / h).clamp(-0.9, 0.9),
        );
        self.vertex(
            anchor,
            n,
            Vec2::new(ax * 0.5 + 0.5, 0.5 - ay * 0.5),
            Wind {
                flutter: 0.0,
                ..wind
            },
        );
        for i in 0..4 {
            self.triangle(first + 4, first + i, first + (i + 1) % 4);
        }
    }

    /// An ellipsoid with radii `radii`, its long axis along `axis`.
    pub fn ellipsoid(
        &mut self,
        centre: Vec3,
        radii: Vec3,
        axis: Vec3,
        rings: u32,
        sectors: u32,
        wind: Wind,
    ) {
        self.ellipsoid_in(centre, radii, axis, rings, sectors, (0.0, 1.0), wind);
    }

    /// [`MeshData::ellipsoid`] round which only the part `u_range` of the picture's width is
    /// wrapped.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipsoid_in(
        &mut self,
        centre: Vec3,
        radii: Vec3,
        axis: Vec3,
        rings: u32,
        sectors: u32,
        u_range: (f32, f32),
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        let rings = self.thinning.scaled(rings.max(2), 3);
        let sectors = self.thinning.scaled(sectors.max(3), 4);
        self.volume += 4.0 / 3.0 * std::f32::consts::PI * radii.x * radii.y * radii.z;
        let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
        let first = self.positions.len() as u32;
        for pole in [-1.0, 0.0, 1.0] {
            self.anchors.push(Anchor {
                pos: centre + rot * Vec3::Y * radii.y * pole,
                thick: true,
            });
        }
        self.fixed
            .extend(first..first + (rings + 1) * (sectors + 1));
        for r in 0..=rings {
            let phi = r as f32 / rings as f32 * std::f32::consts::PI;
            for s in 0..=sectors {
                let theta = s as f32 / sectors as f32 * std::f32::consts::TAU;
                let unit = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                let normal = rot * (unit / radii.max(Vec3::splat(1e-5))).normalize_or(Vec3::Y);
                self.vertex(
                    centre + rot * (unit * radii),
                    normal,
                    Vec2::new(
                        u_range.0 + (u_range.1 - u_range.0) * (s as f32 / sectors as f32),
                        r as f32 / rings as f32,
                    ),
                    wind,
                );
            }
        }
        let ring = sectors + 1;
        // Its ends are points: of the squares round them only one half is there.
        let whole = u_range == (0.0, 1.0);
        for r in 0..rings {
            for s in 0..sectors {
                let a = first + r * ring + s;
                if whole || r > 0 && r + 1 < rings {
                    self.quad(a, a + 1, a + ring + 1, a + ring);
                } else if r == 0 {
                    self.triangle(a, a + ring + 1, a + ring);
                } else {
                    self.triangle(a, a + 1, a + ring);
                }
            }
        }
    }

    /// An apple `width` across and `length` long about `centre`, its stalk end along `axis`
    /// and the middle of its picture towards `sun`. `hollow` is how deep its two ends are
    /// drawn in, 0 to 1. See [`crate::texture::TextureSpec::Pome`].
    pub fn pome(
        &mut self,
        (centre, axis, sun): (Vec3, Vec3, Vec3),
        (width, length): (f32, f32),
        hollow: f32,
        sectors: u32,
        wind: Wind,
    ) {
        /// Its rings from the hollow of the stalk to that of the eye: the height in lengths,
        /// how much of it a hollow takes, and the radius in widths. It is widest above the
        /// middle.
        const RINGS: [(f32, f32, f32); 7] = [
            (0.5, 0.2, 0.0),
            (0.48, 0.0, 0.19),
            (0.31, 0.0, 0.42),
            (0.03, 0.0, 0.5),
            (-0.28, 0.0, 0.39),
            (-0.48, 0.0, 0.17),
            (-0.5, 0.1, 0.0),
        ];
        if self.discards {
            return;
        }
        let sectors = self.thinning.scaled(sectors.max(4), 4);
        self.volume += std::f32::consts::FRAC_PI_6 * width * width * length;
        let up = axis.normalize_or(Vec3::Y);
        let side = -sun
            .reject_from_normalized(up)
            .normalize_or(perpendicular(up));
        let other = side.cross(up);
        let first = self.positions.len() as u32;
        for pole in [-0.5, 0.0, 0.5] {
            self.anchors.push(Anchor {
                pos: centre + up * length * pole,
                thick: true,
            });
        }
        let last = RINGS.len() - 1;
        self.fixed
            .extend(first..first + (last as u32 + 1) * (sectors + 1));
        let place = RINGS.map(|(y, drawn, r)| {
            let y = y - y.signum() * drawn * hollow;
            Vec2::new(r * width, y * length)
        });
        let far = |k: usize| -> f32 {
            (1..=k)
                .map(|i| place[i].distance(place[i - 1]))
                .sum::<f32>()
        };
        let whole = far(last);
        for (k, at) in place.into_iter().enumerate() {
            let along = if k == 0 {
                Vec2::X
            } else if k == last {
                -Vec2::X
            } else {
                (place[k + 1] - place[k - 1]).normalize_or(Vec2::X)
            };
            let v = POME_STALK + (1.0 - POME_STALK) * far(k) / whole;
            for s in 0..=sectors {
                let u = s as f32 / sectors as f32;
                let (sin, cos) = (u * std::f32::consts::TAU).sin_cos();
                let out = side * cos + other * sin;
                self.vertex(
                    centre + out * at.x + up * at.y,
                    out * -along.y + up * along.x,
                    Vec2::new(u, v),
                    wind,
                );
            }
        }
        let ring = sectors + 1;
        for k in 0..last as u32 {
            for s in 0..sectors {
                let a = first + k * ring + s;
                if k == 0 {
                    self.triangle(a, a + ring + 1, a + ring);
                } else if k + 1 == last as u32 {
                    self.triangle(a, a + 1, a + ring);
                } else {
                    self.quad(a, a + 1, a + ring + 1, a + ring);
                }
            }
        }
    }

    /// A spindle's capsule of four lobes, `width` across and `length` long, that hangs from
    /// `top` along `axis`. `open` is how far it has split, 0 to 1: its lobes spread and the
    /// seeds swell out of its far end. Round it the part `u_range` of the picture's width is
    /// wrapped, see [`crate::texture::TextureSpec::Capsules`].
    pub fn capsule(
        &mut self,
        (top, axis): (Vec3, Vec3),
        (width, length): (f32, f32),
        open: f32,
        turn: f32,
        u_range: (f32, f32),
        wind: Wind,
    ) {
        /// Where round it the points of its two rings are, in twelfths: the upper has one on
        /// the back of each lobe, the lower one in each furrow and two on each lobe. Each
        /// begins and ends in the furrow where the picture does.
        const UPPER: [f32; 6] = [0.0, 1.5, 4.5, 7.5, 10.5, 12.0];
        const LOWER: usize = 13;
        if self.discards {
            return;
        }
        let mix = |closed: f32, opened: f32| closed + (opened - closed) * open;
        let down = axis.normalize_or(-Vec3::Y);
        let side = perpendicular(down);
        let other = down.cross(side);
        let place = |k: f32, along: f32, out: f32| {
            let a = turn + k / 12.0 * std::f32::consts::TAU;
            let u = u_range.0 + (u_range.1 - u_range.0) * k / 12.0;
            let around = side * a.cos() + other * a.sin();
            (top + down * length * along + around * width * out, u)
        };
        let mut points: Vec<(Vec3, Vec2)> = Vec::with_capacity(36);
        for k in UPPER {
            let furrow = k % 12.0 == 0.0;
            let (pos, u) = place(
                k,
                if furrow { 0.22 } else { 0.2 },
                if furrow { 0.2 } else { 0.4 },
            );
            points.push((pos, Vec2::new(u, 0.3)));
        }
        for k in 0..LOWER {
            let (along, out) = if k % 3 == 0 {
                (mix(0.66, 0.64), mix(0.28, 0.26))
            } else {
                (mix(0.7, 0.8), mix(0.48, 0.53))
            };
            let (pos, u) = place(k as f32, along, out);
            points.push((pos, Vec2::new(u, 0.69)));
        }
        let upper = UPPER.len();
        let mut faces: Vec<[usize; 3]> = Vec::with_capacity(34);
        let (mut a, mut b) = (0, 0);
        while a + 1 < upper || b + 1 < LOWER {
            let ahead = UPPER.get(a + 1).map_or(f32::MAX, |k| k + UPPER[a]);
            if b + 1 < LOWER && (2 * b + 1) as f32 <= ahead {
                faces.push([a, upper + b, upper + b + 1]);
                b += 1;
            } else {
                faces.push([a, upper + b, a + 1]);
                a += 1;
            }
        }
        // Its two ends are points, with a vertex for each face that meets there.
        let ends = points.len();
        for k in 0..upper - 1 {
            let u = (points[k].1.x + points[k + 1].1.x) * 0.5;
            faces.push([points.len(), k, k + 1]);
            points.push((top + down * length * 0.03, Vec2::new(u, 0.0)));
        }
        let far = points.len();
        for k in upper..upper + LOWER - 1 {
            let u = (points[k].1.x + points[k + 1].1.x) * 0.5;
            faces.push([points.len(), k, k + 1]);
            points.push((top + down * length * mix(0.9, 0.96), Vec2::new(u, 1.0)));
        }
        // The vertex that stands for all at the same place.
        let same = |i: usize| match i {
            _ if i >= far => far,
            _ if i >= ends => ends,
            _ if i == upper - 1 => 0,
            _ if i == ends - 1 => upper,
            _ => i,
        };
        let middle = top + down * length * 0.5;
        let mut normals = vec![Vec3::ZERO; points.len()];
        for face in &mut faces {
            let [a, b, c] = face.map(|i| points[i].0);
            let mut n = (b - a).cross(c - a);
            if n.dot((a + b + c) / 3.0 - middle) < 0.0 {
                face.swap(1, 2);
                n = -n;
            }
            for i in *face {
                normals[same(i)] += n;
            }
        }
        let first = self.positions.len() as u32;
        self.anchors.push(Anchor {
            pos: top + down * length * 0.03,
            thick: true,
        });
        self.fixed.extend(first..first + points.len() as u32);
        for (i, &(pos, uv)) in points.iter().enumerate() {
            self.vertex(pos, normals[same(i)].normalize_or(down), uv, wind);
        }
        for face in faces {
            let [a, b, c] = face.map(|i| first + i as u32);
            self.triangle(a, b, c);
        }
        self.volume += 0.5 * width * width * length;
    }

    /// A ball too small to show its roundness, as eight triangles: a point at either
    /// end of `axis` and four round its middle. A berry a few millimetres across is
    /// one. It is not simplified.
    pub fn diamond(&mut self, centre: Vec3, radius: f32, axis: Vec3, wind: Wind) {
        self.diamond_in(centre, radius, axis, (0.0, 1.0), wind);
    }

    /// [`MeshData::diamond`] round which only the part `u_range` of the picture's width is
    /// wrapped.
    pub fn diamond_in(
        &mut self,
        centre: Vec3,
        radius: f32,
        axis: Vec3,
        u_range: (f32, f32),
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        self.volume += 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
        let up = axis.normalize_or(Vec3::Y);
        let side = perpendicular(up);
        let other = up.cross(side);
        let first = self.positions.len() as u32;
        self.anchors.push(Anchor {
            pos: centre,
            thick: true,
        });
        self.fixed.extend(first..first + 6);
        let corners = [up, side, other, -side, -other, -up];
        for (n, unit) in corners.into_iter().enumerate() {
            let uv = match n {
                0 => Vec2::new(0.5, 0.0),
                5 => Vec2::new(0.5, 1.0),
                _ => Vec2::new((n - 1) as f32 / 4.0, 0.5),
            };
            let uv = Vec2::new(u_range.0 + (u_range.1 - u_range.0) * uv.x, uv.y);
            self.vertex(centre + unit * radius, unit, uv, wind);
        }
        for k in 0..4 {
            let (a, b) = (first + 1 + k, first + 1 + (k + 1) % 4);
            self.triangle(first, a, b);
            self.triangle(first + 5, b, a);
        }
    }

    /// A shape turned on a lathe, see [`Lathe`]. It is fixed at its base and is not
    /// simplified.
    pub fn lathe(&mut self, lathe: &Lathe) {
        if self.discards {
            return;
        }
        let profile = lathe.profile;
        if profile.len() < 2 {
            return;
        }
        let ribs = if lathe.ribs >= 2 && lathe.rib_depth > 0.0 {
            lathe.ribs
        } else {
            0
        };
        let sectors = if ribs > 0 {
            // A crease and a bulge each need a vertex.
            ribs * self
                .thinning
                .scaled((lathe.sectors.max(3) / ribs).max(2), 2)
        } else {
            self.thinning.scaled(lathe.sectors.max(3), 4)
        };
        self.volume += lathe.volume();
        let axis = lathe.axis.normalize_or(Vec3::Y);
        let side = (lathe.toward - axis * lathe.toward.dot(axis)).normalize_or(perpendicular(axis));
        let (length, radius) = (lathe.length, lathe.radius);
        let first = self.positions.len() as u32;
        let ring = sectors + 1;
        let rows = profile.len() as u32;
        self.anchors.push(Anchor {
            pos: lathe.base,
            thick: true,
        });
        self.fixed.extend(first..first + rows * ring);
        // Distance along the outline, for the texture.
        let mut run = vec![0.0f32; profile.len()];
        for i in 1..profile.len() {
            let (a, b) = (profile[i - 1], profile[i]);
            run[i] = run[i - 1] + ((b.0 - a.0) * length).hypot((b.1 - a.1) * radius);
        }
        let whole = run[profile.len() - 1].max(1e-9);
        for (i, &(along, out)) in profile.iter().enumerate() {
            // The axis is an arc that turns by `bend` over its length.
            let turn = lathe.bend * along;
            let (centre, forward) = if lathe.bend.abs() < 1e-4 {
                (lathe.base + axis * along * length, axis)
            } else {
                let r = length / lathe.bend;
                (
                    lathe.base + axis * r * turn.sin() + side * r * (1.0 - turn.cos()),
                    axis * turn.cos() + side * turn.sin(),
                )
            };
            let across = side * turn.cos() - axis * turn.sin();
            let other = forward.cross(across);
            // The outline's own direction here, in metres, and what faces out of it.
            let (before, after) = (
                profile[i.saturating_sub(1)],
                profile[(i + 1).min(profile.len() - 1)],
            );
            let (d_along, d_out) = ((after.0 - before.0) * length, (after.1 - before.1) * radius);
            let scale = d_along.hypot(d_out).max(1e-9);
            let (n_out, n_along) = (d_along / scale, -d_out / scale);
            for s in 0..ring {
                let theta = s as f32 / sectors as f32 * std::f32::consts::TAU;
                let crease = if ribs > 0 {
                    1.0 - lathe.rib_depth * (1.0 - (theta * ribs as f32 * 0.5).cos().abs())
                } else {
                    1.0
                };
                let radial = across * theta.cos() + other * theta.sin();
                if out <= 0.0 {
                    // On the axis the ring is one point: every vertex of it is the
                    // same, so the optimizer welds them into one. A thorn is then six
                    // vertices to four triangles, where a ring of its own at the tip
                    // made it more vertices than a graphics card's cache makes use of.
                    self.vertex(
                        centre,
                        (forward * n_along).normalize_or(forward),
                        Vec2::new(0.5, run[i] / whole),
                        lathe.wind,
                    );
                    continue;
                }
                self.vertex(
                    centre + radial * out * radius * crease,
                    (radial * n_out + forward * n_along).normalize_or(radial),
                    Vec2::new(s as f32 / sectors as f32, run[i] / whole),
                    lathe.wind,
                );
            }
        }
        for i in 0..rows - 1 {
            let (near, far) = (profile[i as usize].1, profile[i as usize + 1].1);
            // A point given twice is a crease: two rings with the normals of either side,
            // and nothing between them.
            if profile[i as usize] == profile[i as usize + 1] {
                continue;
            }
            for s in 0..sectors {
                let a = first + i * ring + s;
                // Where the outline meets the axis the ring is one point.
                if near > 0.0 {
                    self.triangle(a, a + 1, a + ring + 1);
                }
                if far > 0.0 {
                    self.triangle(a, a + ring + 1, a + ring);
                }
            }
        }
    }

    /// The upper half of an ellipsoid (a dome), closed by a flat underside facing `-axis`.
    pub fn dome(
        &mut self,
        centre: Vec3,
        radius: f32,
        height: f32,
        axis: Vec3,
        sectors: u32,
        wind: Wind,
    ) {
        if self.discards {
            return;
        }
        let rings = 3;
        let sectors = self.thinning.scaled(sectors.max(5), 5);
        self.volume += 2.0 / 3.0 * std::f32::consts::PI * radius * radius * height;
        let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
        let first = self.positions.len() as u32;
        self.anchors.push(Anchor {
            pos: centre,
            thick: true,
        });
        self.fixed
            .extend(first..first + (rings + 1) * (sectors + 1));
        for r in 0..=rings {
            let phi = r as f32 / rings as f32 * std::f32::consts::FRAC_PI_2;
            for s in 0..=sectors {
                let theta = s as f32 / sectors as f32 * std::f32::consts::TAU;
                let unit = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                let pos = Vec3::new(unit.x * radius, unit.y * height, unit.z * radius);
                // Planar UVs: the texture is seen from above.
                let uv = Vec2::new(unit.x * 0.5 + 0.5, unit.z * 0.5 + 0.5);
                self.vertex(centre + rot * pos, rot * unit, uv, wind);
            }
        }
        let ring = sectors + 1;
        for r in 0..rings {
            for s in 0..sectors {
                let a = first + r * ring + s;
                self.quad(a, a + 1, a + ring + 1, a + ring);
            }
        }
        // The underside, so that stems and petals pass through a surface on the way in.
        let down = rot * Vec3::NEG_Y;
        let under = self.positions.len() as u32;
        self.vertex(centre, down, Vec2::splat(0.5), wind);
        for s in 0..=sectors {
            let theta = s as f32 / sectors as f32 * std::f32::consts::TAU;
            let unit = Vec3::new(theta.cos(), 0.0, theta.sin());
            self.vertex(
                centre + rot * (unit * radius),
                down,
                Vec2::new(unit.x * 0.5 + 0.5, unit.z * 0.5 + 0.5),
                wind,
            );
        }
        for s in 0..sectors {
            self.triangle(under, under + 1 + s, under + 2 + s);
        }
    }
}

/// A shape turned on a lathe: an outline spun about an axis, which may bend. Caps,
/// bulbs, pods, bells, orbs and thorns are all this with different outlines.
#[derive(Clone, Copy)]
pub struct Lathe<'a> {
    /// Where the axis starts, and where the shape is fixed to the plant.
    pub base: Vec3,
    pub axis: Vec3,
    /// Length along the axis, metres.
    pub length: f32,
    /// The radius where the outline is widest, metres.
    pub radius: f32,
    /// The outline from the base to the far end: how far along the axis (0 to 1) and
    /// how far from it (0 to 1). The outside is on the right of the way it runs, seen
    /// with the axis pointing up, so it may turn back along the axis: the underside of
    /// a cap, the inner wall of a bell.
    pub profile: &'a [(f32, f32)],
    /// How far the axis turns over its length, radians, towards `toward`.
    pub bend: f32,
    pub toward: Vec3,
    /// Bulges around the shape with creases between them; 0 or 1 leaves it round.
    pub ribs: u32,
    /// How deep the creases are, as a share of the radius.
    pub rib_depth: f32,
    /// Faces around; with ribs, at least two to each.
    pub sectors: u32,
    /// The whole shape moves as one piece with this.
    pub wind: Wind,
}

impl Lathe<'_> {
    /// What the shape holds, m³: its walls only where the outline turns back.
    pub fn volume(&self) -> f32 {
        let mut volume = 0.0;
        for pair in self.profile.windows(2) {
            let ((a0, r0), (a1, r1)) = (pair[0], pair[1]);
            volume += (a1 - a0) * (r0 * r0 + r0 * r1 + r1 * r1);
        }
        (volume * std::f32::consts::FRAC_PI_3 * self.length * self.radius * self.radius).abs()
    }

    /// The largest area it shows from the side, m².
    pub fn outline(&self) -> f32 {
        let mut area = 0.0;
        for pair in self.profile.windows(2) {
            let ((a0, r0), (a1, r1)) = (pair[0], pair[1]);
            area += (a1 - a0).max(0.0) * (r0 + r1);
        }
        area * self.length * self.radius
    }
}

/// Parameters of [`MeshData::leaf`].
#[derive(Clone, Copy)]
pub struct Leaf {
    pub base: Vec3,
    pub dir: Vec3,
    pub normal: Vec3,
    pub length: f32,
    pub width: f32,
    pub bend: f32,
    pub fold: f32,
    pub segments: u32,
    /// Wind at the tip; `flutter` fades to zero at the base.
    pub wind: Wind,
    /// Extra sway gained along the leaf (long fronds and blades swing at the tip).
    pub sway_gain: f32,
    pub u_range: (f32, f32),
    /// The picture's `v` at the foot of the leaf and at its tip: `(1, 0)` shows all
    /// of it. A card that shows a part of the picture takes less, as a fir's young
    /// shoot takes the last year of its card's leading shoot.
    pub v_range: (f32, f32),
    /// Blend shading normals towards "away from this point" for a soft, full crown.
    pub puff: Option<(Vec3, f32)>,
    /// Width multiplier along the leaf for shapes cut in geometry instead of alpha.
    pub taper: Option<fn(f32) -> f32>,
    /// The leaf flattens out instead of dropping below this height.
    pub floor: Option<f32>,
    /// How high the crests stand, against the reach of the needles they show: 0 for
    /// none. A level of detail keeps or drops a leaf and its crests together.
    pub crest: f32,
    /// The shoots of the leaf's picture that bear a crest, see [`Crest`].
    pub crests: &'static [Crest],
}

/// A shoot of a spray's picture whose needles stand all round it: on the card, a
/// second card stands on edge along the shoot and shows the needles to both its
/// sides. Seen from its edge such a spray is a row of needled shoots and not a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crest {
    /// The ends of the shoot on the picture, as `uv`.
    pub from: Vec2,
    pub to: Vec2,
    /// How far its needles reach to either side, against the length of the card.
    pub reach: f32,
}

impl Default for Leaf {
    fn default() -> Self {
        Self {
            base: Vec3::ZERO,
            dir: Vec3::Y,
            normal: Vec3::Z,
            length: 0.1,
            width: 0.05,
            bend: 0.0,
            fold: 0.0,
            segments: 2,
            wind: Wind::default(),
            sway_gain: 0.0,
            u_range: (0.0, 1.0),
            v_range: (1.0, 0.0),
            puff: None,
            floor: None,
            taper: None,
            crest: 0.0,
            crests: &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertices_merge_as_meshoptimizer_merges_them() {
        let vertex = |x: f32, u: f32| {
            let mut v = Packed::default();
            v.0[0] = x;
            v.0[1] = 1.0;
            v.0[7] = u;
            v
        };
        // 3 copies 0, 5 shares only 1's position, 6 is never used, 7 copies 4.
        let vertices = [
            vertex(0.0, 0.0),
            vertex(1.0, 0.0),
            vertex(2.0, 0.0),
            vertex(0.0, 0.0),
            vertex(3.0, 0.5),
            vertex(1.0, 0.5),
            vertex(9.0, 0.0),
            vertex(3.0, 0.5),
        ];
        let indices = [4, 1, 3, 0, 2, 5, 7, 5, 1];
        let theirs = meshopt::generate_vertex_remap(&vertices, Some(&indices));
        assert!(!positions_differ(&vertices));
        assert_eq!(merge_copies(&vertices, &indices), theirs);

        // With every position its own, numbering by first use is the same.
        let apart = [0, 1, 2, 4, 6].map(|i| vertices[i]);
        let indices = [3, 1, 0, 2, 1, 3];
        assert!(positions_differ(&apart));
        assert_eq!(
            first_use(&indices, apart.len()),
            meshopt::generate_vertex_remap(&apart, Some(&indices))
        );
    }

    #[test]
    fn a_lathe_turns_a_ball_that_faces_outwards() {
        let rings = 24;
        let profile: Vec<(f32, f32)> = (0..=rings)
            .map(|i| {
                let phi = i as f32 / rings as f32 * std::f32::consts::PI;
                ((1.0 - phi.cos()) * 0.5, phi.sin())
            })
            .collect();
        for (bend, ribs) in [(0.0, 0), (0.8, 0), (0.0, 6), (-0.6, 5)] {
            let lathe = Lathe {
                base: Vec3::new(0.3, 1.0, -0.2),
                axis: Vec3::new(0.2, -1.0, 0.1),
                length: 0.4,
                radius: 0.2,
                profile: &profile,
                bend,
                toward: Vec3::X,
                ribs,
                rib_depth: 0.2,
                sectors: 24,
                wind: Wind::default(),
            };
            let mut mesh = MeshData::default();
            mesh.lathe(&lathe);
            // A ball 0.4 m across.
            let ball = 4.0 / 3.0 * std::f32::consts::PI * 0.2f32.powi(3);
            assert!((lathe.volume() - ball).abs() < ball * 0.02);
            assert_eq!(mesh.volume, lathe.volume());
            assert!(mesh.triangle_count() > 0);
            for t in mesh.indices.chunks(3) {
                let [a, b, c] =
                    [t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
                let face = (b - a).cross(c - a);
                assert!(face.length() > 1e-12, "a triangle without area");
                for i in t {
                    let normal = Vec3::from_array(mesh.normals[*i as usize]);
                    assert!((normal.length() - 1.0).abs() < 1e-3);
                    assert!(
                        face.dot(normal) > 0.0,
                        "bend {bend}, ribs {ribs}: a face turned in"
                    );
                }
            }
        }
    }

    #[test]
    fn a_diamond_is_eight_faces_that_look_outwards() {
        let mut mesh = MeshData::default();
        let (centre, radius) = (Vec3::new(0.3, 1.0, -0.2), 0.004);
        mesh.diamond(centre, radius, Vec3::new(0.2, 1.0, 0.1), Wind::default());
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (6, 8));
        let ball = 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
        assert!((mesh.volume - ball).abs() < ball * 1e-3);
        for t in mesh.indices.chunks(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
            let face = (b - a).cross(c - a);
            assert!(face.length() > 1e-12, "a triangle without area");
            assert!(
                face.dot((a + b + c) / 3.0 - centre) > 0.0,
                "a face turned in"
            );
            for i in t {
                let at = Vec3::from_array(mesh.positions[*i as usize]);
                assert!((at.distance(centre) - radius).abs() < 1e-6);
                let normal = Vec3::from_array(mesh.normals[*i as usize]);
                assert!(normal.dot(at - centre) > 0.0);
            }
        }
    }

    #[test]
    fn a_lathe_faces_both_walls_of_a_bell() {
        // Up the outside, back down the inside.
        let profile = [(0.0, 0.0), (0.3, 0.7), (1.0, 1.0), (0.3, 0.5), (0.1, 0.0)];
        let mut mesh = MeshData::default();
        mesh.lathe(&Lathe {
            base: Vec3::ZERO,
            axis: Vec3::Y,
            length: 1.0,
            radius: 1.0,
            profile: &profile,
            bend: 0.0,
            toward: Vec3::X,
            ribs: 0,
            rib_depth: 0.0,
            sectors: 12,
            wind: Wind::default(),
        });
        let ring = 13;
        // The outer wall faces away from the axis, the inner wall towards it.
        let outer = Vec3::from_array(mesh.normals[ring]);
        let inner = Vec3::from_array(mesh.normals[3 * ring]);
        let out = Vec3::from_array(mesh.positions[ring]).normalize();
        assert!(outer.dot(out) > 0.3, "{outer}");
        assert!(inner.dot(out) < -0.3, "{inner}");
        for t in mesh.indices.chunks(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from_array(mesh.positions[i as usize]));
            let normal = Vec3::from_array(mesh.normals[t[0] as usize]);
            assert!((b - a).cross(c - a).dot(normal) > 0.0);
        }
    }

    #[test]
    fn a_limb_turns_across_itself() {
        // A limb along +X whose sway weight grows from 0 to 1: swung across, its tip
        // moves the whole way; swung along itself, not at all.
        let mut path = [0.0, 1.0].map(|x| TubePoint {
            pos: Vec3::X * x,
            radius: 0.1,
            sway: x,
            limb: Limb::ZERO,
        });
        Limb::fill(&mut path, Limb::ZERO);
        let tip = path[1];
        let moved = |swing: Vec3| swing * tip.sway - tip.limb.times(swing);
        assert!((moved(Vec3::Z) - Vec3::Z).length() < 1e-6);
        assert!(moved(Vec3::X).length() < 1e-6);
        // Halfway along, the limb is halfway between its ends.
        let half = path[0].limb.lerp(tip.limb, 0.5);
        assert!((half.times(Vec3::X) - Vec3::X * 0.5).length() < 1e-6);
    }
}
