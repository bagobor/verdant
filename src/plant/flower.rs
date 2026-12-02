//! Herbaceous flowers: a clump of stems with leaves, each ending in one or more heads
//! made of a domed centre and rings of petals.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Builder, FlowerParams, Glow, Look, MaterialSpec, WindResponse, bark_material, detailed,
    leaf_material,
};
use crate::{
    meshdata::{Leaf, Limb, TubePoint, Wind, perpendicular},
    rng::Rng,
    texture::{BarkStyle, TextureSpec},
};

const GOLDEN_ANGLE: f32 = 2.399_963;

pub(crate) fn build(
    p: &FlowerParams,
    detail: f32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let stem_material = || bark_material(BarkStyle::Smooth, p.stem_color, 3);
    let leaf_mat = || leaf_material(p.leaf_shape, p.leaf_color, p.stem_color, 1);
    let leaf_aspect = p.leaf_shape.aspect();
    let stems = p.stems.max(1);

    // Rosette of leaves at the ground.
    for i in 0..p.basal_leaves {
        let mut r = rng.fork();
        let a = i as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
        let outward = Vec3::new(a.cos(), 0.0, a.sin());
        let rise = r.range(0.25, 0.9);
        let dir = outward * rise.cos() + Vec3::Y * rise.sin();
        let length = p.leaf_size * r.range(0.8, 1.25);
        out.part("leaves", leaf_mat).leaf(&Leaf {
            base: outward * p.spread * r.range(0.0, 0.6),
            dir,
            normal: Vec3::Y,
            length,
            width: length * leaf_aspect,
            bend: -r.range(0.4, 1.0),
            fold: 0.25,
            segments: detailed(3.0, detail, 2),
            wind: Wind::new(0.0, 0.5, r.f32()),
            sway_gain: 0.25,
            // A leaf that droops lies on the ground and does not go into it.
            floor: Some(0.004),
            ..Leaf::default()
        });
    }

    for s in 0..stems {
        let mut r = rng.fork();
        let a = s as f32 * GOLDEN_ANGLE + r.signed() * 0.4;
        let outward = Vec3::new(a.cos(), 0.0, a.sin());
        let root = if stems > 1 {
            outward * p.spread * r.range(0.3, 1.0)
        } else {
            Vec3::ZERO
        };
        let height = p.height * (1.0 - p.height_variation * r.f32());
        let phase = r.f32();

        // The stem leans out a little and wanders.
        // Leaves and flowers are attached at the joints of the stem: wind bends the stem
        // joint by joint, and anything fixed between two joints would come off it.
        let mut segments = detailed(6.0, detail, 3);
        if p.heads > 1 {
            segments = segments.max((p.heads as f32 * 2.3).ceil() as u32);
        }
        let mut dir = (Vec3::Y + outward * p.stem_curve * r.range(0.1, 0.5)).normalize();
        let drift = (outward + r.unit_vec3() * 0.8).normalize_or(outward);
        let mut pos = root;
        let mut path = Vec::with_capacity(segments as usize + 1);
        let mut dirs = Vec::with_capacity(segments as usize + 1);
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            path.push(TubePoint {
                pos,
                radius: p.stem_radius * (1.0 - 0.45 * t),
                sway: 0.45 * t * t,
                limb: Limb::ZERO,
            });
            dirs.push(dir);
            // Head-heavy stems nod over near the top.
            let nod = if p.heads <= 1 {
                p.nod * t.powi(4) * 0.9
            } else {
                p.nod * 0.12 * t
            };
            dir = (dir
                + drift * (p.stem_curve * 0.22 + nod) / segments as f32 * 2.0
                + Vec3::Y * 0.05)
                .normalize();
            pos += dir * height / segments as f32;
        }
        out.part("stems", stem_material).tube(
            &path,
            detailed(5.0, detail, 3),
            Vec2::new(1.0, 2.0),
            phase,
            0.0,
        );
        let at = |t: f32| -> (Vec3, Vec3, f32) {
            let i = (t.clamp(0.0, 1.0) * segments as f32).round() as usize;
            (path[i].pos, dirs[i], path[i].sway)
        };

        // Leaves up the stem, smaller towards the top.
        for l in 0..p.leaves {
            let t = 0.12 + 0.55 * (l as f32 + r.f32() * 0.6) / p.leaves.max(1) as f32;
            let (base, stem_dir, sway) = at(t);
            let la = a + l as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
            let side = Vec3::new(la.cos(), 0.0, la.sin());
            let dir = (side * 0.8 + stem_dir * 0.6).normalize();
            let length = p.leaf_size * (1.0 - 0.45 * t) * r.range(0.8, 1.15);
            out.part("leaves", leaf_mat).leaf(&Leaf {
                // From the middle of the stem, so the leaf stays joined to it.
                base,
                dir,
                normal: stem_dir,
                length,
                width: length * leaf_aspect,
                bend: -r.range(0.3, 0.9),
                fold: 0.2,
                segments: detailed(3.0, detail, 2),
                wind: Wind::new(sway, 0.6, phase),
                sway_gain: 0.1,
                floor: Some(0.004),
                ..Leaf::default()
            });
        }

        // Heads: one at the tip, or several down one side of the stem.
        let heads = p.heads.max(1);
        for h in 0..heads {
            let t = if heads == 1 {
                1.0
            } else {
                1.0 - 0.45 * h as f32 / heads as f32
            };
            let (base, stem_dir, sway) = at(t);
            let scale = if heads == 1 {
                1.0
            } else {
                1.0 - 0.35 * (1.0 - t) / 0.45
            };
            let (centre, axis) = if heads == 1 {
                // A single head turns to face the way its stem leans.
                let side =
                    (drift - stem_dir * drift.dot(stem_dir)).normalize_or(perpendicular(stem_dir));
                let tilt = p.nod.clamp(-1.5, 1.5) * 0.4;
                // Heads look up more than the end of a curved stem does.
                let up = (stem_dir + Vec3::Y * 0.8).normalize_or(stem_dir);
                (base, (up * tilt.cos() + side * tilt.sin()).normalize())
            } else {
                // Each flower hangs from a short stalk on the outside of the curve.
                let side =
                    (drift - stem_dir * drift.dot(stem_dir)).normalize_or(perpendicular(stem_dir));
                let spin = Quat::from_axis_angle(stem_dir, r.signed() * 0.6);
                let side = spin * side;
                let axis = (stem_dir * (p.nod).cos() + side * (p.nod).sin()
                    - Vec3::Y * 0.4 * p.nod.min(1.5))
                .normalize();
                let stalk = p.petal_length * 0.9;
                let c = base + (side + stem_dir * 0.3).normalize() * stalk;
                out.part("stems", stem_material).tube(
                    &[
                        TubePoint {
                            pos: base,
                            radius: p.stem_radius * 0.5,
                            sway,
                            limb: Limb::ZERO,
                        },
                        TubePoint {
                            pos: c,
                            radius: p.stem_radius * 0.4,
                            sway,
                            limb: Limb::ZERO,
                        },
                    ],
                    3,
                    Vec2::new(1.0, 2.0),
                    phase,
                    0.0,
                );
                (c, axis)
            };
            head(
                p,
                detail,
                &mut r,
                out,
                centre,
                axis,
                scale,
                Wind::new(sway, 0.0, phase),
            );
        }
    }
    WindResponse {
        bend: 0.3,
        sway: 0.2,
        flutter: 0.006,
        rate: 1.0,
        limbs: false,
    }
}

pub(crate) fn head(
    p: &FlowerParams,
    detail: f32,
    r: &mut Rng,
    out: &mut Builder,
    centre: Vec3,
    axis: Vec3,
    scale: f32,
    wind: Wind,
) {
    let size = p.centre_size * scale;
    out.part("centres", || MaterialSpec {
        texture: TextureSpec::Centre {
            color: p.centre_color,
        },
        roughness: 0.85,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    })
    .dome(
        centre - axis * size * 0.12,
        size,
        size * 0.35,
        axis,
        detailed(8.0, detail, 5),
        wind,
    );

    let x = perpendicular(axis);
    let layers = p.petal_layers.max(1);
    let spin = r.f32() * TAU;
    for layer in 0..layers {
        let lf = layer as f32;
        // Inner layers stand a little more upright and are a little shorter.
        let elevation = (p.cup * FRAC_PI_2 * 0.95 + lf * 0.22).clamp(-1.4, 1.5);
        let length = p.petal_length * scale * (1.0 - 0.14 * lf);
        for k in 0..p.petals.max(1) {
            let a = spin + (k as f32 + 0.5 * lf) / p.petals.max(1) as f32 * TAU + r.signed() * 0.04;
            let radial = Quat::from_axis_angle(axis, a) * x;
            let dir = radial * elevation.cos() + axis * elevation.sin();
            let normal = axis * elevation.cos() - radial * elevation.sin();
            out.part("petals", || MaterialSpec {
                texture: TextureSpec::Petal {
                    color: p.petal_color,
                    inner: p.petal_inner,
                    pointed: p.pointed,
                },
                roughness: 0.6,
                thin: true,
                glow: Glow::default(),
                look: Look::default(),
            })
            .leaf(&Leaf {
                // Petals start inside the centre.
                base: centre + radial * size * 0.6,
                dir,
                normal,
                length: length * r.range(0.92, 1.05),
                width: p.petal_width * scale,
                bend: p.curl + r.signed() * 0.08,
                fold: 0.0,
                segments: detailed(3.0, detail, 2),
                wind: Wind::new(wind.sway, 0.7, wind.phase),
                sway_gain: 0.0,
                ..Leaf::default()
            });
        }
    }
}
