//! A tuft of grass: tapered blades cut in geometry (no alpha test, cheap to overdraw),
//! some of them dry, some carrying a seed head.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::{Builder, GrassParams, MaterialSpec, WindResponse, detailed};
use crate::{
    meshdata::{Leaf, TubePoint, Wind},
    rng::Rng,
    texture::TextureSpec,
};

fn blade_taper(t: f32) -> f32 {
    // Nearly parallel for the lower half, then narrowing to a point.
    (1.0 - t.powf(2.2)).max(0.02)
}

pub(crate) fn build(
    p: &GrassParams,
    detail: f32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let segments = detailed(4.0, detail, 2);
    let blade_material = || MaterialSpec {
        texture: TextureSpec::Blade {
            base: p.base_color,
            tip: p.tip_color,
            dry: p.dry_color,
        },
        roughness: 0.55,
        thin: true,
    };
    let count = detailed(p.blades as f32, detail.min(1.5), 3);
    for _ in 0..count {
        let mut r = rng.fork();
        // Denser towards the middle of the tuft.
        let dist = r.f32().powf(0.7) * p.spread;
        let azimuth = r.f32() * TAU;
        let outward = Vec3::new(azimuth.cos(), 0.0, azimuth.sin());
        let root = outward * dist;
        // Blades lean away from the centre, the outer ones most, each a little off-axis.
        let off = azimuth + r.signed() * 0.9;
        let lean_dir = Vec3::new(off.cos(), 0.0, off.sin());
        let lean = p.lean * (0.25 + 0.75 * dist / p.spread.max(1e-4)) * r.range(0.5, 1.3);
        let dir = Vec3::Y * lean.cos() + lean_dir * lean.sin();
        let normal = lean_dir * lean.cos() - Vec3::Y * lean.sin();
        let height = p.height * (1.0 - p.height_variation * r.f32());
        let dry = r.chance(p.dry);
        let seeded = r.chance(p.seed_heads);
        let phase = r.f32();
        let u_range = if dry { (0.52, 0.98) } else { (0.02, 0.48) };

        if seeded {
            // A straight stalk taller than the leaves, with a seed head on top.
            let stalk_h = height * r.range(1.05, 1.3);
            let stalk_dir = (Vec3::Y + lean_dir * lean * 0.3).normalize();
            let radius = p.width * 0.12;
            let head = stalk_h * r.range(0.1, 0.16);
            // The stalk has a joint where the seed head starts, so that the two bend
            // together in the wind.
            let foot = 1.0 - 0.2 * head / stalk_h;
            let path: Vec<TubePoint> = [0.0, 0.33, 0.66, foot, 1.0]
                .into_iter()
                .map(|t: f32| TubePoint {
                    pos: root + stalk_dir * stalk_h * t + lean_dir * 0.05 * stalk_h * t * t,
                    radius: radius * (1.0 - 0.5 * t),
                    sway: 0.35 * t * t,
                })
                .collect();
            let (foot, top) = (path[3], path[4].pos);
            let axis = (top - foot.pos).normalize_or(stalk_dir);
            out.part("blades", blade_material)
                .tube(&path, 3, Vec2::new(0.4, 0.0), phase, 0.55);
            out.part("seeds", || MaterialSpec {
                texture: TextureSpec::Fruit {
                    color: p.seed_color,
                    blush: p.seed_color.map(|c| c * 0.7),
                },
                roughness: 0.8,
                thin: false,
            })
            .ellipsoid(
                // The stalk ends well inside the seed head.
                foot.pos + axis * head * 0.5,
                Vec3::new(p.width * 0.45, head * 0.5, p.width * 0.45),
                axis,
                3,
                5,
                Wind::new(foot.sway, 0.0, phase),
            );
            continue;
        }

        out.part("blades", blade_material).leaf(&Leaf {
            base: root,
            dir,
            normal,
            length: height,
            width: p.width * r.range(0.7, 1.2),
            bend: p.curl * r.range(0.4, 1.4),
            fold: 0.0,
            segments,
            wind: Wind::new(0.0, 0.5, phase),
            sway_gain: 0.3,
            u_range,
            puff: None,
            taper: Some(blade_taper),
            floor: Some(0.005),
        });
    }
    WindResponse {
        bend: 0.5,
        sway: 0.12,
        flutter: 0.012,
    }
}
