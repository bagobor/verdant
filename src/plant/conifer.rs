//! Conifers: a straight trunk with rings of branches that shorten towards the top,
//! each carrying sprigs of needles and, if enabled, cones.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::{
    Builder, ConiferParams, WindResponse, add_bark, bark_material, detailed, leaf_material,
};
use crate::{
    meshdata::{Leaf, TubePoint, Wind},
    rng::Rng,
    texture::{BarkStyle, LeafShape},
};

pub(crate) fn build(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let bark = || bark_material(p.bark, p.bark_color, seed);
    let needles = || leaf_material(LeafShape::Needles, p.needle_color, p.needle_accent, 1);
    let aspect = LeafShape::Needles.aspect();
    let bark_v = 1.0 / (TAU * p.trunk_radius).max(0.05);

    // Trunk.
    let segments = detailed(10.0, detail, 4);
    let lean = rng.unit_vec3() * 0.01;
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            TubePoint {
                pos: Vec3::Y * p.height * t + lean * p.height * t * t,
                radius: p.trunk_radius * ((1.0 - t).max(0.04) + 0.5 * (-t * 16.0).exp()),
                sway: 0.0,
            }
        })
        .collect();
    let rough = add_bark(&p.wood, &mut trunk, p.height);
    out.part("bark", bark).tube_rough(
        &trunk,
        &rough,
        detailed(9.0, detail, 5),
        Vec2::new(2.0, bark_v),
        0.0,
        0.0,
    );
    let trunk_at = |t: f32| -> (Vec3, f32) {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        (
            trunk[i].pos.lerp(trunk[i + 1].pos, k),
            trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
        )
    };

    let whorls = p.whorls.max(1);
    let per_whorl = detailed(p.branches_per_whorl as f32, detail.clamp(0.6, 1.2), 3);
    let droop = p.droop.to_radians();
    let mut spin = rng.f32() * TAU;
    for w in 0..whorls {
        let tn = w as f32 / whorls as f32;
        let t = p.crown_start + (1.0 - p.crown_start) * (tn + 0.3 / whorls as f32) * 0.97;
        let (origin, trunk_r) = trunk_at(t);
        let reach = p.height * p.branch_length * (1.0 - tn).powf(p.crown_shape.max(0.05)).max(0.06);
        spin += 0.7 + rng.f32();
        for b in 0..per_whorl {
            let mut r = rng.fork();
            let a = spin + (b as f32 + r.signed() * 0.25) / per_whorl as f32 * TAU;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            let length = reach * r.range(0.8, 1.1);
            let phase = r.f32();
            // Hanging branches lift again at the tip; upswept ones stay close to the trunk.
            let angle = -droop * r.range(0.8, 1.2);
            let steps = detailed(4.0, detail, 2);
            let mut dir = outward * angle.cos() + Vec3::Y * angle.sin();
            let mut pos = origin + outward * trunk_r * 0.6;
            let mut path = Vec::with_capacity(steps as usize + 1);
            let mut dirs = Vec::with_capacity(steps as usize + 1);
            for i in 0..=steps {
                let s = i as f32 / steps as f32;
                path.push(TubePoint {
                    pos,
                    radius: (trunk_r * 0.28).clamp(0.006, 0.05) * (1.0 - 0.85 * s),
                    sway: 0.55 * s,
                });
                dirs.push(dir);
                dir = (dir + Vec3::Y * 0.5 * droop.max(0.0) / steps as f32 + r.unit_vec3() * 0.05)
                    .normalize();
                pos += dir * length / steps as f32;
            }
            out.part("bark", bark).tube(
                &path,
                detailed(4.0, detail, 3),
                Vec2::new(1.0, bark_v),
                phase,
                r.f32(),
            );

            // Sprigs: pairs to either side of the branch, and one at the tip.
            let pairs = ((length * p.sprig_density * detail.clamp(0.5, 1.5)).round() as u32).max(1);
            for k in 0..=pairs {
                let tip = k == pairs;
                let s = if tip {
                    1.0
                } else {
                    (k as f32 + 0.35 + 0.3 * r.f32()) / pairs as f32
                };
                let f = s * steps as f32;
                let i = (f as usize).min(steps as usize - 1);
                let base = path[i].pos.lerp(path[i + 1].pos, f - i as f32);
                let along = dirs[i];
                let sway = 0.55 * s;
                let across = along.cross(Vec3::Y).normalize_or(Vec3::X);
                let sides: &[f32] = if tip { &[0.0] } else { &[-1.0, 1.0] };
                for &side in sides {
                    let size = p.sprig_size * r.range(0.75, 1.15) * (0.6 + 0.4 * (1.0 - tn));
                    let dir = (along * 0.75 + across * side * 0.8
                        - Vec3::Y * 0.25 * droop.max(0.0)
                        + r.unit_vec3() * 0.15)
                        .normalize();
                    out.part("needles", needles).leaf(&Leaf {
                        base,
                        dir,
                        normal: (Vec3::Y + r.unit_vec3() * 0.3).normalize(),
                        length: size,
                        width: size * aspect,
                        bend: -0.35 * r.range(0.5, 1.5) * droop.signum().max(0.0) - 0.1,
                        fold: 0.0,
                        segments: detailed(2.0, detail, 1),
                        wind: Wind::new(sway, 0.5, phase),
                        sway_gain: 0.1,
                        puff: Some((origin, 0.4)),
                        ..Leaf::default()
                    });
                }
                if p.cones && !tip && s > 0.4 && r.chance(p.cone_density) {
                    let size = p.cone_size * r.range(0.8, 1.15);
                    let axis = (Vec3::Y + r.unit_vec3() * 0.2).normalize();
                    out.part("cones", || bark_material(BarkStyle::Scaly, p.cone_color, 7))
                        .ellipsoid(
                            // The top of the cone reaches into the branch it hangs from.
                            base - axis * size * 0.42,
                            Vec3::new(size * 0.3, size * 0.5, size * 0.3),
                            axis,
                            detailed(4.0, detail, 3),
                            detailed(6.0, detail, 4),
                            Wind::new(sway, 0.0, phase),
                        );
                }
            }
        }
    }

    // The leader: a few sprigs standing on the very top.
    let (top, _) = trunk_at(1.0);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + rng.f32();
        let dir = (Vec3::Y + Vec3::new(a.cos(), 0.0, a.sin()) * 0.35).normalize();
        let size = p.sprig_size * 0.7;
        out.part("needles", needles).leaf(&Leaf {
            base: top - Vec3::Y * size * 0.5,
            dir,
            normal: Vec3::new(a.cos(), 0.0, a.sin()),
            length: size,
            width: size * aspect,
            segments: 1,
            wind: Wind::new(0.0, 0.5, rng.f32()),
            ..Leaf::default()
        });
    }
    let give = p.wood.wind_scale();
    WindResponse {
        bend: 0.03 * give,
        sway: 0.03 * give,
        flutter: 0.008,
    }
}
