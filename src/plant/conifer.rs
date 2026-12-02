//! Conifers: a straight trunk with rings of branches that shorten towards the top,
//! each carrying sprigs of needles and, if enabled, cones.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

use super::{
    Builder, CONE_KG_PER_M3, ConiferParams, GRAVITY, NEEDLE_KG_PER_M2, Taper, WindResponse,
    add_bark, bark_material, detailed, leaf_material,
};
use crate::{
    meshdata::{Leaf, Limb, TubePoint, Wind},
    rng::Rng,
    texture::{BarkStyle, LeafShape},
};

/// The share of the trunk's cross-section that is left for the leader at the very top.
const LEADER_SHARE: f32 = 0.01;
/// The share of a branch's cross-section that is left at its tip.
const TWIG_TIP_SHARE: f32 = 0.03;
/// A branch this long, as a share of the tree's height, swings by the tree's whole sway
/// at its tip. A shorter one swings by less in proportion, so that all turn through the
/// same angle: the short branches near the top, or those of a cypress, would otherwise
/// be thrown about by several times their length and through the trunk.
const FULL_SWAY_LENGTH: f32 = 0.26;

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

    // Where the rings of branches leave the trunk, and how far each reaches: a branch
    // takes a share of the trunk's cross-section in proportion to its reach.
    let whorls = p.whorls.max(1);
    let per_whorl = detailed(p.branches_per_whorl as f32, detail.clamp(0.6, 1.2), 3);
    let rings: Vec<(f32, f32)> = (0..whorls)
        .map(|w| {
            let tn = w as f32 / whorls as f32;
            (
                p.crown_start + (1.0 - p.crown_start) * (tn + 0.3 / whorls as f32) * 0.97,
                p.height * p.branch_length * (1.0 - tn).powf(p.crown_shape.max(0.05)).max(0.06),
            )
        })
        .collect();
    let taper = Taper::forked(&rings, LEADER_SHARE).unwrap_or(Taper::even(0.0, LEADER_SHARE));
    let twig = Taper::even(0.0, TWIG_TIP_SHARE);

    // Trunk.
    let segments = detailed(10.0, detail, 4);
    let lean = rng.unit_vec3() * 0.01;
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            TubePoint {
                pos: Vec3::Y * p.height * t + lean * p.height * t * t,
                radius: p.trunk_radius * (taper.radius(t) + 0.5 * (-t * 16.0).exp()),
                sway: 0.0,
                limb: Limb::ZERO,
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

    let droop = p.droop.to_radians();
    let mut spin = rng.f32() * TAU;
    for w in 0..whorls {
        let tn = w as f32 / whorls as f32;
        let (t, reach) = rings[w as usize];
        let (origin, trunk_r) = trunk_at(t);
        // Leonardo's rule: the branches of the ring share what the trunk loses here.
        let pipe = p.trunk_radius * taper.child(w as usize) / (per_whorl as f32).sqrt();
        spin += 0.7 + rng.f32();
        for b in 0..per_whorl {
            let mut r = rng.fork();
            // A lower level of detail leaves out some branches with all they carry.
            let muted = !out.keeps_twig(false);
            out.mute(muted);
            let a = spin + (b as f32 + r.signed() * 0.25) / per_whorl as f32 * TAU;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            let length = reach * r.range(0.8, 1.1);
            let phase = r.f32();
            // Hanging branches lift again at the tip; upswept ones stay close to the trunk.
            let angle = -droop * r.range(0.8, 1.2);
            let pairs = ((length * p.sprig_density * detail.clamp(0.5, 1.5)).round() as u32).max(1);
            // Sprigs and cones sit at the joints of their branch: wind bends a branch
            // joint by joint, and anything fixed between two joints would come off it.
            let steps = detailed(4.0, detail, 2).max(pairs);
            let step = length / steps as f32;
            let swing = 0.55 * (length / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);

            // What the branch carries: its sprigs of needles, its cones (as many as it
            // has on average) and its own wood.
            let sprig = p.sprig_size * (0.6 + 0.4 * (1.0 - tn));
            let mut foliage = (2 * pairs + 1) as f32 * sprig * sprig * aspect * NEEDLE_KG_PER_M2;
            if p.cones {
                foliage += pairs as f32
                    * 0.6
                    * p.cone_density.clamp(0.0, 1.0)
                    * (4.0 / 3.0 * std::f32::consts::PI * 0.3 * 0.5 * 0.3 * p.cone_size.powi(3))
                    * CONE_KG_PER_M3;
            }
            let level_part = angle.cos().abs();
            let load = |radius: f32| {
                // Its cross-section shrinks evenly towards the tip, to half on average.
                let wood = std::f32::consts::PI * length * radius * radius * 0.5;
                foliage + wood * p.wood.density
            };
            // Strength: the branch is at least as thick as its load needs, and never
            // thicker than the trunk it grows from.
            let thinnest = pipe.max(0.003);
            let thickest = (trunk_r * 0.7).max(thinnest);
            let mut radius = thinnest;
            for _ in 0..3 {
                let moment = GRAVITY * load(radius) * 0.5 * length * level_part;
                radius = p.wood.radius_for(moment).clamp(thinnest, thickest);
            }
            let mass = load(radius);

            let mut dir = outward * angle.cos() + Vec3::Y * angle.sin();
            let mut pos = origin + outward * trunk_r * 0.6;
            let mut path = Vec::with_capacity(steps as usize + 1);
            let mut dirs = Vec::with_capacity(steps as usize + 1);
            for i in 0..=steps {
                let s = i as f32 / steps as f32;
                path.push(TubePoint {
                    pos,
                    radius: radius * twig.radius(s),
                    sway: swing * s,
                    limb: Limb::ZERO,
                });
                dirs.push(dir);
                dir = (dir + Vec3::Y * 0.5 * droop.max(0.0) / steps as f32 + r.unit_vec3() * 0.05)
                    .normalize();
                // Sag: the weight further out bends the branch down.
                let moment = GRAVITY
                    * mass
                    * 0.5
                    * length
                    * Vec2::new(dir.x, dir.z).length()
                    * (1.0 - s).powi(3);
                dir = p.wood.sag(dir, moment, radius * twig.radius(s), step);
                // A branch that reaches the ground lies on it.
                let floor = p.sprig_size * 0.3;
                if dir.y < 0.0 && pos.y + dir.y * step < floor {
                    dir.y = ((floor - pos.y) / step).clamp(dir.y, 0.0);
                    dir = dir.normalize_or(outward);
                }
                pos += dir * step;
            }
            out.part("bark", bark).tube(
                &path,
                detailed(4.0, detail, 3),
                Vec2::new(1.0, bark_v),
                phase,
                r.f32(),
            );

            // Sprigs: pairs to either side of the branch, and one at the tip.
            for k in 0..=pairs {
                let tip = k == pairs;
                let s = if tip {
                    1.0
                } else {
                    (k as f32 + 0.35 + 0.3 * r.f32()) / pairs as f32
                };
                let joint = ((s * steps as f32).round() as usize).clamp(1, steps as usize);
                let base = path[joint].pos;
                let along = dirs[joint];
                let sway = path[joint].sway;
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

    out.mute(false);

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
        rate: 1.0,
        limbs: false,
    }
}
