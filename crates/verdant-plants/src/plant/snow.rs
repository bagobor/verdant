//! Snow lying on a conifer: a low heap on every spray of needles that faces the sky.
//!
//! It is laid on the finished plant, a heap to a card of needles, and takes nothing
//! from the plant's own random numbers: a tree grows the same with and without it.
//! Each heap stands on the four corners of its card and moves as they do, so it stays
//! on the tree in any wind.

use std::collections::HashMap;

use glam::Vec3;

use super::{Glow, Look, MaterialSpec, Part};
use crate::{
    meshdata::MeshData,
    rng::Rng,
    texture::{LeafShape, TextureSpec},
};

/// The part the snow is built into. It is not of the plant: it weighs nothing on it,
/// adds nothing to its height, and its glow and look settings pass it by.
pub const PART: &str = "snow";

const SNOW_SEED: u64 = 0x534e_4f57_4641_4c4c;

/// Fresh snow in open shade: white with a little of the sky in it.
const COLOR: [f32; 3] = [0.93, 0.95, 0.98];
/// A card tilted further from level than this (the height of its normal) holds none.
const STEEPEST: f32 = 0.35;
/// The share of the cards that face the sky which hold snow, with the least snow and
/// with the most.
const SHARE: (f32, f32) = (0.25, 0.9);
/// How high a heap stands in its middle against the shorter side of its card, with
/// the least snow and with the most, and the highest any stands, in metres.
const DEPTH: (f32, f32, f32) = (0.18, 0.4, 0.07);

/// Where the shoulders of a heap are: how far in from its foot towards its middle, and
/// how much of its height they stand at.
const SHOULDER: (f32, f32) = (0.45, 0.8);

/// Whether the part called `name` is snow.
pub fn is_part(name: &str) -> bool {
    name == PART
}

/// Snow on sprays that the leaf picture of `shape` and `spray` draws.
fn material(shape: LeafShape, spray: u32) -> MaterialSpec {
    MaterialSpec {
        texture: TextureSpec::Snow {
            color: COLOR,
            shape,
            spray,
        },
        roughness: 0.85,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// Lays snow on the cards of needles in `parts`: `amount` is 0 for none to 1 for a
/// heavy fall. Adds one part, [`PART`], and changes no other.
pub(crate) fn lay(parts: &mut Vec<Part>, amount: f32, seed: u32) {
    let amount = amount.clamp(0.0, 1.0);
    if amount <= 0.0 {
        return;
    }
    let mix = |(least, most): (f32, f32)| least + (most - least) * amount;
    let mut mesh = MeshData::default();
    // The snow is drawn on the picture of the first needles it finds: the sprays of
    // one tree are of one shape, whatever their colours.
    let mut picture = None;
    for part in parts.iter() {
        let TextureSpec::Leaf { shape, spray, .. } = part.material.texture else {
            continue;
        };
        // A pine's full level draws every needle as a card of its own. A heap to a
        // needle would add a quarter to the tree's triangles and look like nothing:
        // snow lies on sprays.
        let single = shape == LeafShape::Needle && spray <= 1;
        if !part.material.thin || single {
            continue;
        }
        picture.get_or_insert((shape, spray));
        let from = &part.mesh;
        let pinned: HashMap<u32, f32> = from.pinned.iter().copied().collect();
        // A card is a strip's quad: `a, a + 1, a + 3` and `a, a + 3, a + 2`. The
        // crests that stand on a card (`MeshData::crests`) are built otherwise, so
        // that none takes a heap.
        for quad in from.indices.as_chunks::<6>().0 {
            if quad[0] != quad[3] || quad[2] != quad[4] {
                continue;
            }
            let corners = [quad[0], quad[1], quad[2], quad[5]];
            let at = corners.map(|i| Vec3::from_array(from.positions[i as usize]));
            let middle = at.iter().sum::<Vec3>() * 0.25;
            let mut normal = (at[2] - at[0]).cross(at[3] - at[1]).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let shorter = at[0].distance(at[1]).min(at[1].distance(at[2]));
            if normal.y < STEEPEST {
                continue;
            }
            // The card's own numbers, from where it is: the same card holds the same
            // snow whatever else the level of detail draws.
            let place = middle
                .to_array()
                .map(|v| (v * 2000.0).round() as i64 as u64);
            let mut r = Rng::new(
                u64::from(seed)
                    ^ SNOW_SEED
                    ^ place[0].wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    ^ place[1].wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
                    ^ place[2].wrapping_mul(0x1656_67b1_9e37_79f9),
            );
            let level = ((normal.y - STEEPEST) / (0.8 - STEEPEST)).clamp(0.0, 1.0);
            if !r.chance(mix(SHARE) * level) {
                continue;
            }
            let depth = (mix((DEPTH.0, DEPTH.1)) * shorter * r.range(0.7, 1.2)).min(DEPTH.2);
            let rise = (Vec3::Y * 0.7 + normal * 0.3).normalize_or(Vec3::Y);
            // The snow lies on the card's own picture, so its corners are the card's.
            // Half the heaps are the mirror of the others, so that two side by side
            // do not lie in the same patches.
            let uvs = corners.map(|i| from.uvs[i as usize]);
            let across = uvs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), uv| {
                (lo.min(uv[0]), hi.max(uv[0]))
            });
            let mirrored = r.chance(0.5);
            let uv_of = |uv: [f32; 2]| {
                if mirrored {
                    [across.0 + across.1 - uv[0], uv[1]]
                } else {
                    uv
                }
            };
            let mean = |of: &dyn Fn(u32) -> f32| corners.iter().map(|&c| of(c)).sum::<f32>() * 0.25;
            let wind: [f32; 4] = std::array::from_fn(|k| match k {
                // A card's corners share their phase; the mean of phases a turn apart
                // would be neither's.
                3 => from.wind[corners[0] as usize][3],
                _ => mean(&|c| from.wind[c as usize][k]),
            });
            let limb: [f32; 6] = std::array::from_fn(|k| mean(&|c| from.limb[c as usize][k]));
            let uv_middle: [f32; 2] =
                std::array::from_fn(|k| uvs.iter().map(|uv| uv[k]).sum::<f32>() * 0.25);
            let between = |a: f32, b: f32| a + (b - a) * SHOULDER.0;
            // A heap is a mound: its foot on the corners of the card, its shoulders
            // part of the way in and most of the way up, its top over the middle.
            let first = mesh.positions.len() as u32;
            for ((&corner, pos), uv) in corners.iter().zip(at).zip(uvs) {
                let index = mesh.positions.len() as u32;
                mesh.positions.push(pos.to_array());
                // The foot keeps the card's own normals: a leaf flutters along its
                // normal, and a foot that faced another way would come off its card
                // in a wind.
                mesh.normals.push(from.normals[corner as usize]);
                mesh.uvs.push(uv_of(uv));
                mesh.wind.push(from.wind[corner as usize]);
                mesh.limb.push(from.limb[corner as usize]);
                // A corner that bends as if it were at another height takes its heap
                // with it.
                if let Some(&height) = pinned.get(&corner) {
                    mesh.pinned.push((index, height));
                }
            }
            for ((&corner, pos), uv) in corners.iter().zip(at).zip(uvs) {
                let outward = (pos - middle).normalize_or(normal);
                let shoulder = pos.lerp(middle, SHOULDER.0) + rise * depth * SHOULDER.1;
                mesh.positions.push(shoulder.to_array());
                mesh.normals
                    .push((rise + outward * 0.9).normalize_or(rise).to_array());
                mesh.uvs
                    .push(uv_of(std::array::from_fn(|k| between(uv[k], uv_middle[k]))));
                let own = from.wind[corner as usize];
                mesh.wind.push(std::array::from_fn(|k| match k {
                    3 => wind[3],
                    _ => between(own[k], wind[k]),
                }));
                let own = from.limb[corner as usize];
                mesh.limb
                    .push(std::array::from_fn(|k| between(own[k], limb[k])));
            }
            mesh.positions.push((middle + rise * depth).to_array());
            mesh.normals.push(rise.to_array());
            mesh.uvs.push(uv_of(uv_middle));
            mesh.wind.push(wind);
            mesh.limb.push(limb);
            // Its sides, from foot to shoulder, and its top, facing up and out.
            let facing_up = (at[1] - at[0]).cross(at[2] - at[0]).dot(normal) > 0.0;
            let mut face = |a: u32, b: u32, c: u32| {
                if facing_up {
                    mesh.indices.extend_from_slice(&[a, b, c]);
                } else {
                    mesh.indices.extend_from_slice(&[b, a, c]);
                }
            };
            for k in 0..4u32 {
                let (a, b) = (first + k, first + (k + 1) % 4);
                face(a, b, b + 4);
                face(a, b + 4, a + 4);
                face(a + 4, b + 4, first + 8);
            }
            // Small and smooth: a lower level takes none of it apart.
            mesh.fixed.extend(first..first + 9);
        }
    }
    if let Some((shape, spray)) = picture.filter(|_| !mesh.is_empty()) {
        parts.push(Part {
            name: PART,
            mesh,
            material: material(shape, spray),
        });
    }
}
