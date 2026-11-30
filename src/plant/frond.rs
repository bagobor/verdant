//! Plants made of big arching fronds: palms (on a ringed trunk, with optional coconuts
//! or dates) and ferns (a rosette at the ground).

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::{
    Builder, FROND_KG_PER_M2, FernParams, GRAVITY, MaterialSpec, PalmParams, WindResponse,
    add_bark, bark_material, detailed, leaf_material,
};
use crate::{
    meshdata::{Leaf, TubePoint, Wind},
    rng::Rng,
    texture::{BarkStyle, LeafShape, TextureSpec},
};

const GOLDEN_ANGLE: f32 = 2.399_963;

pub(crate) fn build_palm(
    p: &PalmParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    // Trunk: leans one way and straightens up towards the crown.
    let a = rng.f32() * TAU;
    let lean = Vec3::new(a.cos(), 0.0, a.sin());
    let segments = detailed(10.0, detail, 4);
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let offset = p.trunk_curve * p.height * (1.6 * t - 0.6 * t * t) * t;
            TubePoint {
                pos: Vec3::Y * p.height * t + lean * offset,
                radius: p.trunk_radius * (0.82 + 0.5 * (-t * 9.0).exp() + 0.12 * t.powi(6)),
                // The trunk only leans; each frond swings on its own from where it joins.
                sway: 0.0,
            }
        })
        .collect();
    let rough = add_bark(&p.wood, &mut trunk, p.height);
    out.part("bark", || {
        bark_material(BarkStyle::Ringed, p.bark_color, seed)
    })
    .tube_rough(
        &trunk,
        &rough,
        detailed(10.0, detail, 5),
        Vec2::new(2.0, 1.0 / (TAU * p.trunk_radius).max(0.05)),
        0.0,
        0.0,
    );
    let n = trunk.len();
    let top = trunk[n - 1].pos;
    let axis = (trunk[n - 1].pos - trunk[n - 2].pos).normalize_or(Vec3::Y);

    // Fronds: the youngest stand up in the middle, the oldest hang below the crown.
    let fronds = p.fronds.max(1);
    let aspect = LeafShape::PalmFrond.aspect();
    for i in 0..fronds {
        let mut r = rng.fork();
        let age = (i as f32 + r.f32() * 0.5) / fronds as f32;
        let az = i as f32 * GOLDEN_ANGLE + r.signed() * 0.2;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let elevation = 1.25 - 1.75 * age + r.signed() * 0.12;
        let dir = outward * elevation.cos() + Vec3::Y * elevation.sin();
        let normal = Vec3::Y * elevation.cos() - outward * elevation.sin();
        let length = p.frond_length * (0.7 + 0.3 * (age * 3.0).min(1.0)) * r.range(0.88, 1.08);
        let droop = p.frond_droop * (0.55 + 0.6 * age) * r.range(0.85, 1.15);
        // Sag: a frond hangs from its midrib, a tapering beam as thick as its load
        // needs. Its weight, half its length out, curves it down over its whole length;
        // a frond that already hangs is not bent any further.
        let moment = GRAVITY
            * length
            * length
            * aspect
            * FROND_KG_PER_M2
            * 0.5
            * length
            * elevation.cos().abs();
        let midrib = p.wood.radius_for(moment).max(length * 0.004);
        let room = (dir.angle_between(Vec3::NEG_Y) - droop.max(0.0)).max(0.0) * 0.8;
        let sag = (p.wood.curvature(moment, midrib) * length * 0.5).min(room);
        out.part("fronds", || {
            leaf_material(LeafShape::PalmFrond, p.frond_color, p.frond_accent, 1)
        })
        .leaf(&Leaf {
            // Fronds grow out of the top of the trunk, from inside it.
            base: top + outward * p.trunk_radius * 0.3,
            dir,
            normal,
            length,
            width: length * aspect,
            bend: -(droop + sag),
            fold: 0.3,
            segments: detailed(8.0, detail, 3),
            wind: Wind::new(0.0, 0.7, r.f32()),
            sway_gain: 0.9,
            floor: Some(p.height * 0.15),
            ..Leaf::default()
        });
    }

    // Coconuts (or dates, when small and many) tucked under the crown.
    for c in 0..p.coconuts {
        let mut r = rng.fork();
        let az = c as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let size = p.coconut_size * r.range(0.85, 1.1);
        let ring = (c / 6) as f32;
        let centre = top + outward * (p.trunk_radius * 0.9 + size * (0.45 + 0.5 * ring))
            - Vec3::Y * (size * (0.5 + 0.8 * ring) + r.f32() * size * 0.4);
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
                },
                TubePoint {
                    pos: centre,
                    radius: stalk,
                    sway: 0.0,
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
    let give = p.wood.wind_scale() / 2.5f32.sqrt();
    WindResponse {
        bend: 0.07 * give,
        sway: 0.06 * give,
        flutter: 0.02,
    }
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
    }
}
