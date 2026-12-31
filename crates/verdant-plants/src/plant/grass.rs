//! A tuft of grass: tapered blades cut in geometry (no alpha test, cheap to overdraw),
//! some of them dry, some replaced by a stalk that carries a seed head or a flower.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3};

use super::{
    Builder, FlowerParams, Glow, GrassFlower, GrassParams, Look, MaterialSpec, SeedHead,
    WindResponse, detailed, flower,
};
use crate::{
    meshdata::{Leaf, Limb, TubePoint, Wind, perpendicular},
    rng::Rng,
    texture::TextureSpec,
};

const GOLDEN_ANGLE: f32 = 2.399_963;

fn blade_taper(t: f32) -> f32 {
    // Nearly parallel for the lower half, then narrowing to a point.
    (1.0 - t.powf(2.2)).max(0.02)
}

fn feather_taper(t: f32) -> f32 {
    // Narrow where it joins the stalk, widest in the middle, a fine tip.
    (4.0 * t * (1.0 - t)).powf(0.6).max(0.05)
}

/// A stalk and the direction it runs in at each of its joints.
struct Stalk {
    path: Vec<TubePoint>,
    dirs: Vec<Vec3>,
    /// Index of the joint where the head starts.
    foot: usize,
}

/// A stalk `foot` metres long up to its head, then with a joint at each of the distances
/// `beyond` past that (the first is 0), nodding over by `nod` radians along the head.
///
/// Everything a stalk carries is fixed at one of these joints and sways as that joint
/// does: wind bends a stalk joint by joint, and anything fixed between two joints would
/// come off it.
fn stalk(
    root: Vec3,
    up: Vec3,
    lean_dir: Vec3,
    foot: f32,
    beyond: &[f32],
    nod: f32,
    radius: f32,
) -> Stalk {
    let reach = beyond.last().copied().unwrap_or(0.0);
    let height = foot + reach;
    let point = |pos: Vec3, along: f32| {
        let t = along / height;
        TubePoint {
            pos,
            radius: radius * (1.0 - 0.5 * t),
            sway: 0.35 * t * t,
            limb: Limb::ZERO,
        }
    };
    let mut path = Vec::with_capacity(3 + beyond.len());
    let mut dirs = Vec::with_capacity(3 + beyond.len());
    let at = |along: f32| {
        let t = along / height;
        (
            root + up * along + lean_dir * 0.05 * height * t * t,
            (up + lean_dir * 0.1 * t).normalize(),
        )
    };
    for i in 0..3 {
        let along = foot * i as f32 / 3.0;
        let (pos, dir) = at(along);
        path.push(point(pos, along));
        dirs.push(dir);
    }
    let (mut pos, mut dir) = at(foot);
    let over = Vec3::Y.cross(lean_dir).normalize_or(Vec3::X);
    for (i, &d) in beyond.iter().enumerate() {
        path.push(point(pos, foot + d));
        dirs.push(dir);
        if let Some(&next) = beyond.get(i + 1) {
            let step = next - d;
            dir = (Quat::from_axis_angle(over, nod * step / reach.max(1e-5)) * dir).normalize();
            pos += dir * step;
        }
    }
    Stalk {
        path,
        dirs,
        foot: 3,
    }
}

/// Distances of `joints` evenly spaced steps along a head `length` metres long.
fn even(length: f32, joints: u32) -> Vec<f32> {
    (0..=joints)
        .map(|j| length * j as f32 / joints as f32)
        .collect()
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
        glow: Glow::default(),
        look: Look::default(),
    };
    let bloom = flower_params(p);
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
        let flowering = !seeded && p.flowers > 0.0 && r.chance(p.flowers);
        let u_range = if dry { (0.52, 0.98) } else { (0.02, 0.48) };

        if seeded || flowering {
            // A straight stalk taller than the leaves, with a seed head or a flower on
            // top.
            let stalk_h = height * r.range(1.05, 1.3);
            let up = (Vec3::Y + lean_dir * lean * 0.3).normalize();
            let grown = Grown {
                root,
                up,
                lean_dir,
                height: stalk_h,
                radius: p.width * 0.12,
                phase,
            };
            let muted = !out.keeps_whole();
            out.mute(muted);
            let stalk = if seeded {
                seed_head(p, detail, &mut r, out, &grown)
            } else {
                bloom_on_stalk(p, &bloom, detail, &mut r, out, &grown)
            };
            out.part("blades", blade_material).tube(
                &stalk.path,
                3,
                Vec2::new(0.4, 0.0),
                phase,
                0.55,
            );
            out.mute(false);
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
            v_range: (1.0, 0.0),
            puff: None,
            taper: Some(blade_taper),
            floor: Some(0.005),
            crest: 0.0,
            crests: &[],
        });
    }
    WindResponse {
        bend: 0.5,
        sway: 0.12,
        flutter: 0.012,
        rate: 1.0,
        limbs: false,
    }
}

/// Where a stalk grows and how.
struct Grown {
    root: Vec3,
    up: Vec3,
    lean_dir: Vec3,
    height: f32,
    radius: f32,
    phase: f32,
}

impl Grown {
    fn stalk(&self, head: &[f32], nod: f32) -> Stalk {
        let reach = head.last().copied().unwrap_or(0.0);
        stalk(
            self.root,
            self.up,
            self.lean_dir,
            (self.height - reach).max(self.height * 0.3),
            head,
            nod,
            self.radius,
        )
    }
}

/// Builds the seed head of one stalk and returns the stalk that fits it.
fn seed_head(p: &GrassParams, detail: f32, r: &mut Rng, out: &mut Builder, g: &Grown) -> Stalk {
    let seeds = || MaterialSpec {
        texture: TextureSpec::Fruit {
            color: p.seed_color,
            blush: p.seed_color.map(|c| c * 0.7),
        },
        roughness: 0.8,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    };
    // Bristles and feathers: strips in the colours of the seeds.
    let awns = || MaterialSpec {
        texture: TextureSpec::Blade {
            base: p.seed_color.map(|c| c * 0.75),
            tip: p.seed_color.map(|c| (c * 1.12).min(1.0)),
            dry: p.seed_color,
        },
        roughness: 0.7,
        thin: true,
        glow: Glow::default(),
        look: Look::default(),
    };
    let twig = || MaterialSpec {
        texture: TextureSpec::Blade {
            base: p.base_color,
            tip: p.tip_color,
            dry: p.dry_color,
        },
        roughness: 0.55,
        thin: true,
        glow: Glow::default(),
        look: Look::default(),
    };
    let size = p.seed_size.max(0.05);
    let phase = g.phase;
    let spin = r.f32() * TAU;
    // A direction straight out from the stalk, `turn` radians around it.
    let around = |dir: Vec3, turn: f32| Quat::from_axis_angle(dir, turn) * perpendicular(dir);

    match p.seed_head {
        SeedHead::Spike => {
            let head = g.height * r.range(0.1, 0.16) * size;
            // The stalk ends well inside the seed head.
            let stalk = g.stalk(&[0.0, head * 0.2], 0.0);
            let foot = stalk.path[stalk.foot];
            out.part("seeds", seeds).ellipsoid(
                foot.pos + stalk.dirs[stalk.foot] * head * 0.5,
                Vec3::new(p.width * 0.45 * size, head * 0.5, p.width * 0.45 * size),
                stalk.dirs[stalk.foot],
                3,
                5,
                Wind::new(foot.sway, 0.0, phase),
            );
            stalk
        }
        SeedHead::Bearded => {
            // An ear: grains in a row along the nodding end of the stalk, each joint
            // with bristles that point on past it.
            let head = g.height * r.range(0.12, 0.18) * size;
            let joints = detailed(4.0, detail, 2);
            let stalk = g.stalk(&even(head, joints), r.range(0.3, 0.8));
            let grain = head / joints as f32;
            let thick = p.width * 0.36 * size;
            let bristles = detailed(3.0, detail, 2);
            for j in 0..=joints as usize {
                let joint = stalk.path[stalk.foot + j];
                let dir = stalk.dirs[stalk.foot + j];
                let taper = 1.0 - 0.35 * j as f32 / joints as f32;
                out.part("seeds", seeds).ellipsoid(
                    joint.pos,
                    Vec3::new(thick * taper, grain * 0.75, thick * taper),
                    dir,
                    2,
                    4,
                    Wind::new(joint.sway, 0.0, phase),
                );
                for k in 0..bristles {
                    let radial =
                        around(dir, spin + (j as u32 * bristles + k) as f32 * GOLDEN_ANGLE);
                    let aim = (dir + radial * r.range(0.2, 0.4)).normalize();
                    out.part("awns", awns).leaf(&Leaf {
                        // From the middle of the grain.
                        base: joint.pos,
                        dir: aim,
                        normal: radial,
                        length: head * r.range(0.45, 0.7),
                        width: (p.width * 0.1).max(0.0012),
                        bend: r.signed() * 0.15,
                        segments: 1,
                        wind: Wind::new(joint.sway, 0.3, phase),
                        taper: Some(blade_taper),
                        ..Leaf::default()
                    });
                }
            }
            stalk
        }
        SeedHead::Panicle | SeedHead::Oat => {
            let oat = p.seed_head == SeedHead::Oat;
            let head = g.height
                * if oat {
                    r.range(0.2, 0.3)
                } else {
                    r.range(0.25, 0.36)
                }
                * size;
            let joints = detailed(if oat { 4.0 } else { 5.0 }, detail, 2);
            let stalk = g.stalk(&even(head, joints), if oat { 0.45 } else { 0.2 });
            // Spikelets: small in an open spray, large and hanging on oats.
            let spikelet = if oat {
                (p.width * 1.6).max(head * 0.13) * size
            } else {
                (p.width * 0.6).max(head * 0.06) * size
            };
            // A spikelet is always wider than the branch that runs into its middle.
            let thin = (g.radius * 0.4).max(0.0006);
            let thick = (spikelet * if oat { 0.2 } else { 0.24 }).max(thin * 2.4);
            let per_joint = if oat { 1 } else { 2 };
            for j in 0..=joints as usize {
                let joint = stalk.path[stalk.foot + j];
                let dir = stalk.dirs[stalk.foot + j];
                let wind = Wind::new(joint.sway, 0.0, phase);
                let s = j as f32 / joints as f32;
                if j == joints as usize {
                    // The stalk ends in a spikelet of its own.
                    out.part("seeds", seeds).ellipsoid(
                        joint.pos,
                        Vec3::splat(thick.max(joint.radius * 2.4)).with_y(spikelet * 0.5),
                        dir,
                        2,
                        4,
                        wind,
                    );
                    break;
                }
                for k in 0..per_joint {
                    let turn = spin + (j * per_joint + k) as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
                    let radial = around(dir, turn);
                    let length = head * (0.42 - 0.3 * s) * r.range(0.8, 1.15);
                    // A fine branch, rigid with the joint it grows from.
                    let rigid = |pos: Vec3, radius: f32| TubePoint {
                        pos,
                        radius,
                        sway: joint.sway,
                        limb: Limb::ZERO,
                    };
                    let (end, axis, mut branch) = if oat {
                        // Arches out and over, and the spikelet hangs from its end.
                        let mid = joint.pos + (dir * 0.6 + radial * 0.5).normalize() * length * 0.6;
                        let end = mid + (radial * 0.85 - Vec3::Y * 0.4).normalize() * length * 0.4;
                        (
                            // The last piece hangs straight down into the spikelet.
                            end - Vec3::Y * spikelet * 0.5,
                            Vec3::NEG_Y,
                            vec![
                                rigid(joint.pos, thin),
                                rigid(mid, thin * 0.8),
                                rigid(end, thin * 0.7),
                            ],
                        )
                    } else {
                        let aim = (dir * 0.75 + radial * 0.65).normalize();
                        // With a joint half-way, for the spikelet that sits there.
                        (
                            joint.pos + aim * length,
                            aim,
                            vec![
                                rigid(joint.pos, thin),
                                rigid(joint.pos + aim * length * 0.55, thin * 0.8),
                            ],
                        )
                    };
                    branch.push(rigid(end, thin * 0.6));
                    out.part("blades", twig)
                        .tube(&branch, 3, Vec2::new(0.4, 0.0), phase, 0.55);
                    // The branch ends in the middle of its spikelet.
                    out.part("seeds", seeds).ellipsoid(
                        end,
                        Vec3::new(thick, spikelet * 0.5, thick),
                        axis,
                        2,
                        4,
                        wind,
                    );
                    if !oat && detail >= 0.8 {
                        // And one more at the joint half-way along it.
                        out.part("seeds", seeds).ellipsoid(
                            branch[1].pos,
                            Vec3::new(thick, spikelet * 0.5, thick),
                            axis,
                            2,
                            4,
                            wind,
                        );
                    }
                }
            }
            stalk
        }
        SeedHead::Cattail => {
            // A cylinder around the stalk, sharing its joints, with the bare tip of the
            // stalk standing out above it.
            let head = g.height * r.range(0.12, 0.18) * size;
            let stalk = g.stalk(
                &[0.0, head * 0.07, head * 0.5, head * 0.93, head, head * 1.4],
                0.0,
            );
            let thick = p.width * 0.5 * size;
            let profile = [0.3, 1.0, 1.0, 1.0, 0.3];
            let body: Vec<TubePoint> = profile
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let joint = stalk.path[stalk.foot + i];
                    TubePoint {
                        radius: (thick * k).max(joint.radius * 1.2),
                        ..joint
                    }
                })
                .collect();
            out.part("seeds", seeds).tube(
                &body,
                detailed(7.0, detail, 4),
                Vec2::new(1.0, 1.0 / head.max(1e-4)),
                phase,
                0.0,
            );
            stalk
        }
        SeedHead::Plume => {
            // Feathers: soft strips that leave the stalk upwards and droop over.
            let head = g.height * r.range(0.26, 0.36) * size;
            let joints = detailed(7.0, detail, 3);
            let stalk = g.stalk(&even(head, joints), 0.3);
            let feathers = detailed(5.0, detail, 2);
            for j in 0..=joints as usize {
                let joint = stalk.path[stalk.foot + j];
                let dir = stalk.dirs[stalk.foot + j];
                let s = j as f32 / joints as f32;
                for k in 0..feathers {
                    let turn = spin + (j as u32 * feathers + k) as f32 * GOLDEN_ANGLE;
                    let radial = around(dir, turn);
                    let aim = (dir * 0.9 + radial * 0.32 + g.lean_dir * 0.15).normalize();
                    // The feather droops away from the stalk.
                    let inward = (dir - aim * aim.dot(dir)).normalize_or(-radial);
                    out.part("awns", awns).leaf(&Leaf {
                        base: joint.pos,
                        dir: aim,
                        normal: inward,
                        length: head * (0.5 - 0.25 * s) * r.range(0.8, 1.15),
                        width: (p.width * 0.7).max(head * 0.028) * size,
                        bend: -r.range(0.3, 0.8),
                        segments: detailed(3.0, detail, 2),
                        wind: Wind::new(joint.sway, 0.6, phase),
                        sway_gain: 0.05,
                        u_range: (0.02, 0.48),
                        taper: Some(feather_taper),
                        ..Leaf::default()
                    });
                }
            }
            stalk
        }
    }
}

/// The flower of a grass tuft, described the way the flower generator wants it.
fn flower_params(p: &GrassParams) -> FlowerParams {
    let s = p.flower_size.max(0.002);
    let inner = [0, 1, 2].map(|i| 0.6 * p.flower_color[i] + 0.4 * p.flower_centre[i]);
    let common = FlowerParams {
        petal_layers: 1,
        petal_color: p.flower_color,
        petal_inner: inner,
        centre_color: p.flower_centre,
        ..FlowerParams::default()
    };
    match p.flower {
        GrassFlower::Daisy => FlowerParams {
            petals: 12,
            petal_length: s * 0.4,
            petal_width: s * 0.13,
            cup: 0.08,
            curl: -0.15,
            pointed: 0.15,
            centre_size: s * 0.16,
            ..common
        },
        GrassFlower::Buttercup => FlowerParams {
            petals: 5,
            petal_length: s * 0.42,
            petal_width: s * 0.42,
            cup: 0.4,
            curl: 0.5,
            pointed: 0.0,
            centre_size: s * 0.12,
            ..common
        },
        GrassFlower::Bell => FlowerParams {
            petals: 5,
            petal_length: s * 0.95,
            petal_width: s * 0.5,
            cup: 0.85,
            curl: -0.7,
            pointed: 0.5,
            centre_size: s * 0.2,
            ..common
        },
        GrassFlower::Clover => FlowerParams {
            petals: 11,
            petal_layers: 4,
            petal_length: s * 0.42,
            petal_width: s * 0.14,
            cup: 0.1,
            curl: 0.3,
            pointed: 0.6,
            centre_size: s * 0.16,
            ..common
        },
    }
}

/// Builds the flower of one stalk and returns the stalk that carries it.
fn bloom_on_stalk(
    p: &GrassParams,
    bloom: &FlowerParams,
    detail: f32,
    r: &mut Rng,
    out: &mut Builder,
    g: &Grown,
) -> Stalk {
    let bell = p.flower == GrassFlower::Bell;
    // The top of the stalk curves over: a little under an open flower, right over
    // under a bell.
    let neck = (g.height * 0.1).max(p.flower_size * 1.5);
    let nod = if bell {
        r.range(1.3, 1.7)
    } else {
        r.range(0.1, 0.4)
    };
    let stalk = g.stalk(&even(neck, detailed(3.0, detail, 2)), nod);
    let top = stalk.path[stalk.path.len() - 1];
    let end = stalk.dirs[stalk.dirs.len() - 1];
    let axis = if bell {
        (end - Vec3::Y * 0.8).normalize_or(Vec3::NEG_Y)
    } else {
        // Open flowers look up more than the end of their stalk does.
        (end + Vec3::Y * 0.8).normalize_or(Vec3::Y)
    };
    let scale = r.range(0.85, 1.1);
    flower::head(
        bloom,
        detail * 0.7,
        r,
        out,
        top.pos,
        axis,
        scale,
        Wind::new(top.sway, 0.0, g.phase),
    );
    stalk
}
