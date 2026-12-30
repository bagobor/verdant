//! The wind that moves a plant, worked out on the processor: the same motion as the
//! vertex shader of `verdant-plants-bevy` (`shaders/wind.wesl`), for whatever has no such
//! shader.
//!
//! Three things are built on it:
//!
//! - [`Moment::offset`] moves one vertex by its wind weights and limb matrix, as the
//!   shader does. The tests hold a plant together with it, and [`bake`] plays it.
//! - [`pack`] turns what the wind needs of a vertex into twelve numbers, in metres and
//!   with the plant's own response already in them, for six texture coordinate sets
//!   ([`ExportOptions::wind_uvs`](crate::export::ExportOptions)): an engine's importer
//!   keeps those where it drops `_WIND` and the limb attributes. [`Moment::offset_packed`]
//!   moves a vertex by them and is, line for line, the block the shaders in `engine/`
//!   share.
//! - [`bake`] turns a stretch of wind into morph targets and their weights over time: an
//!   animation any glTF viewer plays ([`ExportOptions::wind_bake`](crate::export::ExportOptions)).

use glam::Vec3;
use serde::Serialize;

use crate::plant::{Plant, WindResponse};

const TAU: f32 = std::f32::consts::TAU;
/// How much further than in wind of strength 1 the limbs of a plant swing at most.
const SWAY_ROOM: f32 = 0.6;
/// Half the steepest a stem leans from upright in any wind, in radians.
const STEEPEST: f32 = 0.5;

/// The wind blowing over a plant.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Wind {
    /// Direction the wind blows towards, radians around the Y axis (0 is +X).
    pub direction: f32,
    /// 0 is calm, 1 a fresh breeze, 3 a storm.
    pub strength: f32,
    /// How much the strength rises and falls in gusts, 0 to 1.
    pub gust: f32,
    /// Size of the gusts: waves per metre along the wind.
    pub gust_scale: f32,
    /// How fast gusts travel.
    pub gust_speed: f32,
}

impl Default for Wind {
    /// The wind the viewer starts with.
    fn default() -> Self {
        Self {
            direction: 0.4,
            strength: 1.0,
            gust: 0.6,
            gust_scale: 0.35,
            gust_speed: 1.6,
        }
    }
}

/// How far out of step with its neighbours a plant rooted at `origin` moves, radians.
pub fn plant_phase(origin: Vec3) -> f32 {
    // The shader's 43758.5453, as single precision holds it.
    let hash = (origin.x * 12.9898 + origin.z * 78.233).sin() * 43_758.547;
    (hash - hash.floor()) * TAU
}

/// A wind at one moment, over one plant: what every vertex of the plant shares.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Seconds.
    pub time: f32,
    /// The wind's direction on the ground, x and z.
    pub dir: [f32; 2],
    /// Where the plant stands along the wind and across it, metres.
    pub gust_along: f32,
    pub gust_across: f32,
    /// See [`plant_phase`].
    pub plant: f32,
    /// The wind's strength at the plant now: gusts roll over the ground along the wind.
    pub gusty: f32,
    pub wind: Wind,
}

impl Moment {
    /// `wind` at `time` seconds over a plant rooted at `origin`, which stands as it was
    /// grown: not turned, not scaled.
    pub fn new(wind: &Wind, origin: Vec3, time: f32) -> Self {
        let dir = [wind.direction.cos(), wind.direction.sin()];
        let gust_along = origin.x * dir[0] + origin.z * dir[1];
        let gust_across = origin.z * dir[0] - origin.x * dir[1];
        let k = wind.gust_scale;
        let roll = time * wind.gust_speed;
        let wave = 0.6 * (gust_along * k - roll).sin()
            + 0.4 * (gust_along * k * 0.43 + gust_across * k * 0.71 - roll * 0.67 + 1.7).sin();
        Self {
            time,
            dir,
            gust_along,
            gust_across,
            plant: plant_phase(origin),
            gusty: wind.strength.max(0.0) * (1.0 + wind.gust * wave).max(0.0),
            wind: *wind,
        }
    }

    /// How far the wind moves a vertex, metres: the shader's `wind_offset`, for a plant
    /// of `height` metres with the wind response `response`. `position` is where the
    /// vertex is in the world, `normal` its normal, `weights` its wind weights (`[bend,
    /// sway, flutter, phase]`) and `limb` its limb matrix (`[xx, yy, zz, xy, xz, yz]`).
    pub fn offset(
        &self,
        response: &WindResponse,
        height: f32,
        position: Vec3,
        normal: Vec3,
        weights: [f32; 4],
        limb: [f32; 6],
    ) -> Vec3 {
        if self.wind.strength <= 0.0 {
            return Vec3::ZERO;
        }
        let time = self.time;
        let dir = Vec3::new(self.dir[0], 0.0, self.dir[1]);
        let side = Vec3::new(-dir.z, 0.0, dir.x);
        let gusty = self.gusty;

        // The whole plant leans with the wind, most at the top, and rocks a little.
        let bend = weights[0] * weights[0];
        let rate = response.rate;
        let rock = 1.0 + 0.18 * (time * 1.3 * rate + self.plant).sin();
        let mut offset = dir * (gusty * rock * response.bend * height * bend);
        let lean = offset;

        // Branches swing on their own, each stretch of limb turning across itself.
        let phase = weights[3] * TAU + self.plant;
        let swaying = if response.limbs && gusty > 1.0 {
            1.0 + SWAY_ROOM * ((gusty - 1.0) / SWAY_ROOM).tanh()
        } else {
            gusty
        };
        let swing = dir * (0.7 * (time * 1.9 * rate + phase).sin())
            + side * (0.5 * (time * 1.4 * rate + phase * 1.7).sin())
            + Vec3::new(0.0, 0.3 * (time * 2.3 * rate + phase * 0.6).sin(), 0.0);
        let l = limb;
        let turned = Vec3::new(
            l[0] * swing.x + l[3] * swing.y + l[4] * swing.z,
            l[3] * swing.x + l[1] * swing.y + l[5] * swing.z,
            l[4] * swing.x + l[5] * swing.y + l[2] * swing.z,
        );
        offset += (swing * weights[1] - turned) * (response.sway * height * swaying);

        // Leaves and petals tremble.
        let flutter = weights[2] * response.flutter * gusty.min(3.0);
        let jitter = position.dot(Vec3::new(9.0, 13.0, 7.0));
        offset += normal * (flutter * (time * 11.0 + phase * 3.0 + jitter).sin());
        offset += dir * (flutter * 0.5 * (time * 8.3 + phase * 5.0 + jitter * 0.7).sin());

        // A stem that leans over gets lower, not longer: an arc that keeps its length.
        let h = (weights[0] * height).max(0.0001);
        let over = if response.limbs { lean } else { offset };
        let u = over.x.hypot(over.z) / h;
        if u > 1e-4 {
            let v = u.min(STEEPEST);
            let past = u - v;
            let across = v.sin() * v.sin() + past * (2.0 * v).sin();
            let up = 0.5 * (2.0 * v).sin() + past * (2.0 * v).cos();
            let less = 1.0 - across / (u * u);
            offset.x -= over.x * less;
            offset.z -= over.z * less;
            offset.y -= h * (1.0 - up / u);
        }
        offset
    }

    /// How far the wind moves a vertex whose wind values are packed as [`pack`] packs
    /// them, metres, in the plant's own space. `position` and `normal` are the vertex's
    /// own, as in the file.
    ///
    /// This is the block between `VERDANT-WIND-CORE` marks in the shaders of `engine/`,
    /// statement for statement; `tests/engine.rs` runs those very lines against it.
    /// Change them together, and `wind.wesl` with them.
    pub fn offset_packed(&self, position: Vec3, normal: Vec3, uv: &[[f32; 2]; UV_SETS]) -> Vec3 {
        let (px, py, pz) = (position.x, position.y, position.z);
        let (nx, ny, nz) = (normal.x, normal.y, normal.z);
        let [
            [h, lean],
            [sway, flutter],
            [phase, rate_limbs],
            [lxx, lyy],
            [lzz, lxy],
            [lxz, lyz],
        ] = *uv;
        let (dx, dz) = (self.dir[0], self.dir[1]);
        let (gust_along, gust_across, plant) = (self.gust_along, self.gust_across, self.plant);
        let (strength, gust) = (self.wind.strength, self.wind.gust);
        let (gust_size, gust_speed) = (self.wind.gust_scale, self.wind.gust_speed);
        let time = self.time;

        let roll = time * gust_speed;
        let wave = 0.6 * (gust_along * gust_size - roll).sin()
            + 0.4
                * (gust_along * gust_size * 0.43 + gust_across * gust_size * 0.71 - roll * 0.67
                    + 1.7)
                    .sin();
        let gusty = strength.max(0.0) * (1.0 + gust * wave).max(0.0);
        let rate = rate_limbs.abs();
        let rock = 1.0 + 0.18 * (time * 1.3 * rate + plant).sin();
        let push = gusty * rock * lean;
        let leanx = dx * push;
        let leanz = dz * push;
        let turn = phase * TAU + plant;
        let mut swaying = gusty;
        if rate_limbs > 0.0 && gusty > 1.0 {
            swaying = 1.0 + 0.6 * ((gusty - 1.0) / 0.6).tanh();
        }
        let swing_along = 0.7 * (time * 1.9 * rate + turn).sin();
        let swing_side = 0.5 * (time * 1.4 * rate + turn * 1.7).sin();
        let sy = 0.3 * (time * 2.3 * rate + turn * 0.6).sin();
        let sx = dx * swing_along - dz * swing_side;
        let sz = dz * swing_along + dx * swing_side;
        let mut offx = leanx + (sx * sway - (lxx * sx + lxy * sy + lxz * sz)) * swaying;
        let mut offy = (sy * sway - (lxy * sx + lyy * sy + lyz * sz)) * swaying;
        let mut offz = leanz + (sz * sway - (lxz * sx + lyz * sy + lzz * sz)) * swaying;
        let tremble = flutter * gusty.min(3.0);
        let jitter = px * 9.0 + py * 13.0 + pz * 7.0;
        let tremble_out = tremble * (time * 11.0 + turn * 3.0 + jitter).sin();
        let tremble_along = tremble * 0.5 * (time * 8.3 + turn * 5.0 + jitter * 0.7).sin();
        offx = offx + nx * tremble_out + dx * tremble_along;
        offy += ny * tremble_out;
        offz = offz + nz * tremble_out + dz * tremble_along;
        let stem = h.max(0.0001);
        let mut overx = offx;
        let mut overz = offz;
        if rate_limbs > 0.0 {
            overx = leanx;
            overz = leanz;
        }
        let u = (overx * overx + overz * overz).sqrt() / stem;
        if u > 0.0001 {
            let v = u.min(0.5);
            let past = u - v;
            let across = v.sin() * v.sin() + past * (2.0 * v).sin();
            let up = 0.5 * (2.0 * v).sin() + past * (2.0 * v).cos();
            let less = 1.0 - across / (u * u);
            offx -= overx * less;
            offz -= overz * less;
            offy -= stem * (1.0 - up / u);
        }
        Vec3::new(offx, offy, offz)
    }
}

/// How far `wind` moves a vertex of a plant rooted at `origin` at `time` seconds: see
/// [`Moment::offset`], which this is for one vertex alone.
#[allow(clippy::too_many_arguments)]
pub fn offset(
    wind: &Wind,
    response: &WindResponse,
    height: f32,
    origin: Vec3,
    position: Vec3,
    normal: Vec3,
    weights: [f32; 4],
    limb: [f32; 6],
    time: f32,
) -> Vec3 {
    Moment::new(wind, origin, time).offset(response, height, position, normal, weights, limb)
}

/// How many texture coordinate sets the packed wind values fill: `TEXCOORD_1` to
/// `TEXCOORD_6`.
pub const UV_SETS: usize = 6;

/// What each of the twelve packed numbers is, in order: the two of `TEXCOORD_1`, then
/// the two of `TEXCOORD_2`, and so on.
pub const UV_NAMES: [[&str; 2]; UV_SETS] = [
    ["height", "lean"],
    ["sway", "flutter"],
    ["phase", "rate_limbs"],
    ["limb_xx", "limb_yy"],
    ["limb_zz", "limb_xy"],
    ["limb_xz", "limb_yz"],
];

/// What the wind needs of a vertex, as twelve numbers for six texture coordinate sets.
/// The plant's own response and height are in them, so one shader with no values of
/// the plant's moves every plant:
///
/// | set | first | second |
/// |---|---|---|
/// | 1 | height above the ground the vertex bends as, m | how far it leans at strength 1, m |
/// | 2 | how far it follows the swing of its limb, m | how far it trembles, m |
/// | 3 | phase of its limb, 0 to 1 | how fast the plant sways, negative for a plant without limbs |
/// | 4 | limb matrix xx | yy |
/// | 5 | limb matrix zz | xy |
/// | 6 | limb matrix xz | yz |
///
/// The limb matrix is in metres too (times the plant's sway and height), in the plant's
/// own axes: Y up, as in the file.
pub fn pack(
    response: &WindResponse,
    height: f32,
    weights: [f32; 4],
    limb: [f32; 6],
) -> [[f32; 2]; UV_SETS] {
    let reach = response.sway * height;
    let rate = response.rate.max(1e-3);
    [
        [
            weights[0] * height,
            response.bend * height * weights[0] * weights[0],
        ],
        [weights[1] * reach, weights[2] * response.flutter],
        [weights[3], if response.limbs { rate } else { -rate }],
        [limb[0] * reach, limb[1] * reach],
        [limb[2] * reach, limb[3] * reach],
        [limb[4] * reach, limb[5] * reach],
    ]
}

/// How a stretch of wind is baked into an animation, see [`bake`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BakeOptions {
    /// The wind that blows. The plant stands at the origin.
    pub wind: Wind,
    /// Length of the loop, seconds.
    pub seconds: f32,
    /// Keyframes a second.
    pub fps: f32,
    /// The most morph targets a mesh gets, 2 to [`BakeOptions::MOST_TARGETS`]. A plant
    /// gets as many as its motion takes: twelve hold all of a tree's, a bush's or a
    /// palm's, whose branches swing about their limbs. Grass, flowers, ferns and conifers
    /// bend in an arc with every swing and take all sixteen, which leave a twentieth of
    /// a millimetre out. Eight leave out a millimetre or three, much of it the trembling
    /// of the leaves, for a file that has to be small.
    pub targets: usize,
}

impl BakeOptions {
    pub const MOST_TARGETS: usize = 24;
    /// The most keyframes of a loop: more seconds are baked at fewer frames a second.
    pub const MOST_FRAMES: usize = 600;
    /// The loop's last stretch, seconds, over which the wind turns into the wind the
    /// loop began with: no more than this, and no more than a quarter of the loop.
    const BLEND: f32 = 1.0;
    /// Motion left out by the targets taken is this small at most, metres (root mean
    /// square over the plant and the loop), or the targets run out.
    const CLOSE: f64 = 2e-5;
    /// The most vertices the motions are found from.
    const SAMPLES: usize = 8192;
}

impl Default for BakeOptions {
    fn default() -> Self {
        Self {
            wind: Wind::default(),
            seconds: 6.0,
            fps: 30.0,
            targets: 16,
        }
    }
}

/// A stretch of wind as morph targets, see [`bake`].
#[derive(Clone, Debug)]
pub struct Bake {
    /// The time of every keyframe, seconds, from 0 to the length of the loop. The last
    /// keyframe is the first again.
    pub times: Vec<f32>,
    /// The weight of every target at every keyframe: `weights[frame][target]`, each
    /// from 0 to 1. The last target is where the plant is on average over the loop, and
    /// its weight is 1 throughout.
    pub weights: Vec<Vec<f32>>,
    /// What each target adds to the position of each vertex at weight 1, metres:
    /// `targets[level][part][target][vertex]`.
    pub targets: Vec<Vec<Vec<Vec<[f32; 3]>>>>,
    /// How far the baked motion is from the wind's, metres, over every vertex of every
    /// level and every keyframe: root mean square, and the most. The wind here is the
    /// looped one, which over the loop's last stretch is two winds mixed.
    pub error: f32,
    pub worst: f32,
}

/// The wind's motion of one vertex over the loop, keyframe by keyframe.
struct Loop {
    /// One moment per keyframe, and the moment a loop earlier with its share for the
    /// keyframes of the loop's last stretch.
    frames: Vec<(Moment, Option<(Moment, f32)>)>,
}

impl Loop {
    fn new(options: &BakeOptions, frames: usize, fps: f32) -> Self {
        let length = frames as f32 / fps;
        let blend = BakeOptions::BLEND.min(length / 4.0);
        let frames = (0..frames)
            .map(|i| {
                let time = i as f32 / fps;
                let now = Moment::new(&options.wind, Vec3::ZERO, time);
                let into = (time - (length - blend)) / blend;
                let before = (into > 0.0).then(|| {
                    let share = into * into * (3.0 - 2.0 * into);
                    (Moment::new(&options.wind, Vec3::ZERO, time - length), share)
                });
                (now, before)
            })
            .collect();
        Self { frames }
    }

    /// Writes the offsets of one vertex into `out`, one per keyframe.
    #[allow(clippy::too_many_arguments)]
    fn of(
        &self,
        response: &WindResponse,
        height: f32,
        position: Vec3,
        normal: Vec3,
        weights: [f32; 4],
        limb: [f32; 6],
        out: &mut [Vec3],
    ) {
        for ((now, before), out) in self.frames.iter().zip(out) {
            let mut offset = now.offset(response, height, position, normal, weights, limb);
            if let Some((before, share)) = before {
                let earlier = before.offset(response, height, position, normal, weights, limb);
                offset = offset * (1.0 - share) + earlier * *share;
            }
            *out = offset;
        }
    }
}

/// Bakes `seconds` of wind over a plant into morph targets and their weights over time.
/// `levels` are the plant's levels of detail, the full plant first; every level gets the
/// same number of targets and plays the same weights, and moves by the full plant's wind
/// response and height.
///
/// The wind moves a vertex by sums of the form (something of the moment) times
/// (something of the vertex), so a handful of whole-plant shapes holds it: the lean, the
/// swing of the limbs along the wind, across it and up and down, the trembling of the
/// leaves. They are found from the motion itself (its principal components over a spread
/// of vertices), which also takes in what is not such a sum, the arc a leaning stem bends
/// in. The last target is where each vertex is on average over the loop, with weight 1
/// throughout, and the others run from 0 to 1: Blender holds a shape key to that range.
///
/// The wind does not repeat, so over the loop's last second it turns into the wind a
/// loop earlier: the last keyframe is the first, and nothing jumps.
pub fn bake(levels: &[&Plant], options: &BakeOptions) -> Bake {
    let fps = options.fps.clamp(1.0, 120.0);
    let frames = ((options.seconds.max(0.0) * fps).round() as usize).max(2);
    // A longer loop keeps its length and gets fewer frames a second.
    let (frames, fps) = if frames > BakeOptions::MOST_FRAMES {
        let length = frames as f32 / fps;
        (
            BakeOptions::MOST_FRAMES,
            BakeOptions::MOST_FRAMES as f32 / length,
        )
    } else {
        (frames, fps)
    };
    let most = options.targets.clamp(2, BakeOptions::MOST_TARGETS);
    let wind = Loop::new(options, frames, fps);
    let times: Vec<f32> = (0..=frames).map(|i| i as f32 / fps).collect();
    // A plant the wind does not move: no targets.
    let still = || Bake {
        times: times.clone(),
        weights: vec![Vec::new(); frames + 1],
        targets: levels
            .iter()
            .map(|level| vec![Vec::new(); level.parts.len()])
            .collect(),
        error: 0.0,
        worst: 0.0,
    };
    let Some(full) = levels.first() else {
        return still();
    };

    // The motions of a spread of vertices, as many from each level: one row per keyframe.
    let mut rows: Vec<Vec<f32>> = vec![Vec::new(); frames];
    let mut moved = vec![Vec3::ZERO; frames];
    for level in levels {
        let step = (level.vertex_count() * levels.len())
            .div_ceil(BakeOptions::SAMPLES)
            .max(1);
        let mut index = 0usize;
        for part in &level.parts {
            let m = &part.mesh;
            for i in 0..m.positions.len() {
                // Every `step`-th vertex, counted over the whole level and scattered within
                // each stretch of `step`, so that a mesh built in a rhythm is not met in it.
                let pick = (index / step).wrapping_mul(2_654_435_761) % step;
                if index % step == pick {
                    wind.of(
                        &full.wind,
                        full.height,
                        Vec3::from_array(m.positions[i]),
                        Vec3::from_array(m.normals[i]),
                        m.wind[i],
                        m.limb[i],
                        &mut moved,
                    );
                    for (row, offset) in rows.iter_mut().zip(&moved) {
                        row.extend_from_slice(&offset.to_array());
                    }
                }
                index += 1;
            }
        }
    }
    let samples = rows.first().map_or(0, |row| row.len() / 3);
    if samples == 0 || rows.iter().flatten().all(|v| *v == 0.0) {
        return still();
    }

    // Where every vertex is on average over the loop goes into a target of its own, the
    // last, which is on all the time. The other targets hold the motion about it.
    let mut mean = vec![0.0f64; samples * 3];
    for row in &rows {
        for (sum, value) in mean.iter_mut().zip(row) {
            *sum += *value as f64;
        }
    }
    for row in &mut rows {
        for (value, sum) in row.iter_mut().zip(&mean) {
            *value -= (*sum / frames as f64) as f32;
        }
    }

    // What the keyframes have in common: the largest eigenvectors of their products.
    let mut products = vec![0.0f64; frames * frames];
    for a in 0..frames {
        for b in a..frames {
            let dot: f64 = rows[a]
                .iter()
                .zip(&rows[b])
                .map(|(x, y)| *x as f64 * *y as f64)
                .sum();
            products[a * frames + b] = dot;
            products[b * frames + a] = dot;
        }
    }
    let (values, vectors) = eigen(&mut products, frames);
    let mut order: Vec<usize> = (0..frames).collect();
    order.sort_by(|a, b| values[*b].total_cmp(&values[*a]));
    // As many as it takes to come close, and no more than asked for.
    let allowed = BakeOptions::CLOSE * BakeOptions::CLOSE * (frames * samples) as f64;
    let mut left: f64 = values.iter().map(|v| v.max(0.0)).sum();
    let mut movers = 0;
    while movers < (most - 1).min(frames) && left > allowed {
        left -= values[order[movers]].max(0.0);
        movers += 1;
    }
    // One column per moving target: how far along it the plant is at every keyframe.
    // A viewer may hold a weight between 0 and 1 (Blender does), so each column is
    // spread over that range, and what that takes off goes into the last target.
    let mut along: Vec<Vec<f32>> = Vec::with_capacity(movers);
    let mut lowest: Vec<f32> = Vec::with_capacity(movers);
    let mut spans: Vec<f32> = Vec::with_capacity(movers);
    for &k in &order[..movers] {
        let column: Vec<f32> = (0..frames)
            .map(|i| vectors[i * frames + k] as f32)
            .collect();
        let low = column.iter().copied().fold(f32::MAX, f32::min);
        let high = column.iter().copied().fold(f32::MIN, f32::max);
        along.push(column);
        lowest.push(low);
        spans.push((high - low).max(f32::MIN_POSITIVE));
    }
    let count = movers + 1;

    // Every vertex's share of every target: its motion about its mean place times the
    // target's column (the columns are at right angles to each other, and one long).
    let mut squares = 0.0f64;
    let mut worst = 0.0f32;
    let mut counted = 0usize;
    let mut targets = Vec::with_capacity(levels.len());
    for level in levels {
        let mut of_level = Vec::with_capacity(level.parts.len());
        for part in &level.parts {
            let m = &part.mesh;
            let vertices = m.positions.len();
            let mut of_part = vec![vec![[0.0f32; 3]; vertices]; count];
            let work = |range: std::ops::Range<usize>| {
                let mut moved = vec![Vec3::ZERO; frames];
                let mut shares = vec![[0.0f32; 3]; count * range.len()];
                let (mut squares, mut worst) = (0.0f64, 0.0f32);
                for (n, i) in range.clone().enumerate() {
                    wind.of(
                        &full.wind,
                        full.height,
                        Vec3::from_array(m.positions[i]),
                        Vec3::from_array(m.normals[i]),
                        m.wind[i],
                        m.limb[i],
                        &mut moved,
                    );
                    let mean = moved.iter().sum::<Vec3>() / frames as f32;
                    let own = &mut shares[n * count..(n + 1) * count];
                    let mut always = mean;
                    for k in 0..movers {
                        let mut share = Vec3::ZERO;
                        for (place, offset) in along[k].iter().zip(&moved) {
                            share += (*offset - mean) * *place;
                        }
                        always += share * lowest[k];
                        own[k] = (share * spans[k]).to_array();
                    }
                    own[movers] = always.to_array();
                    for (f, offset) in moved.iter().enumerate() {
                        let mut baked = always;
                        for k in 0..movers {
                            baked +=
                                Vec3::from_array(own[k]) * ((along[k][f] - lowest[k]) / spans[k]);
                        }
                        let off = (baked - *offset).length();
                        squares += (off * off) as f64;
                        worst = worst.max(off);
                    }
                }
                (range, shares, squares, worst)
            };
            for (range, shares, more, most) in in_chunks(vertices, work) {
                for (n, i) in range.enumerate() {
                    for k in 0..count {
                        of_part[k][i] = shares[n * count + k];
                    }
                }
                squares += more;
                worst = worst.max(most);
            }
            counted += vertices * frames;
            of_level.push(of_part);
        }
        targets.push(of_level);
    }

    let mut weights: Vec<Vec<f32>> = (0..frames)
        .map(|f| {
            (0..movers)
                .map(|k| ((along[k][f] - lowest[k]) / spans[k]).clamp(0.0, 1.0))
                .chain([1.0])
                .collect()
        })
        .collect();
    weights.push(weights[0].clone());
    Bake {
        times,
        weights,
        targets,
        error: (squares / counted.max(1) as f64).sqrt() as f32,
        worst,
    }
}

/// Runs `work` over `0..count` in stretches, on every core where there are threads and
/// enough to do, and returns what each stretch gave, in order.
fn in_chunks<R: Send>(count: usize, work: impl Fn(std::ops::Range<usize>) -> R + Sync) -> Vec<R> {
    const WORTH_A_THREAD: usize = 2048;
    let threads = if cfg!(target_family = "wasm") {
        1
    } else {
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(count / WORTH_A_THREAD)
            .max(1)
    };
    if threads == 1 {
        return vec![work(0..count)];
    }
    let size = count.div_ceil(threads);
    let ranges: Vec<_> = (0..threads)
        .map(|t| (t * size).min(count)..((t + 1) * size).min(count))
        .collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = ranges
            .into_iter()
            .map(|range| {
                let work = &work;
                scope.spawn(move || work(range))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a baking thread panicked"))
            .collect()
    })
}

/// The eigenvalues and eigenvectors of the symmetric `n` by `n` matrix `a` (row by row),
/// by Jacobi's turns: `vectors[i * n + k]` is row `i` of the `k`-th vector. `a` is used
/// up.
fn eigen(a: &mut [f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0f64; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    let scale: f64 = (0..n).map(|i| a[i * n + i].abs()).sum::<f64>().max(1e-300);
    for _sweep in 0..60 {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                off += a[p * n + q] * a[p * n + q];
            }
        }
        if off.sqrt() <= 1e-14 * scale {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq.abs() <= 1e-300 {
                    continue;
                }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k * n + p], a[k * n + q]);
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p * n + k], a[q * n + k]);
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    ((0..n).map(|i| a[i * n + i]).collect(), v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigen_finds_the_vectors_of_a_small_matrix() {
        // [[2, 1], [1, 2]] has the values 1 and 3.
        let mut a = vec![2.0, 1.0, 1.0, 2.0];
        let (values, vectors) = eigen(&mut a, 2);
        let mut sorted = values.clone();
        sorted.sort_by(f64::total_cmp);
        assert!((sorted[0] - 1.0).abs() < 1e-12 && (sorted[1] - 3.0).abs() < 1e-12);
        // Each vector times the matrix is the vector times its value.
        let m = [2.0, 1.0, 1.0, 2.0];
        for k in 0..2 {
            let (x, y) = (vectors[k], vectors[2 + k]);
            assert!((m[0] * x + m[1] * y - values[k] * x).abs() < 1e-12);
            assert!((m[2] * x + m[3] * y - values[k] * y).abs() < 1e-12);
        }
    }

    #[test]
    fn a_plant_that_follows_the_wind_packs_a_negative_rate() {
        let response = WindResponse {
            bend: 0.1,
            sway: 0.2,
            flutter: 0.01,
            rate: 0.8,
            limbs: false,
        };
        let packed = pack(&response, 2.0, [0.5, 0.25, 1.0, 0.75], [0.0; 6]);
        assert_eq!(packed[0], [1.0, 0.1 * 2.0 * 0.25]);
        assert_eq!(packed[1], [0.25 * 0.4, 0.01]);
        assert_eq!(packed[2], [0.75, -0.8]);
    }
}
