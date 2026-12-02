//! Procedural textures: bark, leaves, grass blades, petals, blossoms and fruit skins,
//! each with a matching normal map. Pure CPU, no engine types, so the exporter and the
//! viewer share them.

use bevy::math::Vec2;
use serde::{Deserialize, Serialize};

use crate::rng::{fbm, noise};

/// Colour as sRGB components in `[0, 1]`.
pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafShape {
    Ovate,
    Lanceolate,
    Round,
    Oak,
    Maple,
    /// A sprig of conifer needles.
    Needles,
    /// A feather-shaped palm frond with long narrow leaflets.
    PalmFrond,
    /// A fern frond: wide at the base, tapering to the tip.
    FernFrond,
}

impl LeafShape {
    pub const BROAD: [LeafShape; 5] = [
        LeafShape::Ovate,
        LeafShape::Lanceolate,
        LeafShape::Round,
        LeafShape::Oak,
        LeafShape::Maple,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LeafShape::Ovate => "Ovate",
            LeafShape::Lanceolate => "Lanceolate",
            LeafShape::Round => "Round",
            LeafShape::Oak => "Oak (lobed)",
            LeafShape::Maple => "Maple",
            LeafShape::Needles => "Needles",
            LeafShape::PalmFrond => "Palm frond",
            LeafShape::FernFrond => "Fern frond",
        }
    }

    /// Width of the leaf card divided by its length.
    pub fn aspect(self) -> f32 {
        match self {
            LeafShape::Ovate => 0.62,
            LeafShape::Lanceolate => 0.3,
            LeafShape::Round => 0.95,
            LeafShape::Oak => 0.62,
            LeafShape::Maple => 1.0,
            LeafShape::Needles => 0.55,
            LeafShape::PalmFrond => 0.42,
            LeafShape::FernFrond => 0.42,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarkStyle {
    /// Deep vertical furrows (oak, most broadleaf trees).
    Furrowed,
    /// Smooth, slightly mottled (young stems, bushes, flower stalks).
    Smooth,
    /// Pale with dark horizontal marks.
    Birch,
    /// Horizontal leaf-scar rings (palms).
    Ringed,
    /// Flaky plates (pines).
    Scaly,
}

impl BarkStyle {
    pub const ALL: [BarkStyle; 5] = [
        BarkStyle::Furrowed,
        BarkStyle::Smooth,
        BarkStyle::Birch,
        BarkStyle::Ringed,
        BarkStyle::Scaly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BarkStyle::Furrowed => "Furrowed",
            BarkStyle::Smooth => "Smooth",
            BarkStyle::Birch => "Birch",
            BarkStyle::Ringed => "Ringed",
            BarkStyle::Scaly => "Scaly",
        }
    }
}

/// Everything needed to draw one texture. Two equal specs give identical images, which
/// is what the viewer's texture cache relies on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TextureSpec {
    Bark {
        style: BarkStyle,
        color: Rgb,
        seed: u32,
    },
    /// `spray` > 1 draws that many leaves on a twig instead of a single leaf.
    Leaf {
        shape: LeafShape,
        color: Rgb,
        accent: Rgb,
        spray: u32,
    },
    /// Left half: a fresh blade; right half: a dry one.
    Blade {
        base: Rgb,
        tip: Rgb,
        dry: Rgb,
    },
    Petal {
        color: Rgb,
        inner: Rgb,
        pointed: f32,
    },
    Blossom {
        color: Rgb,
        centre: Rgb,
        petals: u32,
    },
    Fruit {
        color: Rgb,
        blush: Rgb,
    },
    Centre {
        color: Rgb,
    },
}

impl TextureSpec {
    /// Whether the alpha channel cuts out a silhouette.
    pub fn masked(&self) -> bool {
        matches!(
            self,
            TextureSpec::Leaf { .. } | TextureSpec::Petal { .. } | TextureSpec::Blossom { .. }
        )
    }

    /// Whether the image repeats seamlessly.
    pub fn tiles(&self) -> bool {
        matches!(self, TextureSpec::Bark { .. } | TextureSpec::Fruit { .. })
    }

    pub fn name(&self) -> &'static str {
        match self {
            TextureSpec::Bark { .. } => "bark",
            TextureSpec::Leaf { .. } => "leaf",
            TextureSpec::Blade { .. } => "blade",
            TextureSpec::Petal { .. } => "petal",
            TextureSpec::Blossom { .. } => "blossom",
            TextureSpec::Fruit { .. } => "fruit",
            TextureSpec::Centre { .. } => "centre",
        }
    }
}

/// A rendered texture: sRGB colour with alpha, and a tangent-space normal map
/// (OpenGL / glTF convention, green up).
#[derive(Clone, Debug)]
pub struct TextureData {
    pub size: u32,
    pub rgba: Vec<u8>,
    pub normal: Vec<u8>,
    pub masked: bool,
    pub tiles: bool,
}

struct Texel {
    color: Rgb,
    alpha: f32,
    height: f32,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix3(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

fn scale3(a: Rgb, s: f32) -> Rgb {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance from `p` to the segment `a b`, and how far along it the closest point is.
fn segment(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((p - (a + ab * t)).length(), t)
}

pub fn render(spec: &TextureSpec, size: u32) -> TextureData {
    let size = size.clamp(16, 2048);
    let n = (size * size) as usize;
    let mut rgba = vec![0u8; n * 4];
    let mut heights = vec![0f32; n];
    let inv = 1.0 / size as f32;
    for y in 0..size {
        for x in 0..size {
            let uv = Vec2::new((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv);
            let texel = shade(spec, uv, inv);
            let i = (y * size + x) as usize;
            for c in 0..3 {
                rgba[i * 4 + c] = (texel.color[c].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
            rgba[i * 4 + 3] = (texel.alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            heights[i] = texel.height;
        }
    }
    let tiles = spec.tiles();
    let strength = match spec {
        TextureSpec::Bark { .. } => 5.0,
        TextureSpec::Centre { .. } => 3.0,
        _ => 1.6,
    };
    let normal = normal_map(&heights, size, tiles, strength);
    TextureData {
        size,
        rgba,
        normal,
        masked: spec.masked(),
        tiles,
    }
}

fn normal_map(heights: &[f32], size: u32, wrap: bool, strength: f32) -> Vec<u8> {
    let s = size as i32;
    let at = |x: i32, y: i32| -> f32 {
        let (x, y) = if wrap {
            (x.rem_euclid(s), y.rem_euclid(s))
        } else {
            (x.clamp(0, s - 1), y.clamp(0, s - 1))
        };
        heights[(y * s + x) as usize]
    };
    // Slopes are measured per texture, not per texel, so the result looks the same at
    // every resolution.
    let scale = strength * size as f32 / 256.0;
    let mut out = vec![0u8; heights.len() * 4];
    for y in 0..s {
        for x in 0..s {
            let dx = (at(x + 1, y) - at(x - 1, y)) * scale;
            let dy = (at(x, y + 1) - at(x, y - 1)) * scale;
            let len = (dx * dx + dy * dy + 1.0).sqrt();
            let n = [-dx / len, dy / len, 1.0 / len];
            let i = ((y * s + x) * 4) as usize;
            for c in 0..3 {
                out[i + c] = ((n[c] * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
            out[i + 3] = 255;
        }
    }
    out
}

fn shade(spec: &TextureSpec, uv: Vec2, texel: f32) -> Texel {
    match *spec {
        TextureSpec::Bark { style, color, seed } => bark(style, color, seed, uv),
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } => leaf(shape, color, accent, spray, uv, texel),
        TextureSpec::Blade { base, tip, dry } => blade(base, tip, dry, uv),
        TextureSpec::Petal {
            color,
            inner,
            pointed,
        } => petal(color, inner, pointed, uv, texel),
        TextureSpec::Blossom {
            color,
            centre,
            petals,
        } => blossom(color, centre, petals, uv, texel),
        TextureSpec::Fruit { color, blush } => fruit(color, blush, uv),
        TextureSpec::Centre { color } => centre(color, uv),
    }
}

fn bark(style: BarkStyle, color: Rgb, seed: u32, uv: Vec2) -> Texel {
    let fine = fbm(uv, (24, 24), 3, seed + 7);
    let (height, shade) = match style {
        BarkStyle::Furrowed => {
            let n = fbm(uv, (7, 2), 4, seed);
            let ridge = 1.0 - (2.0 * n - 1.0).abs();
            let h = ridge.powf(1.6) * 0.85 + fine * 0.15;
            (h, 0.35 + 0.9 * h)
        }
        BarkStyle::Smooth => {
            let n = fbm(uv, (5, 3), 3, seed);
            (n * 0.3 + fine * 0.1, 0.8 + 0.35 * n)
        }
        BarkStyle::Birch => {
            let marks = smoothstep(0.6, 0.68, fbm(uv, (3, 22), 3, seed));
            let patches = smoothstep(0.66, 0.74, fbm(uv, (2, 3), 3, seed + 31));
            let dark = (marks + patches).min(1.0);
            (
                1.0 - dark * 0.8 + fine * 0.1,
                mix(0.9 + 0.2 * fine, 0.16, dark),
            )
        }
        BarkStyle::Ringed => {
            let wobble = 0.04 * (noise(Vec2::new(uv.x * 6.0, 0.0), (6, 1), seed) - 0.5);
            let ring = ((uv.y + wobble) * 6.0).rem_euclid(1.0);
            let fibre = fbm(uv, (40, 3), 2, seed + 3);
            let h = ring.powf(0.6) * 0.8 + fibre * 0.2;
            (h, 0.5 + 0.6 * h)
        }
        BarkStyle::Scaly => {
            let n = fbm(uv, (5, 9), 3, seed);
            let plate = smoothstep(0.0, 0.22, (2.0 * n - 1.0).abs());
            let h = plate * 0.8 + fine * 0.2;
            (h, 0.35 + 0.8 * h)
        }
    };
    // A touch of colour variation keeps large trunks from looking flat.
    let tint = fbm(uv, (3, 3), 2, seed + 91) - 0.5;
    let c = [
        color[0] * shade * (1.0 + tint * 0.16),
        color[1] * shade,
        color[2] * shade * (1.0 - tint * 0.16),
    ];
    Texel {
        color: c,
        alpha: 1.0,
        height,
    }
}

/// Signed distance-like measure (positive inside, in leaf lengths) and the distance to
/// the nearest vein for the leaf outline `shape`. `p.x` runs across the leaf from -1 to 1,
/// `p.y` from the base (0) to the tip (1).
fn leaf_outline(shape: LeafShape, p: Vec2) -> (f32, f32) {
    let aspect = shape.aspect();
    // The same point with equal scale on both axes.
    let q = Vec2::new(p.x * aspect * 0.5, p.y);
    let stalk = 0.07;
    let petiole = segment(q, Vec2::ZERO, Vec2::new(0.0, stalk + 0.03)).0;
    let s = ((p.y - stalk) / (1.0 - stalk)).clamp(0.0, 1.0);
    let side_veins = |count: f32, slant: f32| -> f32 {
        let k = (s - p.x.abs() * slant) * count;
        (k - k.round()).abs() / count
    };
    let profile = |half_width: f32, veins: f32| -> (f32, f32) {
        let d = (half_width - p.x.abs()) * aspect * 0.5;
        let d = if p.y < stalk { -1.0 } else { d };
        (d.max(0.012 - petiole), veins.min(q.x.abs()))
    };
    match shape {
        LeafShape::Ovate => {
            let hw = 0.92
                * (std::f32::consts::PI * s.powf(0.68))
                    .sin()
                    .max(0.0)
                    .powf(0.85);
            profile(hw, side_veins(8.0, 0.32))
        }
        LeafShape::Lanceolate => {
            let hw = 0.9
                * (std::f32::consts::PI * s.powf(0.8))
                    .sin()
                    .max(0.0)
                    .powf(0.9);
            profile(hw, side_veins(11.0, 0.12))
        }
        LeafShape::Round => {
            let hw = 0.95 * (1.0 - (2.0 * s - 1.0).powi(2)).max(0.0).powf(0.45);
            profile(hw, side_veins(6.0, 0.45))
        }
        LeafShape::Oak => {
            let lobes = 0.74 + 0.26 * (s * std::f32::consts::TAU * 4.0 + 2.4).cos();
            let hw = 0.95
                * (std::f32::consts::PI * s.powf(0.85))
                    .sin()
                    .max(0.0)
                    .powf(0.6)
                * lobes;
            profile(hw, side_veins(4.0, 0.3))
        }
        LeafShape::Maple => {
            let c = Vec2::new(0.0, 0.42);
            let r = (q - c).length();
            let theta = q.x.atan2(q.y - c.y);
            let lobe = (theta * 2.5).cos().abs();
            let radius = 0.5 * (0.4 + 0.6 * lobe.powf(0.75)) * (1.0 - 0.12 * (theta.abs() / 3.2));
            let ray = (theta * 2.5 / std::f32::consts::PI).round() * std::f32::consts::PI / 2.5;
            let vein = (r * (theta - ray).sin()).abs();
            ((radius - r).max(0.012 - petiole), vein)
        }
        LeafShape::Needles => pinnate(q, aspect, 24.0, 0.035, 0.16, 0.012, |t| {
            0.75 + 0.25 * (t * 9.0).sin()
        }),
        LeafShape::PalmFrond => pinnate(q, aspect, 22.0, 0.02, 0.2, 0.019, |t| {
            (std::f32::consts::PI * (0.12 + 0.86 * t)).sin().powf(0.5)
        }),
        LeafShape::FernFrond => pinnate(q, aspect, 15.0, 0.02, 0.07, 0.027, |t| {
            (1.0 - t).powf(0.75) * smoothstep(0.0, 0.12, t) + 0.05
        }),
    }
}

/// A central rib with `count` leaflets on each side. `forward` is how far each leaflet
/// tip leans towards the frond tip, `width` the leaflet half-width, `length` the leaflet
/// length profile along the frond (0 base, 1 tip).
fn pinnate(
    q: Vec2,
    aspect: f32,
    count: f32,
    rib: f32,
    forward: f32,
    width: f32,
    length: impl Fn(f32) -> f32,
) -> (f32, f32) {
    let reach = aspect * 0.5 * 0.96;
    let rib_d = segment(q, Vec2::ZERO, Vec2::new(0.0, 0.97)).0;
    let mut best = rib * 0.5 * (1.0 - q.y * 0.7) - rib_d;
    let mut vein = rib_d;
    let x = q.x.abs();
    // Only the leaflets near this height can cover the point.
    let centre = (q.y * count).floor();
    let span = (forward * count).ceil() + 1.0;
    let mut i = (centre - span).max(1.0);
    while i <= (centre + 1.0).min(count) {
        let t = i / (count + 1.0);
        let len = reach * length(t);
        let a = Vec2::new(0.0, t * 0.95);
        let b = Vec2::new(len, t * 0.95 + forward * (0.6 + 0.4 * length(t)));
        let (d, along) = segment(Vec2::new(x, q.y), a, b);
        let w = width
            * (std::f32::consts::PI * (0.08 + 0.92 * along))
                .sin()
                .max(0.0)
                .powf(0.6);
        best = best.max(w - d);
        vein = vein.min(d);
        i += 1.0;
    }
    (best, vein)
}

/// Width over length of a leaf card with `spray` leaves of `shape` on it.
pub fn leaf_card_aspect(shape: LeafShape, spray: u32) -> f32 {
    if spray > 1 {
        SPRAY_ASPECT
    } else {
        shape.aspect()
    }
}

const SPRAY_ASPECT: f32 = 0.9;

/// Several leaves on a twig: pairs up the stalk and one at the tip.
fn spray_outline(shape: LeafShape, count: u32, p: Vec2) -> (f32, f32) {
    let q = Vec2::new(p.x * SPRAY_ASPECT * 0.5, p.y);
    let twig_top = 0.6;
    let twig = segment(q, Vec2::ZERO, Vec2::new(0.0, twig_top)).0;
    let mut best = 0.011 - twig;
    let mut vein = f32::MAX;
    let aspect = shape.aspect();
    let side_count = count.saturating_sub(1).max(1);
    for i in 0..count {
        let (base, dir, len) = if i == 0 {
            (Vec2::new(0.0, twig_top), Vec2::Y, 0.4)
        } else {
            let k = (i - 1) as f32;
            let t = 0.12 + 0.48 * (k / side_count as f32);
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let lean = 0.95 - 0.25 * (k / side_count as f32);
            (
                Vec2::new(0.0, t),
                Vec2::new(sign * lean.sin(), lean.cos()),
                0.4 - 0.05 * (k % 3.0),
            )
        };
        let rel = q - base;
        let along = rel.dot(dir) / len;
        let across = (rel.x * dir.y - rel.y * dir.x) / len;
        let local = Vec2::new(across / (aspect * 0.5), along);
        if !(0.0..=1.0).contains(&local.y) || local.x.abs() > 1.0 {
            continue;
        }
        let (d, v) = leaf_outline(shape, local);
        if d * len > best {
            best = d * len;
            vein = v * len;
        }
    }
    (best, vein.min(twig + 0.004))
}

fn leaf(shape: LeafShape, color: Rgb, accent: Rgb, spray: u32, uv: Vec2, texel: f32) -> Texel {
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let (d, vein) = if spray > 1 {
        spray_outline(shape, spray.min(9), p)
    } else {
        leaf_outline(shape, p)
    };
    let alpha = smoothstep(-texel, texel, d);
    let vein_line = 1.0 - smoothstep(0.002, 0.012, vein);
    let mottle = fbm(uv, (9, 9), 3, 17);
    let edge = 1.0 - smoothstep(0.0, 0.07, d);
    let mut c = scale3(color, 0.82 + 0.36 * mottle);
    c = mix3(
        c,
        accent,
        (edge * 0.55 + (mottle - 0.5) * 0.5).clamp(0.0, 1.0) * 0.6,
    );
    // Veins are paler than the blade.
    c = mix3(
        c,
        [c[0] * 1.5 + 0.06, c[1] * 1.4 + 0.08, c[2] * 1.3 + 0.03],
        vein_line * 0.55,
    );
    // Pixels outside the outline keep the leaf colour so that filtering does not darken
    // the edge.
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: vein_line * 0.6 + mottle * 0.25 + (1.0 - edge) * 0.3,
    }
}

fn blade(base: Rgb, tip: Rgb, dry: Rgb, uv: Vec2) -> Texel {
    let t = 1.0 - uv.y;
    let is_dry = uv.x >= 0.5;
    let u = (uv.x * 2.0).fract();
    let streak = noise(Vec2::new(uv.x * 28.0, uv.y * 2.0), (28, 2), 5);
    let rib = 1.0 - smoothstep(0.0, 0.12, (u - 0.5).abs());
    let mut c = mix3(base, tip, smoothstep(0.0, 1.0, t));
    if is_dry {
        c = mix3(c, dry, smoothstep(0.0, 0.35, t));
    }
    c = scale3(c, 0.86 + 0.24 * streak + 0.12 * rib);
    Texel {
        color: c,
        alpha: 1.0,
        height: rib * 0.7 + streak * 0.3,
    }
}

fn petal(color: Rgb, inner: Rgb, pointed: f32, uv: Vec2, texel: f32) -> Texel {
    let x = uv.x * 2.0 - 1.0;
    let s = 1.0 - uv.y;
    let tip_power = mix(0.28, 1.1, pointed.clamp(0.0, 1.0));
    let raw = s.powf(0.5) * (1.0 - s).powf(tip_power);
    // Normalise so the widest point reaches the card edge.
    let peak_s = 0.5 / (0.5 + tip_power);
    let peak = peak_s.powf(0.5) * (1.0 - peak_s).powf(tip_power);
    // The foot of the petal keeps some width, so that it visibly joins the flower.
    let hw = (0.96 * raw / peak.max(1e-4)).max(0.2 * (1.0 - s));
    let d = (hw - x.abs()) * 0.5;
    let alpha = smoothstep(-texel, texel, d);
    let streak = noise(
        Vec2::new(x / hw.max(0.15) * 7.0 + 20.0, s * 2.0),
        (64, 4),
        3,
    );
    let mut c = mix3(inner, color, smoothstep(0.02, 0.45, s));
    c = scale3(c, 0.86 + 0.26 * streak);
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: streak * 0.5 + (1.0 - x.abs() / hw.max(0.05)).clamp(0.0, 1.0) * 0.5,
    }
}

fn blossom(color: Rgb, centre_color: Rgb, petals: u32, uv: Vec2, texel: f32) -> Texel {
    let p = uv - Vec2::splat(0.5);
    let r = p.length();
    let theta = p.y.atan2(p.x);
    let n = petals.clamp(3, 12) as f32;
    let lobe = (theta * n * 0.5).cos().abs();
    let radius = 0.47 * (0.3 + 0.7 * lobe.powf(0.45));
    let d = radius - r;
    let alpha = smoothstep(-texel, texel, d);
    let heart = 1.0 - smoothstep(0.07, 0.1, r);
    let fade = smoothstep(0.08, 0.34, r);
    let mut c = mix3(scale3(color, 0.78), color, fade);
    // The seam between neighbouring petals is a little darker.
    c = scale3(c, 0.82 + 0.18 * smoothstep(0.0, 0.35, lobe));
    let dots = noise(uv * 48.0, (48, 48), 9);
    c = mix3(c, scale3(centre_color, 0.75 + 0.5 * dots), heart);
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: heart * 0.6 + lobe * 0.4,
    }
}

fn fruit(color: Rgb, blush: Rgb, uv: Vec2) -> Texel {
    let mottle = fbm(uv, (4, 4), 3, 23);
    let speck = smoothstep(0.78, 0.9, noise(uv * 40.0, (40, 40), 41));
    // `v` runs from the stalk end (0) to the far end (1).
    let ripen = smoothstep(0.25, 0.95, uv.y * 0.6 + mottle * 0.6);
    let mut c = mix3(blush, color, ripen);
    c = scale3(c, 0.88 + 0.24 * mottle);
    c = mix3(c, [c[0] + 0.25, c[1] + 0.22, c[2] + 0.15], speck * 0.45);
    Texel {
        color: c,
        alpha: 1.0,
        height: mottle * 0.3 + speck * 0.2,
    }
}

fn centre(color: Rgb, uv: Vec2) -> Texel {
    let p = uv - Vec2::splat(0.5);
    let r = p.length() * 2.0;
    let theta = p.y.atan2(p.x);
    // Seeds packed in crossing spirals.
    let a = ((theta * 8.0 + r * 18.0).sin() * (theta * 13.0 - r * 18.0).sin()).abs();
    let bump = a.powf(0.6);
    let c = scale3(
        color,
        mix(0.55, 1.0, smoothstep(0.1, 0.9, r)) * (0.75 + 0.4 * bump),
    );
    Texel {
        color: c,
        alpha: 1.0,
        height: bump,
    }
}

/// Where on a surface its glow sits. Each kind of texture draws the patterns it has a
/// shape for and falls back to the nearest one for the rest: bark has no outline, so
/// its edges are its cracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlowPattern {
    /// No glow.
    #[default]
    Off,
    /// The whole surface, evenly.
    Whole,
    /// Leaf veins, the rib of a blade, lines along a petal, the furrows of bark.
    Veins,
    /// The outline of a leaf or petal.
    Edges,
    /// Scattered dots.
    Spots,
    /// The low places of bark: furrows, marks, the gaps between plates and rings.
    Cracks,
    /// Fading in towards the tip of a leaf, blade or petal.
    Tip,
}

impl GlowPattern {
    pub const ALL: [GlowPattern; 7] = [
        GlowPattern::Off,
        GlowPattern::Whole,
        GlowPattern::Veins,
        GlowPattern::Edges,
        GlowPattern::Spots,
        GlowPattern::Cracks,
        GlowPattern::Tip,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlowPattern::Off => "Off",
            GlowPattern::Whole => "Whole",
            GlowPattern::Veins => "Veins",
            GlowPattern::Edges => "Edges",
            GlowPattern::Spots => "Spots",
            GlowPattern::Cracks => "Cracks",
            GlowPattern::Tip => "Tip",
        }
    }

    /// Whether the pattern needs a picture; the others are one value everywhere.
    pub fn has_map(self) -> bool {
        !matches!(self, GlowPattern::Off | GlowPattern::Whole)
    }
}

/// The glow map of a texture: how much of the material's glow each texel gives off, as a
/// grey sRGB image the size of the colour texture. `None` for the patterns that are the
/// same everywhere.
///
/// It is drawn apart from [`render`] so that a plant without glow costs nothing and
/// renders exactly what it did before glow existed.
pub fn render_glow(spec: &TextureSpec, pattern: GlowPattern, size: u32) -> Option<Vec<u8>> {
    if !pattern.has_map() {
        return None;
    }
    let size = size.clamp(16, 2048);
    let inv = 1.0 / size as f32;
    let mut out = vec![255u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let uv = Vec2::new((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv);
            let glow = glow_at(spec, pattern, uv, inv).clamp(0.0, 1.0);
            // Stored in sRGB, as glTF reads emission textures.
            let encoded = if glow <= 0.003_130_8 {
                glow * 12.92
            } else {
                1.055 * glow.powf(1.0 / 2.4) - 0.055
            };
            let i = ((y * size + x) * 4) as usize;
            out[i..i + 3].fill((encoded * 255.0 + 0.5) as u8);
        }
    }
    Some(out)
}

/// Round dots of several sizes, about half of `cells` × `cells` of them; tiles.
fn dots(uv: Vec2, cells: i32, seed: u32) -> f32 {
    let p = uv * cells as f32;
    let cell = p.floor();
    let mut best = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + Vec2::new(dx as f32, dy as f32);
            let h = |k: u32| noise(c, (cells, cells), seed + k);
            if h(0) < 0.45 {
                continue;
            }
            let centre = c + Vec2::new(0.3 + 0.4 * h(1), 0.3 + 0.4 * h(2));
            let radius = 0.14 + 0.2 * h(3);
            let d = (p - centre).length();
            best = best.max(1.0 - smoothstep(radius * 0.35, radius, d));
        }
    }
    best
}

fn glow_at(spec: &TextureSpec, pattern: GlowPattern, uv: Vec2, texel: f32) -> f32 {
    use GlowPattern::*;
    match *spec {
        TextureSpec::Bark { style, color, seed } => match pattern {
            Spots => dots(uv, 7, seed + 53),
            _ => {
                // The lowest seventh or so of each style's heights: its furrows.
                let (low, high) = match style {
                    BarkStyle::Furrowed => (0.36, 0.5),
                    BarkStyle::Smooth => (0.175, 0.205),
                    BarkStyle::Birch => (0.3, 0.7),
                    BarkStyle::Ringed => (0.2, 0.42),
                    BarkStyle::Scaly => (0.1, 0.4),
                };
                1.0 - smoothstep(low, high, bark(style, color, seed, uv).height)
            }
        },
        TextureSpec::Leaf { shape, spray, .. } => {
            let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
            let (d, vein) = if spray > 1 {
                spray_outline(shape, spray.min(9), p)
            } else {
                leaf_outline(shape, p)
            };
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    // Wider than the drawn vein, with a faint light in the blade between.
                    Veins | Cracks => 0.04 + 0.96 * (1.0 - smoothstep(0.002, 0.009, vein)),
                    Edges => 1.0 - smoothstep(0.0, 0.035, d),
                    Spots => dots(uv, 9, 71),
                    _ => smoothstep(0.3, 0.95, p.y),
                }
        }
        TextureSpec::Blade { .. } => {
            let u = (uv.x * 2.0).fract();
            let across = (u - 0.5).abs();
            match pattern {
                Veins | Cracks => 1.0 - smoothstep(0.02, 0.14, across),
                Edges => smoothstep(0.3, 0.48, across),
                Spots => dots(Vec2::new(uv.x * 2.0, uv.y), 8, 83),
                _ => smoothstep(0.35, 1.0, 1.0 - uv.y),
            }
        }
        TextureSpec::Petal { pointed, .. } => {
            let x = uv.x * 2.0 - 1.0;
            let s = 1.0 - uv.y;
            let tip_power = mix(0.28, 1.1, pointed.clamp(0.0, 1.0));
            let raw = s.powf(0.5) * (1.0 - s).powf(tip_power);
            let peak_s = 0.5 / (0.5 + tip_power);
            let peak = peak_s.powf(0.5) * (1.0 - peak_s).powf(tip_power);
            let hw = (0.96 * raw / peak.max(1e-4)).max(0.2 * (1.0 - s));
            let d = (hw - x.abs()) * 0.5;
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    Veins | Cracks => {
                        // Lines that fan out from the foot and follow the outline.
                        let k = x / hw.max(0.08) * 3.5;
                        let line = (k - k.round()).abs() * hw.max(0.08) / 3.5;
                        0.05 + 0.95 * (1.0 - smoothstep(0.006, 0.03, line))
                    }
                    Edges => 1.0 - smoothstep(0.0, 0.04, d),
                    Spots => dots(uv, 7, 97),
                    _ => smoothstep(0.3, 0.95, s),
                }
        }
        TextureSpec::Blossom { petals, .. } => {
            let p = uv - Vec2::splat(0.5);
            let r = p.length();
            let theta = p.y.atan2(p.x);
            let n = petals.clamp(3, 12) as f32;
            let lobe = (theta * n * 0.5).cos().abs();
            let d = 0.47 * (0.3 + 0.7 * lobe.powf(0.45)) - r;
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    Veins | Cracks => {
                        // The middle of every petal, and the heart they meet in.
                        let step = std::f32::consts::TAU / n;
                        let middle = (theta / step).round() * step;
                        let line = (r * (theta - middle).sin()).abs();
                        let heart = 1.0 - smoothstep(0.05, 0.09, r);
                        (1.0 - smoothstep(0.004, 0.02, line)).max(heart)
                    }
                    Edges => 1.0 - smoothstep(0.0, 0.035, d),
                    Spots => dots(uv, 8, 103),
                    _ => smoothstep(0.1, 0.42, r),
                }
        }
        TextureSpec::Fruit { .. } => match pattern {
            Spots | Veins | Cracks => dots(uv, 6, 109),
            // A fruit has no outline; its far end glows instead.
            _ => smoothstep(0.25, 0.95, uv.y),
        },
        TextureSpec::Centre { .. } => {
            let p = uv - Vec2::splat(0.5);
            let r = p.length() * 2.0;
            let theta = p.y.atan2(p.x);
            match pattern {
                Edges => smoothstep(0.6, 0.95, r),
                Tip => 1.0 - smoothstep(0.1, 0.9, r),
                _ => ((theta * 8.0 + r * 18.0).sin() * (theta * 13.0 - r * 18.0).sin())
                    .abs()
                    .powf(1.5),
            }
        }
    }
}

/// All mip levels of a square RGBA image, largest first, concatenated. Alpha is nudged
/// up on the smaller levels so cut-out foliage keeps its density in the distance.
pub fn mip_chain(rgba: &[u8], size: u32, masked: bool) -> (Vec<u8>, u32) {
    let mut out = rgba.to_vec();
    let mut level = rgba.to_vec();
    let mut s = size;
    let mut count = 1;
    while s > 1 {
        let half = s / 2;
        let mut next = vec![0u8; (half * half * 4) as usize];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |dx: u32, dy: u32| {
                        level[(((y * 2 + dy) * s + x * 2 + dx) * 4 + c) as usize] as u32
                    };
                    let mut v = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4;
                    if masked && c == 3 {
                        v = (v + v / 6).min(255);
                    }
                    next[((y * half + x) * 4 + c) as usize] = v as u8;
                }
            }
        }
        out.extend_from_slice(&next);
        level = next;
        s = half;
        count += 1;
    }
    (out, count)
}
