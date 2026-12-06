//! Plants made of big arching fronds: palms (on a ringed trunk, with optional coconuts
//! or dates) and ferns (a rosette at the ground).

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::{
    Builder, FROND_KG_PER_M2, FRUIT_KG_PER_M3, FernParams, GRAVITY, Glow, Look, MaterialSpec,
    PalmParams, WindResponse, add_bark, bark_material, detailed, leaf_material,
    woody::{FRUIT_DRAG, FURTHEST, LEAF_DRAG, WIND_HZ, WIND_PRESSURE, WOOD_DRAG},
};
use crate::{
    meshdata::{Leaf, Limb, TubePoint, Wind},
    rng::Rng,
    texture::{BarkStyle, LeafShape, TextureSpec},
};

const GOLDEN_ANGLE: f32 = 2.399_963;

/// The youngest leaf of a palm is a spear: folded shut and standing straight up. It
/// opens over the time the next two take to appear.
const OPENING: f32 = 2.0;
/// The share of the living fronds, the oldest ones, that are yellowing before they die.
const YELLOWING: f32 = 0.1;
/// What a yellowing frond turns towards, and the colour of a dead one.
const YELLOW: [f32; 3] = [0.62, 0.52, 0.16];
const DEAD: [f32; 3] = [0.4, 0.31, 0.19];
/// How stiff the top of a palm's trunk is, as a share of the base. A palm trunk does not
/// thicken with age: it stiffens, from the ground up, so the young top stays soft (Rich).
const SOFT_TOP: f32 = 0.4;

/// A frond before it is built.
struct Frond {
    r: Rng,
    outward: Vec3,
    elevation: f32,
    length: f32,
    width: f32,
    droop: f32,
    /// 0 for a frond in its prime, 1 for one about to die, 2 for a dead one.
    stage: u8,
    /// How far below the top of the trunk it is attached, m.
    below: f32,
}

/// A coconut before it is built.
struct Nut {
    outward: Vec3,
    size: f32,
    ring: f32,
    jitter: f32,
}

pub(crate) fn build_palm(
    p: &PalmParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let a = rng.f32() * TAU;
    let lean = Vec3::new(a.cos(), 0.0, a.sin());
    let segments = detailed(10.0, detail, 4);
    let aspect = LeafShape::PalmFrond.aspect();

    // The crown first: the trunk bends under what it carries. A palm makes one leaf at
    // a time at its tip. Each starts as a spear, opens, is pushed outwards and down by
    // the younger ones, yellows and dies; so a crown shows every age at once, the
    // youngest standing in the middle and the oldest hanging below.
    let living = p.fronds.max(1);
    let mut fronds: Vec<Frond> = (0..living)
        .map(|i| {
            let mut r = rng.fork();
            let age = (i as f32 + r.f32() * 0.5) / living as f32;
            let az = i as f32 * GOLDEN_ANGLE + r.signed() * 0.2;
            let elevation = 1.25 - 1.75 * age + r.signed() * 0.12;
            let length = p.frond_length * (0.7 + 0.3 * (age * 3.0).min(1.0)) * r.range(0.88, 1.08);
            let droop = p.frond_droop * (0.55 + 0.6 * age) * r.range(0.85, 1.15);
            let open = (age * living as f32 / OPENING).clamp(0.0, 1.0);
            let open = open * open * (3.0 - 2.0 * open);
            Frond {
                r,
                outward: Vec3::new(az.cos(), 0.0, az.sin()),
                elevation: 1.5 + (elevation - 1.5) * open,
                length,
                width: length * aspect * (0.14 + 0.86 * open),
                droop: droop * open,
                stage: (age > 1.0 - (YELLOWING + p.withered.max(0.0)).min(0.9) && living > 4) as u8,
                below: 0.0,
            }
        })
        .collect();
    let nuts: Vec<Nut> = (0..p.coconuts)
        .map(|c| {
            let mut r = rng.fork();
            let az = c as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
            Nut {
                outward: Vec3::new(az.cos(), 0.0, az.sin()),
                size: p.coconut_size * r.range(0.85, 1.1),
                ring: (c / 6) as f32,
                jitter: r.f32(),
            }
        })
        .collect();
    // Dead fronds hang against the trunk below the living ones, dry and shrunken.
    let step = p.height / segments as f32;
    for i in 0..p.dead_fronds {
        let mut r = rng.fork();
        let az = (living + i) as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
        let length = p.frond_length * r.range(0.7, 0.95);
        fronds.push(Frond {
            outward: Vec3::new(az.cos(), 0.0, az.sin()),
            elevation: -0.75 - 0.5 * r.f32(),
            length,
            width: length * aspect * 0.55,
            droop: p.frond_droop.min(1.0) * r.range(0.3, 0.6),
            stage: 2,
            below: step * 0.8 * (i as f32 + r.f32()) / p.dead_fronds as f32,
            r,
        });
    }

    let frond_area: f32 = fronds.iter().map(|f| f.length * f.width).sum();
    let nut_volume = |n: &Nut| 4.0 / 3.0 * std::f32::consts::PI * 0.5 * 0.58 * 0.5 * n.size.powi(3);
    let crown_mass =
        frond_area * FROND_KG_PER_M2 + nuts.iter().map(nut_volume).sum::<f32>() * FRUIT_KG_PER_M3;
    let crown_drag = frond_area * LEAF_DRAG
        + nuts
            .iter()
            .map(|n| std::f32::consts::FRAC_PI_4 * n.size * n.size * FRUIT_DRAG)
            .sum::<f32>();

    // Trunk: as it grew, leaning one way and straightening up towards the crown.
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let offset = p.trunk_curve * p.height * (1.6 * t - 0.6 * t * t) * t;
            TubePoint {
                pos: Vec3::Y * p.height * t + lean * offset,
                radius: p.trunk_radius * (0.82 + 0.5 * (-t * 9.0).exp() + 0.12 * t.powi(6)),
                // The trunk only leans; each frond swings on its own from where it joins.
                sway: 0.0,
                limb: Limb::ZERO,
            }
        })
        .collect();
    // How easily each stretch of the trunk bends, 1 / (E·I), per N·m of moment.
    let give: Vec<f32> = trunk
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let t = i as f32 / segments as f32;
            p.wood.curvature(1.0, point.radius) / (1.0 + (SOFT_TOP - 1.0) * t)
        })
        .collect();
    // The weight of each stretch of trunk, at its upper joint, and of the crown.
    let mut weights: Vec<f32> = (0..trunk.len())
        .map(|i| {
            if i == 0 {
                return 0.0;
            }
            let (a, b) = (trunk[i - 1], trunk[i]);
            let r = 0.5 * (a.radius + b.radius);
            std::f32::consts::PI * r * r * (b.pos - a.pos).length() * p.wood.density
        })
        .collect();
    let trunk_mass: f32 = weights.iter().sum();
    *weights.last_mut().unwrap() += crown_mass;
    // A leaning trunk bends further over under its own weight and the crown's: each
    // stretch turns by the moment of all that hangs out beyond it, M / (E·I).
    let over = |a: Vec3, b: Vec3| (b - a).dot(lean);
    let turns: Vec<f32> = (0..trunk.len())
        .map(|i| {
            let moment: f32 = (i + 1..trunk.len())
                .map(|j| GRAVITY * weights[j] * over(trunk[i].pos, trunk[j].pos))
                .sum();
            (moment.max(0.0) * give[i] * step).min(0.3)
        })
        .collect();
    let across = Vec3::Y.cross(lean);
    let mut turned = 0.0;
    let stretches: Vec<Vec3> = trunk.windows(2).map(|w| w[1].pos - w[0].pos).collect();
    for (i, along) in stretches.into_iter().enumerate() {
        turned += turns[i];
        trunk[i + 1].pos = trunk[i].pos + bevy::math::Quat::from_axis_angle(across, turned) * along;
    }

    // Wind: the crown catches it at the top and the trunk along its length. The trunk
    // bends as a beam fixed in the ground; how far its top moves is the plant's lean.
    let forces: Vec<f32> = (0..trunk.len())
        .map(|i| {
            let side = if i == 0 {
                0.0
            } else {
                let (a, b) = (trunk[i - 1], trunk[i]);
                (a.radius + b.radius) * (b.pos - a.pos).length() * WOOD_DRAG
            };
            let crown = if i + 1 == trunk.len() {
                crown_drag
            } else {
                0.0
            };
            WIND_PRESSURE * (side + crown)
        })
        .collect();
    let (mut tilt, mut moved) = (0.0f32, 0.0f32);
    for i in 0..trunk.len() - 1 {
        let moment: f32 = (i + 1..trunk.len())
            .map(|j| forces[j] * (trunk[j].pos.y - trunk[i].pos.y))
            .sum();
        tilt += moment * give[i] * step;
        moved += tilt * step;
    }
    let far = FURTHEST * p.height;
    let moved = far * (moved / far).tanh();
    // How fast it swings: the crown and part of the trunk on the spring of the trunk.
    let force: f32 = forces.iter().sum();
    let spring = force / moved.max(1e-6);
    let hz = (spring / (crown_mass + 0.24 * trunk_mass).max(1e-3)).sqrt() / TAU;

    let rough = add_bark(&p.wood, &mut trunk, p.height);
    out.part("bark", || {
        bark_material(BarkStyle::Ringed, p.bark_color, seed)
    })
    .tube_sunk(
        &trunk,
        &rough,
        detailed(10.0, detail, 5),
        Vec2::new(2.0, 1.0 / (TAU * p.trunk_radius).max(0.05)),
        0.0,
        0.0,
        p.wood.sink,
    );
    let n = trunk.len();
    let top = trunk[n - 1].pos;
    let axis = (trunk[n - 1].pos - trunk[n - 2].pos).normalize_or(Vec3::Y);

    // No frond swings further than this; the sway weights are shares of it.
    let widest = FURTHEST * p.frond_length * 1.08;
    for mut f in fronds {
        let dir = f.outward * f.elevation.cos() + Vec3::Y * f.elevation.sin();
        let normal = Vec3::Y * f.elevation.cos() - f.outward * f.elevation.sin();
        let mass = f.length * f.width * FROND_KG_PER_M2;
        // Sag: a frond hangs from its midrib, a tapering beam as thick as its load
        // needs. Its weight, half its length out, curves it down over its whole length;
        // a frond that already hangs is not bent any further.
        let moment = GRAVITY * mass * 0.5 * f.length * f.elevation.cos().abs();
        let midrib = p.wood.radius_for(moment).max(f.length * 0.004);
        let room = (dir.angle_between(Vec3::NEG_Y) - f.droop.max(0.0)).max(0.0) * 0.8;
        let sag = (p.wood.curvature(moment, midrib) * f.length * 0.5).min(room);
        // Swing: the wind pushes on the whole frond and bends the same midrib, which
        // thins towards the tip.
        let push = WIND_PRESSURE * f.length * f.width * LEAF_DRAG;
        let steps = 8;
        let ds = f.length / steps as f32;
        let (mut tilt, mut swing) = (0.0f32, 0.0f32);
        for k in 0..steps {
            let s = (k as f32 + 0.5) / steps as f32;
            let moment = push * f.length * 0.5 * (1.0 - s) * (1.0 - s);
            tilt += p.wood.curvature(moment, midrib * (1.0 - 0.7 * s)) * ds;
            swing += tilt * ds;
        }
        let far = FURTHEST * f.length;
        let swing = far * (swing / far).tanh();
        let (name, color, accent) = match f.stage {
            0 => ("fronds", p.frond_color, p.frond_accent),
            1 => (
                "old fronds",
                mix(p.frond_color, YELLOW, 0.6),
                mix(p.frond_accent, YELLOW, 0.85),
            ),
            _ => ("dead fronds", DEAD, mix(DEAD, YELLOW, 0.25)),
        };
        out.part(name, || {
            leaf_material(LeafShape::PalmFrond, color, accent, 1)
        })
        .leaf(&Leaf {
            // Fronds grow out of the top of the trunk, from inside it.
            base: top - axis * f.below + f.outward * p.trunk_radius * 0.3,
            dir,
            normal,
            length: f.length,
            width: f.width,
            bend: -(f.droop + sag),
            fold: 0.3,
            segments: detailed(8.0, detail, 3),
            wind: Wind::new(0.0, if f.stage == 2 { 0.4 } else { 0.7 }, f.r.f32()),
            sway_gain: swing / widest,
            floor: Some(p.height * 0.15),
            ..Leaf::default()
        });
    }

    // Coconuts (or dates, when small and many) tucked under the crown.
    for nut in &nuts {
        let (outward, size, ring) = (nut.outward, nut.size, nut.ring);
        let centre = top + outward * (p.trunk_radius * 0.9 + size * (0.45 + 0.5 * ring))
            - Vec3::Y * (size * (0.5 + 0.8 * ring) + nut.jitter * size * 0.4);
        // Each one hangs on a stalk that comes out of the trunk.
        let stalk = (size * 0.07).max(0.002);
        out.part("bark", || {
            bark_material(BarkStyle::Ringed, p.bark_color, seed)
        })
        .tube(
            &[
                TubePoint {
                    pos: top - axis * p.trunk_radius * 0.3,
                    radius: stalk,
                    sway: 0.0,
                    limb: Limb::ZERO,
                },
                TubePoint {
                    pos: centre,
                    radius: stalk,
                    sway: 0.0,
                    limb: Limb::ZERO,
                },
            ],
            4,
            Vec2::new(1.0, 1.0),
            0.0,
            0.0,
        );
        out.part("fruits", || MaterialSpec {
            texture: TextureSpec::Fruit {
                color: p.coconut_color,
                blush: p.coconut_color.map(|v| v * 0.6),
            },
            roughness: 0.7,
            thin: false,
            glow: Glow::default(),
            look: Look::default(),
        })
        .ellipsoid(
            centre,
            Vec3::new(size * 0.5, size * 0.58, size * 0.5),
            (Vec3::Y + outward * 0.3).normalize(),
            detailed(5.0, detail, 3),
            detailed(8.0, detail, 5),
            Wind::new(0.0, 0.0, 0.0),
        );
    }
    // In metres; `grow` turns them into shares of the plant's height.
    WindResponse {
        bend: moved,
        sway: widest,
        flutter: 0.02,
        rate: (hz / WIND_HZ).clamp(0.3, 1.0),
        limbs: true,
    }
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

pub(crate) fn build_fern(
    p: &FernParams,
    detail: f32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let fronds = p.fronds.max(1);
    let aspect = LeafShape::FernFrond.aspect();
    for i in 0..fronds {
        let mut r = rng.fork();
        // Inner fronds are younger: shorter and more upright.
        let age = (i as f32 + 0.5) / fronds as f32;
        let az = i as f32 * GOLDEN_ANGLE + r.signed() * 0.25;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let elevation = p.rise.to_radians() * (1.0 - 0.3 * age) + r.signed() * 0.1;
        let dir = outward * elevation.cos() + Vec3::Y * elevation.sin();
        let normal = Vec3::Y * elevation.cos() - outward * elevation.sin();
        let length = p.frond_length * (0.6 + 0.4 * age) * (1.0 - p.length_variation * r.f32());
        out.part("fronds", || {
            leaf_material(LeafShape::FernFrond, p.frond_color, p.frond_accent, 1)
        })
        .leaf(&Leaf {
            base: outward * 0.015 * (1.0 + 3.0 * age),
            dir,
            normal,
            length,
            width: length * aspect,
            bend: -p.droop * (0.55 + 0.45 * age) * r.range(0.8, 1.2),
            fold: 0.12,
            segments: detailed(7.0, detail, 3),
            wind: Wind::new(0.0, 0.6, r.f32()),
            sway_gain: 0.7,
            floor: Some(0.015),
            ..Leaf::default()
        });
    }
    WindResponse {
        bend: 0.15,
        sway: 0.15,
        flutter: 0.01,
        rate: 1.0,
        limbs: false,
    }
}
