//! Every preset of every kind must give a sound mesh and a glTF file that parses.

use verdant_plants::{
    export::{ExportOptions, glb, glb_levels, write_glb},
    plant::{
        Face, Lod, Plant, PlantKind, PlantParams, PlantSpec, Remains, Wood, generate, generate_lods,
    },
};

/// The seeds every preset is tested at: 1, 7 and 23, or the range in `VERDANT_SEEDS`
/// (`VERDANT_SEEDS=1-200 cargo test --release`) for a longer sweep.
fn seeds() -> Vec<u32> {
    match std::env::var("VERDANT_SEEDS") {
        Ok(range) => {
            let (a, b) = range.split_once('-').unwrap_or((&range, &range));
            let parse = |s: &str| {
                s.trim()
                    .parse::<u32>()
                    .unwrap_or_else(|_| panic!("VERDANT_SEEDS: '{range}' is not a range"))
            };
            (parse(a)..=parse(b)).collect()
        }
        Err(_) => vec![1, 7, 23],
    }
}

/// How many levels of detail the level tests build: 4, or `VERDANT_LODS` (up to 6).
fn lod_count() -> usize {
    std::env::var("VERDANT_LODS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(4)
}

fn all_plants(detail: f32) -> Vec<(String, Plant)> {
    let mut out = Vec::new();
    // `VERDANT_PRESETS=lantern,finger` keeps the presets whose name holds one of the
    // words, for a long sweep over a few of them.
    let only = std::env::var("VERDANT_PRESETS").ok();
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            if let Some(only) = &only
                && !only
                    .split(',')
                    .any(|word| name.to_lowercase().contains(&word.trim().to_lowercase()))
            {
                continue;
            }
            for seed in seeds() {
                let mut spec = PlantSpec::preset(kind, i, seed);
                spec.detail = detail;
                out.push((
                    format!("{} / {name} / seed {seed}", kind.label()),
                    generate(&spec),
                ));
            }
        }
    }
    out
}

#[test]
fn meshes_are_sound() {
    for detail in [0.3, 1.0, 2.0] {
        for (name, plant) in all_plants(detail) {
            assert!(!plant.parts.is_empty(), "{name}: no parts");
            assert!(
                plant.height > 0.02 && plant.height < 40.0,
                "{name}: height {}",
                plant.height
            );
            for part in &plant.parts {
                let m = &part.mesh;
                let n = m.positions.len();
                assert!(n > 0, "{name}/{}: empty", part.name);
                assert_eq!(m.normals.len(), n, "{name}/{}", part.name);
                assert_eq!(m.uvs.len(), n, "{name}/{}", part.name);
                assert_eq!(m.wind.len(), n, "{name}/{}", part.name);
                assert_eq!(m.indices.len() % 3, 0, "{name}/{}", part.name);
                assert!(
                    m.indices.iter().all(|&i| (i as usize) < n),
                    "{name}/{}: index out of range",
                    part.name
                );
                assert!(
                    m.positions.iter().flatten().all(|v| v.is_finite()),
                    "{name}/{}: bad position",
                    part.name
                );
                for normal in &m.normals {
                    let len = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
                    assert!(
                        (len - 1.0).abs() < 1e-3,
                        "{name}/{}: normal length {len}",
                        part.name
                    );
                }
                for w in &m.wind {
                    assert!(
                        w.iter().all(|v| (0.0..=1.0).contains(v)),
                        "{name}/{}: wind weight {w:?}",
                        part.name
                    );
                }
            }
        }
    }
}

/// Solid parts are drawn with back faces culled, so their triangles must face outwards.
#[test]
fn solid_parts_face_outwards() {
    for (name, plant) in all_plants(1.0) {
        for part in plant.parts.iter().filter(|p| !p.material.thin) {
            let m = &part.mesh;
            let mut outward = 0usize;
            let mut total = 0usize;
            for t in m.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| glam::Vec3::from_array(m.positions[i as usize]));
                let face = (b - a).cross(c - a);
                if face.length_squared() < 1e-14 {
                    continue;
                }
                let normal = glam::Vec3::from_array(m.normals[t[0] as usize]);
                total += 1;
                outward += (face.dot(normal) > 0.0) as usize;
            }
            assert!(
                outward as f32 >= total as f32 * 0.97,
                "{name}/{}: only {outward} of {total} triangles face outwards",
                part.name
            );
        }
    }
}

#[test]
fn the_ground_does_not_move() {
    for (name, plant) in all_plants(1.0) {
        for part in &plant.parts {
            for (p, w) in part.mesh.positions.iter().zip(&part.mesh.wind) {
                if p[1] <= 0.0 {
                    assert_eq!(w[0], 0.0, "{name}/{}: bend at the ground", part.name);
                }
            }
        }
    }
}

#[test]
fn same_seed_same_plant() {
    let spec = PlantSpec::preset(PlantKind::Tree, 0, 42);
    let (a, b) = (generate(&spec), generate(&spec));
    assert_eq!(a.parts[0].mesh.positions, b.parts[0].mesh.positions);
    let other = generate(&PlantSpec::preset(PlantKind::Tree, 0, 43));
    assert_ne!(a.parts[0].mesh.positions, other.parts[0].mesh.positions);
}

#[test]
fn glb_parses() {
    for (name, plant) in all_plants(0.5) {
        for wind_as_color in [false, true] {
            let bytes = glb(
                &plant,
                &ExportOptions {
                    texture_size: 64,
                    wind_as_color,
                    lods: 1,
                    ..ExportOptions::default()
                },
            )
            .unwrap();
            let (doc, buffers, images) =
                gltf::import_slice(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(buffers.len(), 1);
            let mesh = doc.meshes().next().unwrap();
            assert_eq!(mesh.primitives().count(), plant.parts.len(), "{name}");
            assert!(!images.is_empty(), "{name}");
            let triangles: usize = mesh
                .primitives()
                .map(|p| p.indices().unwrap().count() / 3)
                .sum();
            assert_eq!(triangles, plant.triangle_count(), "{name}");
            for primitive in mesh.primitives() {
                let wind = primitive.attributes().any(|(semantic, _)| match semantic {
                    gltf::Semantic::Colors(0) => wind_as_color,
                    gltf::Semantic::Extras(n) => !wind_as_color && n == "WIND",
                    _ => false,
                });
                assert!(wind, "{name}: no wind attribute");
                for limb in ["LIMB_DIAGONAL", "LIMB_ACROSS"] {
                    assert!(
                        primitive.attributes().any(
                            |(semantic, _)| matches!(semantic, gltf::Semantic::Extras(n) if n == limb)
                        ),
                        "{name}: no {limb} attribute"
                    );
                }
            }
            let extras = doc
                .nodes()
                .next()
                .unwrap()
                .extras()
                .as_ref()
                .expect("node extras")
                .get()
                .to_string();
            let extras: serde_json::Value = serde_json::from_str(&extras).unwrap();
            let spec: PlantSpec =
                serde_json::from_value(extras["verdant"]["spec"].clone()).unwrap();
            assert_eq!(
                spec, plant.spec,
                "{name}: the spec does not survive a round trip"
            );
        }
    }
}

#[test]
fn plants_stay_compact() {
    let mut failures = Vec::new();
    for (name, plant) in all_plants(1.0) {
        if plant.radius >= plant.height * 1.5 + 0.5 {
            failures.push(format!(
                "{name}: radius {} for height {}",
                plant.radius, plant.height
            ));
        }
        for part in &plant.parts {
            let lowest = part
                .mesh
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::MAX, f32::min);
            if lowest <= -0.05 - plant.height * 0.03 {
                failures.push(format!(
                    "{name}: {} reach {lowest} m below the ground",
                    part.name
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// ---------------------------------------------------------------------------------------
// Nothing may float: every piece of a plant has to touch the rest of it, standing still
// and while the wind moves it.
// ---------------------------------------------------------------------------------------

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The same motion as `verdant-plants-bevy`'s `shaders/wind.wesl`, for a plant at the origin.
fn wind_offset(
    plant: &Plant,
    position: V3,
    normal: V3,
    weights: [f32; 4],
    limb: [f32; 6],
    strength: f32,
    time: f32,
) -> V3 {
    const TAU: f32 = std::f32::consts::TAU;
    let dir = [1.0, 0.0, 0.0];
    let side = [0.0, 0.0, 1.0];
    let height = plant.height;
    let wave = 0.6 * (-time * 1.2).sin() + 0.4 * (-time * 1.2 * 0.67 + 1.7).sin();
    let gusty = strength * (1.0 + 0.5 * wave).max(0.0);
    let bend = weights[0] * weights[0];
    let rate = plant.wind.rate;
    let rock = 1.0 + 0.18 * (time * 1.3 * rate).sin();
    let mut offset = mul(dir, gusty * rock * plant.wind.bend * height * bend);
    let lean = offset;
    let phase = weights[3] * TAU;
    let swaying = if plant.wind.limbs && gusty > 1.0 {
        1.0 + 0.6 * ((gusty - 1.0) / 0.6).tanh()
    } else {
        gusty
    };
    let swing = add(
        add(
            mul(dir, 0.7 * (time * 1.9 * rate + phase).sin()),
            mul(side, 0.5 * (time * 1.4 * rate + phase * 1.7).sin()),
        ),
        [0.0, 0.3 * (time * 2.3 * rate + phase * 0.6).sin(), 0.0],
    );
    // The limb matrix `[xx, yy, zz, xy, xz, yz]` times the swing.
    let l = limb;
    let turned = [
        l[0] * swing[0] + l[3] * swing[1] + l[4] * swing[2],
        l[3] * swing[0] + l[1] * swing[1] + l[5] * swing[2],
        l[4] * swing[0] + l[5] * swing[1] + l[2] * swing[2],
    ];
    offset = add(
        offset,
        mul(
            sub(mul(swing, weights[1]), turned),
            plant.wind.sway * height * swaying,
        ),
    );
    let flutter = weights[2] * plant.wind.flutter * gusty.min(3.0);
    let jitter = dot(position, [9.0, 13.0, 7.0]);
    offset = add(
        offset,
        mul(normal, flutter * (time * 11.0 + phase * 3.0 + jitter).sin()),
    );
    offset = add(
        offset,
        mul(
            dir,
            flutter * 0.5 * (time * 8.3 + phase * 5.0 + jitter * 0.7).sin(),
        ),
    );
    let h = (weights[0] * height).max(0.0001);
    let over = if plant.wind.limbs { lean } else { offset };
    let u = over[0].hypot(over[2]) / h;
    if u > 1e-4 {
        const STEEPEST: f32 = 0.5;
        let v = u.min(STEEPEST);
        let past = u - v;
        let across = v.sin() * v.sin() + past * (2.0 * v).sin();
        let up = 0.5 * (2.0 * v).sin() + past * (2.0 * v).cos();
        let less = 1.0 - across / (u * u);
        offset[0] -= over[0] * less;
        offset[2] -= over[2] * less;
        offset[1] -= h * (1.0 - up / u);
    }
    offset
}

fn closest_on_triangle(p: V3, [a, b, c]: [V3; 3]) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denom = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * denom), mul(ac, vc * denom)))
}

/// Does the segment `p`–`q` pass through the triangle?
fn segment_hits(p: V3, q: V3, [a, b, c]: [V3; 3]) -> bool {
    let (e1, e2, d) = (sub(b, a), sub(c, a), sub(q, p));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = sub(p, a);
    let u = dot(s, h) / det;
    let qv = cross(s, e1);
    let v = dot(d, qv) / det;
    let t = dot(e2, qv) / det;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
}

/// The square of the least distance between the segments `p1`–`q1` and `p2`–`q2`.
fn segments_apart(p1: V3, q1: V3, p2: V3, q2: V3) -> f32 {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (s, t);
    if a <= 1e-12 && e <= 1e-12 {
        return dot(r, r);
    }
    if a <= 1e-12 {
        (s, t) = (0.0, (f / e).clamp(0.0, 1.0));
    } else {
        let c = dot(d1, r);
        if e <= 1e-12 {
            (s, t) = ((-c / a).clamp(0.0, 1.0), 0.0);
        } else {
            let b = dot(d1, d2);
            let denom = a * e - b * b;
            let s0 = if denom > 1e-12 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                (s, t) = ((-c / a).clamp(0.0, 1.0), 0.0);
            } else if t0 > 1.0 {
                (s, t) = (((b - c) / a).clamp(0.0, 1.0), 1.0);
            } else {
                (s, t) = (s0, t0);
            }
        }
    }
    let d = sub(add(p1, mul(d1, s)), add(p2, mul(d2, t)));
    dot(d, d)
}

/// Whether two triangles pass through one another or come within `tolerance`: a corner
/// of one by the other, or an edge of one by an edge of the other. The edges count
/// because a needle card crosses its twig with the middle of an edge, and a twig drawn
/// to a point is thinner there than wind moves the two apart: on a fir's side branch
/// two metres long and a metre off the ground, 2.5 mm where the twig is 1.3 mm thick.
fn triangles_touch(s: [V3; 3], t: [V3; 3], tolerance: f32) -> bool {
    let near = |p: V3, tri: [V3; 3]| {
        let d = sub(p, closest_on_triangle(p, tri));
        dot(d, d) <= tolerance * tolerance
    };
    (0..3).any(|i| near(s[i], t) || near(t[i], s))
        || (0..3)
            .any(|i| segment_hits(s[i], s[(i + 1) % 3], t) || segment_hits(t[i], t[(i + 1) % 3], s))
        || (0..3).any(|i| {
            (0..3).any(|j| {
                segments_apart(s[i], s[(i + 1) % 3], t[j], t[(j + 1) % 3]) <= tolerance * tolerance
            })
        })
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

/// Names of the parts with triangles that aren't joined to the ground through the rest
/// of the plant, with how many triangles of each float.
fn floating_parts(plant: &Plant, strength: f32, time: f32) -> Vec<(String, usize)> {
    use std::collections::HashMap;
    let mut floating: HashMap<usize, usize> = HashMap::new();
    for (part, _) in floating_triangles(plant, strength, time) {
        *floating.entry(part).or_default() += 1;
    }
    let mut out: Vec<(String, usize)> = floating
        .into_iter()
        .map(|(part, count)| (plant.parts[part].name.to_string(), count))
        .collect();
    out.sort();
    out
}

/// Whether `p` lies in wood: whichever way one looks from it, wood is in the way within
/// `reach`. Two of the fourteen ways may be open, the two along the stem it lies in.
fn buried(p: V3, wood: &[[V3; 3]], reach: f32) -> bool {
    let near: Vec<[V3; 3]> = wood
        .iter()
        .copied()
        .filter(|t| {
            (0..3).all(|k| {
                let lo = t.iter().map(|c| c[k]).fold(f32::MAX, f32::min);
                let hi = t.iter().map(|c| c[k]).fold(f32::MIN, f32::max);
                lo <= p[k] + reach && hi >= p[k] - reach
            })
        })
        .collect();
    let mut open = 0;
    for x in -1..=1i32 {
        for y in -1..=1i32 {
            for z in -1..=1i32 {
                // Along the axes and the diagonals of a cube.
                let length = x * x + y * y + z * z;
                if length == 1 || length == 3 {
                    let way = mul(
                        [x as f32, y as f32, z as f32],
                        reach / (length as f32).sqrt(),
                    );
                    if !near.iter().any(|&t| segment_hits(p, add(p, way), t)) {
                        open += 1;
                    }
                }
            }
        }
    }
    open <= 2
}

/// The triangles that aren't joined to the ground through the rest of the plant: the
/// index of the part and of the triangle in it. A piece that lies wholly in the wood of
/// the plant doesn't count: it can't be seen. A twig starts on the axis of its stem, and
/// a coarse level of detail can leave a short one sealed in there.
fn floating_triangles(plant: &Plant, strength: f32, time: f32) -> Vec<(usize, usize)> {
    let moved: Vec<Vec<V3>> = plant
        .parts
        .iter()
        .map(|part| {
            let m = &part.mesh;
            (0..m.positions.len())
                .map(|i| {
                    add(
                        m.positions[i],
                        wind_offset(
                            plant,
                            m.positions[i],
                            m.normals[i],
                            m.wind[i],
                            m.limb[i],
                            strength,
                            time,
                        ),
                    )
                })
                .collect()
        })
        .collect();
    floating_where(plant, &moved)
}

/// [`floating_triangles`] of a plant whose vertices are at `moved`, part by part.
fn floating_where(plant: &Plant, moved: &[Vec<V3>]) -> Vec<(usize, usize)> {
    use std::collections::HashMap;
    let tolerance = 0.0005 + plant.height * 0.0005;
    let mut triangles: Vec<[V3; 3]> = Vec::new();
    let mut owner: Vec<usize> = Vec::new();
    let mut within: Vec<usize> = Vec::new();
    for (index, (part, moved)) in plant.parts.iter().zip(moved).enumerate() {
        let m = &part.mesh;
        let first = within.len();
        for t in m.indices.chunks(3) {
            triangles.push([
                moved[t[0] as usize],
                moved[t[1] as usize],
                moved[t[2] as usize],
            ]);
            owner.push(index);
            within.push(within.len() - first);
        }
    }
    let n = triangles.len() as u32;
    // The last node is the ground.
    let mut parent: Vec<u32> = (0..=n).collect();
    let union = |parent: &mut Vec<u32>, a: u32, b: u32| {
        let (a, b) = (find(parent, a), find(parent, b));
        if a != b {
            parent[a as usize] = b;
        }
    };

    // Triangles that share a corner belong together.
    let mut corners: HashMap<[i64; 3], u32> = HashMap::new();
    for (i, t) in triangles.iter().enumerate() {
        for p in t {
            let key = p.map(|v| (v as f64 * 2e5).round() as i64);
            let first = *corners.entry(key).or_insert(i as u32);
            union(&mut parent, i as u32, first);
        }
        if t.iter().any(|p| p[1] < 0.01 + plant.height * 0.01) {
            union(&mut parent, i as u32, n);
        }
    }

    // The rest have to touch or pass through one another. Each triangle goes into a
    // grid whose cells are about its own size, so a long one spans a few cells and not
    // thousands, and is tested against those of its own grid and of every coarser one.
    // Two triangles touch only if their boxes, grown by the tolerance, overlap; any such
    // pair meets in a cell of the coarser grid of the two.
    let boxes: Vec<(V3, V3)> = triangles
        .iter()
        .map(|t| {
            let lo = [0, 1, 2].map(|k| t.iter().map(|p| p[k]).fold(f32::MAX, f32::min) - tolerance);
            let hi = [0, 1, 2].map(|k| t.iter().map(|p| p[k]).fold(f32::MIN, f32::max) + tolerance);
            (lo, hi)
        })
        .collect();
    let finest = (plant.height / 60.0).clamp(0.004, 0.25);
    let level: Vec<usize> = boxes
        .iter()
        .map(|(lo, hi)| {
            let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
            let mut l = 0;
            while finest * ((1u32 << l) as f32) < extent && l < 24 {
                l += 1;
            }
            l
        })
        .collect();
    let levels = level.iter().max().map_or(0, |l| l + 1);
    let cells_of = |i: usize, l: usize| {
        let cell = finest * (1u32 << l) as f32;
        let (lo, hi) = boxes[i];
        let lo = lo.map(|v| (v / cell).floor() as i32);
        let hi = hi.map(|v| (v / cell).floor() as i32);
        (lo[0]..=hi[0]).flat_map(move |x| {
            (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z]))
        })
    };
    let mut grids: Vec<HashMap<[i32; 3], Vec<u32>>> = vec![HashMap::new(); levels];
    for i in 0..n as usize {
        for c in cells_of(i, level[i]) {
            grids[level[i]].entry(c).or_default().push(i as u32);
        }
    }
    let overlap = |a: usize, b: usize| {
        let ((alo, ahi), (blo, bhi)) = (boxes[a], boxes[b]);
        (0..3).all(|k| alo[k] <= bhi[k] && blo[k] <= ahi[k])
    };
    for a in 0..n as usize {
        for (l, grid) in grids.iter().enumerate().skip(level[a]) {
            for c in cells_of(a, l) {
                let Some(members) = grid.get(&c) else {
                    continue;
                };
                for &b in members {
                    let b = b as usize;
                    // A pair in one grid is met from both sides; test it once.
                    if (l == level[a] && b <= a) || !overlap(a, b) {
                        continue;
                    }
                    if find(&mut parent, a as u32) != find(&mut parent, b as u32)
                        && triangles_touch(triangles[a], triangles[b], tolerance)
                    {
                        union(&mut parent, a as u32, b as u32);
                    }
                }
            }
        }
    }

    let ground = find(&mut parent, n);
    let roots: Vec<u32> = (0..n).map(|i| find(&mut parent, i)).collect();
    let wood: Vec<[V3; 3]> = (0..n as usize)
        .filter(|&i| roots[i] == ground && matches!(plant.parts[owner[i]].name, "bark" | "stems"))
        .map(|i| triangles[i])
        .collect();
    let reach = plant.height * 0.1;
    let mut seen: HashMap<u32, bool> = HashMap::new();
    for i in (0..n as usize).filter(|&i| roots[i] != ground) {
        let piece = seen.entry(roots[i]).or_insert(false);
        *piece = *piece || !triangles[i].iter().all(|&p| buried(p, &wood, reach));
    }
    (0..n)
        .filter(|&i| roots[i as usize] != ground && seen[&roots[i as usize]])
        .map(|i| (owner[i as usize], within[i as usize]))
        .collect()
}

/// Prints where the floating triangles of one plant are. Not run by default:
/// `PROBE="grass 9 36 0.4 0 2.5 4.3" cargo test --release -- --ignored probe --nocapture`
/// (kind, preset, seed, detail, level of `VERDANT_LODS`, wind strength, time).
#[test]
#[ignore]
fn probe() {
    use std::collections::HashSet;
    let probe = std::env::var("PROBE").expect("PROBE");
    let f: Vec<&str> = probe.split_whitespace().collect();
    // `random` in place of a kind takes the random recipe of that number (see
    // `random_recipes_hold_together`) at that seed.
    let mut spec = if f[0] == "random" {
        let k: u64 = f[1].parse().unwrap();
        PlantSpec {
            seed: f[2].parse().unwrap(),
            detail: 1.0,
            params: PlantParams::Recipe(verdant_plants::plant::RecipeParams::random(
                &mut verdant_plants::rng::Rng::new(k * 7919 + 13),
            )),
        }
    } else {
        let kind = PlantKind::ALL
            .into_iter()
            .find(|k| k.label().to_lowercase() == f[0])
            .expect("kind");
        PlantSpec::preset(kind, f[1].parse().unwrap(), f[2].parse().unwrap())
    };
    spec.detail = f[3].parse().unwrap();
    // `AGE=0.2` grows it at that age.
    if let Ok(age) = std::env::var("AGE") {
        spec.params.growth_mut().expect("this kind ages").age = age.parse().unwrap();
    }
    // `SEASON=winter` shows it in that season.
    if let Ok(season) = std::env::var("SEASON") {
        spec.params.seasons_mut().season =
            verdant_plants::plant::Season::from_slug(&season).expect("season");
    }
    let level: usize = f[4].parse().unwrap();
    let plant = generate_lods(&spec, lod_count()).swap_remove(level).1;
    let (strength, time): (f32, f32) = (f[5].parse().unwrap(), f[6].parse().unwrap());
    println!("height {} radius {}", plant.height, plant.radius);
    let floating = floating_triangles(&plant, strength, time);
    let show = |part: usize, i: usize, what: &str| {
        let m = &plant.parts[part].mesh;
        let moved = add(
            m.positions[i],
            wind_offset(
                &plant,
                m.positions[i],
                m.normals[i],
                m.wind[i],
                m.limb[i],
                strength,
                time,
            ),
        );
        println!(
            "{} {what} v{i}: at {:?} moved {:?} wind {:?}",
            plant.parts[part].name, m.positions[i], moved, m.wind[i]
        );
    };
    let mut loose: HashSet<(usize, usize)> = HashSet::new();
    for &(part, triangle) in &floating {
        for &i in &plant.parts[part].mesh.indices[triangle * 3..triangle * 3 + 3] {
            if loose.insert((part, i as usize)) {
                show(part, i as usize, "loose");
            }
        }
    }
    // What the loose piece should have been joined to: the vertices still on the plant
    // around its foot, the loose vertex that sways least.
    let Some(&(part, foot)) = loose.iter().min_by(|a, b| {
        let sway = |&(part, i): &(usize, usize)| plant.parts[part].mesh.wind[i][1];
        sway(a).total_cmp(&sway(b)).then(a.cmp(b))
    }) else {
        return;
    };
    show(part, foot, "foot");
    let at = plant.parts[part].mesh.positions[foot];
    // An eighth field widens the search, in metres.
    let near = f.get(7).map_or(plant.height * 0.06, |m| m.parse().unwrap());
    for (index, other) in plant.parts.iter().enumerate() {
        let mut seen = HashSet::new();
        for &i in &other.mesh.indices {
            let i = i as usize;
            let p = other.mesh.positions[i];
            let apart = (0..3).map(|k| (p[k] - at[k]).powi(2)).sum::<f32>().sqrt();
            if apart < near && !loose.contains(&(index, i)) && seen.insert(i) {
                show(index, i, "near");
            }
        }
    }
}

/// The check behind `nothing_floats` has to see a piece that has come off: here the
/// leaves of a tree, moved to one side of it.
#[test]
fn loose_pieces_are_found() {
    let kind = PlantKind::ALL
        .into_iter()
        .find(|k| k.label().to_lowercase() == "tree")
        .expect("kind");
    let mut plant = generate_lods(&PlantSpec::preset(kind, 0, 1), 1)
        .swap_remove(0)
        .1;
    assert_eq!(floating_parts(&plant, 0.0, 0.0), vec![]);
    let aside = plant.radius * 4.0;
    let leaves = plant
        .parts
        .iter_mut()
        .find(|part| part.name == "leaves")
        .expect("leaves");
    for position in &mut leaves.mesh.positions {
        position[0] += aside;
    }
    let count = leaves.mesh.indices.len() / 3;
    assert_eq!(
        floating_parts(&plant, 0.0, 0.0),
        vec![("leaves".to_string(), count)]
    );
}

#[test]
fn nothing_floats() {
    let mut failures = Vec::new();
    for detail in [1.0, 0.4] {
        for (name, plant) in all_plants(detail) {
            // Still air, then a strong wind at two moments.
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                let floating = floating_parts(&plant, strength, time);
                if !floating.is_empty() {
                    failures.push(format!(
                        "{name}, detail {detail}, wind {strength} at {time} s: {floating:?}"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "parts not joined to the plant:\n{}",
        failures.join("\n")
    );
}

fn tree(preset: usize, change: impl FnOnce(&mut Wood)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, preset, 7);
    let PlantParams::Tree(params) = &mut spec.params else {
        panic!("tree presets hold tree parameters");
    };
    change(&mut params.wood);
    generate(&spec)
}

fn part<'a>(plant: &'a Plant, name: &str) -> &'a verdant_plants::meshdata::MeshData {
    &plant
        .parts
        .iter()
        .find(|p| p.name == name)
        .expect(name)
        .mesh
}

/// The colour of the leaf texture of the part `name`.
fn leaf_color(plant: &Plant, name: &str) -> [f32; 3] {
    let found = plant.parts.iter().find(|p| p.name == name).expect(name);
    match found.material.texture {
        verdant_plants::texture::TextureSpec::Leaf { color, .. } => color,
        _ => panic!("{name} is not a leaf"),
    }
}

fn mean_height(mesh: &verdant_plants::meshdata::MeshData) -> f32 {
    mesh.positions.iter().map(|p| p[1]).sum::<f32>() / mesh.positions.len() as f32
}

#[test]
fn weights_are_plausible() {
    for (name, plant) in all_plants(1.0) {
        let mass = plant.mass;
        assert!(
            mass.total() > 0.0 && mass.total().is_finite(),
            "{name}: weight {mass:?}"
        );
        for part in &plant.parts {
            let kg = match part.name {
                "bark" => mass.wood,
                "leaves" => mass.leaves,
                "fruits" | "cones" | "unripe cones" => mass.fruits,
                _ => continue,
            };
            assert!(kg > 0.0, "{name}: {} weigh nothing", part.name);
        }
    }
    // An oak of six and a half metres: hundreds of kilograms, most of it wood.
    let oak = generate(&PlantSpec::preset(PlantKind::Tree, 0, 7)).mass;
    assert!((150.0..3000.0).contains(&oak.total()), "oak weighs {oak:?}");
    assert!(oak.wood > oak.leaves * 3.0, "oak: {oak:?}");
    // A tuft of grass: grams.
    let grass = generate(&PlantSpec::preset(PlantKind::Grass, 0, 7)).mass;
    assert!(grass.total() < 0.5, "grass weighs {grass:?}");
    // Denser wood is heavier.
    let light = tree(0, |w| w.density = 400.0).mass.wood;
    let heavy = tree(0, |w| w.density = 1200.0).mass.wood;
    assert!(heavy > light * 2.5, "{light} kg and {heavy} kg");
}

#[test]
fn flexible_wood_sags_under_its_load() {
    // The apple tree carries fruit.
    let stiff = tree(2, |w| w.flexibility = 0.2);
    let limp = tree(2, |w| w.flexibility = 10.0);
    let (stiff, limp) = (
        mean_height(part(&stiff, "leaves")),
        mean_height(part(&limp, "leaves")),
    );
    assert!(
        limp < stiff - 0.02,
        "leaves at {stiff} m (stiff) and {limp} m (flexible)"
    );
}

#[test]
fn weak_wood_grows_thicker_branches() {
    let strong = tree(2, |w| w.strength = 150.0).mass.wood;
    let weak = tree(2, |w| w.strength = 1.0).mass.wood;
    assert!(
        weak > strong * 1.05,
        "{strong} kg (strong) and {weak} kg (weak)"
    );
}

#[test]
fn bark_thickens_the_trunk_from_the_ground_up() {
    let wood = Wood {
        bark_base: 0.08,
        bark_top: 0.01,
        bark_falloff: 1.0,
        ..Wood::default()
    };
    assert!((wood.bark_thickness(0.0) - 0.08).abs() < 1e-6);
    assert!((wood.bark_thickness(1.0) - 0.01).abs() < 1e-6);
    assert!((wood.bark_thickness(0.5) - 0.045).abs() < 1e-6);
    let steep = Wood {
        bark_falloff: 3.0,
        ..wood
    };
    assert!(steep.bark_thickness(0.5) < wood.bark_thickness(0.5));

    // Width of the plant at the ground.
    let foot = |plant: &Plant| {
        part(plant, "bark")
            .positions
            .iter()
            .filter(|p| p[1] < 0.02)
            .map(|p| p[0].hypot(p[2]))
            .fold(0.0f32, f32::max)
    };
    let bare = tree(0, |w| (w.bark_base, w.bark_top) = (0.0, 0.0));
    let thick = tree(0, |w| (w.bark_base, w.bark_top) = (0.08, 0.0));
    assert!(
        foot(&thick) > foot(&bare) + 0.05,
        "{} m and {} m",
        foot(&bare),
        foot(&thick)
    );
    // The gradient: the same bark leaves the top of the tree as it was.
    assert!((thick.height - bare.height).abs() < 0.02);
}

#[test]
fn conifer_branches_and_palm_fronds_sag_too() {
    let grow = |kind: PlantKind, part_name: &str, flexibility: f32| {
        let mut spec = PlantSpec::preset(kind, 0, 7);
        match &mut spec.params {
            PlantParams::Conifer(p) => p.wood.flexibility = flexibility,
            PlantParams::Palm(p) => p.wood.flexibility = flexibility,
            _ => unreachable!(),
        }
        // Without posture control, which keeps most of these from sagging at all.
        match &mut spec.params {
            PlantParams::Conifer(p) => p.wood.reaction = 0.0,
            PlantParams::Palm(p) => p.wood.reaction = 0.0,
            _ => unreachable!(),
        }
        mean_height(part(&generate(&spec), part_name))
    };
    for (kind, part_name) in [(PlantKind::Conifer, "needles"), (PlantKind::Palm, "fronds")] {
        let (stiff, limp) = (grow(kind, part_name, 0.2), grow(kind, part_name, 10.0));
        assert!(
            limp < stiff - 0.05,
            "{kind:?}: {part_name} at {stiff} m (stiff) and {limp} m (flexible)"
        );
    }
}

#[test]
fn grass_grows_every_seed_head_and_flower() {
    use verdant_plants::plant::{GrassFlower, SeedHead};
    let grass = |change: &dyn Fn(&mut verdant_plants::plant::GrassParams), detail: f32| {
        let mut spec = PlantSpec::preset(PlantKind::Grass, 0, 7);
        spec.detail = detail;
        let PlantParams::Grass(params) = &mut spec.params else {
            panic!("grass presets hold grass parameters");
        };
        change(params);
        generate(&spec)
    };
    let attached = |name: &str, plant: &Plant| {
        for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
            let floating = floating_parts(plant, strength, time);
            assert!(
                floating.is_empty(),
                "{name}, wind {strength} at {time} s: {floating:?}"
            );
        }
    };
    let plain = grass(&|_| {}, 1.0);
    for detail in [1.0, 0.4] {
        for head in SeedHead::ALL {
            for size in [0.5, 1.0, 2.0] {
                let plant = grass(
                    &|p| {
                        p.seed_heads = 0.5;
                        p.seed_head = head;
                        p.seed_size = size;
                    },
                    detail,
                );
                attached(&format!("{head:?} x{size}, detail {detail}"), &plant);
                let made = if head == SeedHead::Plume {
                    "awns"
                } else {
                    "seeds"
                };
                assert!(!part(&plant, made).is_empty());
                assert!(
                    plant.mass.fruits > 0.0,
                    "{head:?}: seed heads weigh nothing"
                );
            }
        }
        for flower in GrassFlower::ALL {
            let plant = grass(
                &|p| {
                    p.flowers = 0.4;
                    p.flower = flower;
                },
                detail,
            );
            attached(&format!("{flower:?}, detail {detail}"), &plant);
            assert!(!part(&plant, "petals").is_empty());
            assert!(
                plant.mass.flowers > 0.0,
                "{flower:?}: flowers weigh nothing"
            );
        }
    }
    // The types really differ, and grass without stalks is what it was.
    let shapes: Vec<usize> = SeedHead::ALL
        .into_iter()
        .map(|head| {
            grass(
                &|p| {
                    p.seed_heads = 0.5;
                    p.seed_head = head;
                },
                1.0,
            )
            .parts
            .iter()
            .map(|part| part.mesh.triangle_count())
            .sum()
        })
        .collect();
    for (i, a) in shapes.iter().enumerate() {
        assert!(
            !shapes[..i].contains(a),
            "two seed heads are alike: {shapes:?}"
        );
    }
    assert!(plain.parts.iter().all(|p| p.name == "blades"));
    assert_eq!(plain.mass.flowers, 0.0);
}

/// Whether two plants are the same meshes.
fn same(a: &Plant, b: &Plant) -> bool {
    a.parts.len() == b.parts.len()
        && a.parts.iter().zip(&b.parts).all(|(x, y)| {
            x.name == y.name
                && x.mesh.positions == y.mesh.positions
                && x.mesh.indices == y.mesh.indices
                && x.mesh.wind == y.mesh.wind
                && x.mesh.glow == y.mesh.glow
                // Atlases and palettes compare by a hash of what they draw.
                && x.material.texture == y.material.texture
        })
}

/// A folder of its own for the files of one test.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("verdant-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn parameter_files_load_what_was_saved() {
    let dir = scratch("params");
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            let mut spec = PlantSpec::preset(kind, preset, 77);
            spec.detail = 0.8;
            let file = dir.join(format!("{}_{preset}.json", kind.slug()));
            spec.save(&file).unwrap();
            assert_eq!(PlantSpec::load(&file).unwrap(), spec, "{}", file.display());
            assert_eq!(PlantSpec::from_json(&spec.to_json()).unwrap(), spec);
        }
    }
    // What a file leaves out keeps its default value.
    let sparse = PlantSpec::from_json(r#"{ "params": { "Fern": { "fronds": 5 } } }"#).unwrap();
    assert_eq!((sparse.seed, sparse.detail), (0, 1.0));
    let PlantParams::Fern(fern) = &sparse.params else {
        panic!("a fern was asked for");
    };
    assert_eq!(fern.fronds, 5);
    assert!(fern.frond_length > 0.0);
    // A name the plant does not have is an error that says where it is and what was
    // likely meant: dropped in silence, a misspelt file would grow the default plant.
    let misspelt =
        r#"{ "params": { "Fern": { "frond": 5, "glow": { "leaves": { "strenght": 1 } } } } }"#;
    let error = PlantSpec::from_json(misspelt).unwrap_err().to_string();
    assert!(
        error.contains("'params.Fern.frond' (did you mean 'fronds'?)"),
        "{error}"
    );
    assert!(
        error.contains("'params.Fern.glow.leaves.strenght' (did you mean 'strength'?)"),
        "{error}"
    );
    assert!(PlantSpec::from_json(r#"{ "sed": 1, "params": { "Fern": {} } }"#).is_err());
    // A short name far from every parameter is refused without a guess.
    let error = PlantSpec::from_json(r#"{ "set": 1, "params": { "Fern": {} } }"#)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("'set'") && !error.contains("did you mean"),
        "{error}"
    );
    let rule = r#"{ "params": { "Recipe": { "rules": [{ "lenght": 1.0 }] } } }"#;
    let error = PlantSpec::from_json(rule).unwrap_err().to_string();
    assert!(error.contains("'params.Recipe.rules[0].lenght'"), "{error}");
    // A broken file is an error, not a panic or a default plant.
    assert!(PlantSpec::from_json("{ \"params\": { \"Shrub\": {} } }").is_err());
    std::fs::write(dir.join("broken.json"), "not json").unwrap();
    assert!(PlantSpec::load(&dir.join("broken.json")).is_err());
    assert!(PlantSpec::load(&dir.join("missing.json")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn levels_of_detail_are_the_same_plant_with_less() {
    let levels = Lod::levels(4);
    assert!(levels[0].is_full());
    assert!(
        levels
            .windows(2)
            .all(|w| w[1].keep < w[0].keep && w[1].mesh < w[0].mesh)
    );
    assert_eq!(Lod::levels(0).len(), 1);
    assert_eq!(Lod::levels(99).len(), 6);

    let mut failures = Vec::new();
    let count = lod_count().clamp(2, 6);
    for (name, full) in all_plants(1.0) {
        let lods = generate_lods(&full.spec, count);
        assert_eq!(lods.len(), count, "{name}");
        assert_eq!(lods[0].1.triangle_count(), full.triangle_count(), "{name}");
        let counts: Vec<usize> = lods.iter().map(|(_, p)| p.triangle_count()).collect();
        // Up to four levels each is lighter than the one before. With five or six a small
        // plant runs out of parts to leave out (a tulip is down to its stem, a leaf and
        // its petals), so the last levels may come out the same, never heavier.
        let lighter = counts
            .windows(2)
            .enumerate()
            .all(|(i, w)| w[1] < w[0] || (i >= 3 && w[1] == w[0]));
        if !lighter {
            failures.push(format!(
                "{name}: every level has to be lighter than the one before: {counts:?}"
            ));
        }
        // Crowns of twigs and leaves thin out a lot; a single flower has little to lose.
        let share = match full.spec.kind() {
            PlantKind::Tree | PlantKind::Bush | PlantKind::Conifer => 0.5,
            _ => 0.75,
        };
        if counts[count - 1] as f32 > counts[0] as f32 * share {
            failures.push(format!(
                "{name}: the last level saves too little: {counts:?}"
            ));
        }
        for (index, (lod, plant)) in lods.iter().enumerate().skip(1) {
            if !same(plant, &full.at_lod(lod)) {
                failures.push(format!("{name}, level {index}: not what at_lod gives"));
            }
            // Same size, weight and wind, so levels swap unnoticed.
            if (plant.height, plant.radius, plant.mass) != (full.height, full.radius, full.mass) {
                failures.push(format!("{name}, level {index}: size or weight differs"));
            }
            // The wood is the same wood: nothing of a level reaches far outside the
            // full plant.
            for part in &plant.parts {
                let (_, hi) = part.mesh.bounds().unwrap();
                if hi.y > full.height * 1.25 + 0.05 {
                    failures.push(format!(
                        "{name}, level {index}: {} reaches {} m on a {} m plant",
                        part.name, hi.y, full.height
                    ));
                }
                if !part
                    .mesh
                    .wind
                    .iter()
                    .flatten()
                    .all(|w| (0.0..=1.0).contains(w))
                {
                    failures.push(format!("{name}, level {index}: wind weights out of range"));
                }
            }
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                let floating = floating_parts(plant, strength, time);
                if !floating.is_empty() {
                    failures.push(format!(
                        "{name}, level {index}, wind {strength} at {time} s: {floating:?}"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "levels of detail:\n{}",
        failures.join("\n")
    );
}

#[test]
fn glb_holds_the_levels_of_detail() {
    for (kind, preset) in [
        (PlantKind::Tree, 0),
        (PlantKind::Conifer, 0),
        (PlantKind::Grass, 4),
    ] {
        let plant = generate(&PlantSpec::preset(kind, preset, 3));
        let options = ExportOptions {
            texture_size: 64,
            lods: 4,
            ..ExportOptions::default()
        };
        let bytes = glb(&plant, &options).unwrap();
        let (doc, _, images) = gltf::import_slice(&bytes).unwrap();
        // Only the full plant is in the scene; it lists the lower levels.
        let scene: Vec<_> = doc.default_scene().unwrap().nodes().collect();
        assert_eq!(scene.len(), 1);
        assert_eq!(doc.nodes().count(), 4);
        let mut counts = Vec::new();
        for (index, node) in doc.nodes().enumerate() {
            assert!(node.name().unwrap().ends_with(&format!("_LOD{index}")));
            let mesh = node.mesh().unwrap();
            counts.push(
                mesh.primitives()
                    .map(|p| p.indices().unwrap().count() / 3)
                    .sum::<usize>(),
            );
        }
        assert_eq!(counts[0], plant.triangle_count());
        assert!(counts.windows(2).all(|w| w[1] < w[0]), "{counts:?}");
        // The levels share materials and textures.
        assert_eq!(doc.materials().count(), plant.parts.len());
        let single = glb(
            &plant,
            &ExportOptions {
                lods: 1,
                ..options.clone()
            },
        )
        .unwrap();
        let (single_doc, _, single_images) = gltf::import_slice(&single).unwrap();
        assert_eq!(images.len(), single_images.len());
        assert_eq!(single_doc.nodes().count(), 1);

        let json: serde_json::Value = {
            let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            serde_json::from_slice(&bytes[20..20 + length]).unwrap()
        };
        assert_eq!(json["extensionsUsed"][0], "MSFT_lod");
        let node = &json["nodes"][0];
        assert_eq!(
            node["extensions"]["MSFT_lod"]["ids"],
            serde_json::json!([1, 2, 3])
        );
        assert_eq!(
            node["extras"]["MSFT_screencoverage"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        let listed = node["extras"]["verdant"]["lods"].as_array().unwrap();
        for (level, count) in listed.iter().zip(&counts) {
            assert_eq!(level["triangles"], *count);
        }
    }
}

#[test]
fn export_writes_level_and_parameter_files() {
    let dir = scratch("export");
    let spec = PlantSpec::preset(PlantKind::Bush, 1, 5);
    let plant = generate(&spec);
    let path = dir.join("bush.glb");
    let written = write_glb(
        &plant,
        &path,
        &ExportOptions {
            texture_size: 64,
            lods: 3,
            lod_files: true,
            params_file: true,
            ..ExportOptions::default()
        },
    )
    .unwrap();
    let names: Vec<String> = written
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["bush.glb", "bush_lod1.glb", "bush_lod2.glb", "bush.json"]
    );
    let mut last = usize::MAX;
    for file in &written[..3] {
        let (doc, _, _) = gltf::import(file).unwrap();
        assert_eq!(doc.nodes().count(), 1);
        let triangles: usize = doc
            .meshes()
            .flat_map(|m| m.primitives())
            .map(|p| p.indices().unwrap().count() / 3)
            .sum();
        assert!(triangles < last, "{}", file.display());
        last = triangles;
    }
    // The parameter file gives the same plant back.
    let loaded = PlantSpec::load(&written[3]).unwrap();
    assert_eq!(loaded, spec);
    assert!(same(&generate(&loaded), &plant));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn every_level_is_optimized_for_the_graphics_card() {
    use std::collections::HashSet;
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            let spec = PlantSpec::preset(kind, preset, 5);
            for (level, (_, plant)) in generate_lods(&spec, lod_count()).iter().enumerate() {
                for part in &plant.parts {
                    let name = format!("{} {preset} LOD{level} {}", kind.label(), part.name);
                    let mesh = &part.mesh;
                    let n = mesh.positions.len();
                    assert!(
                        mesh.normals.len() == n && mesh.uvs.len() == n && mesh.wind.len() == n,
                        "{name}"
                    );
                    // No two vertices are the same, and every one is used.
                    let bits =
                        |v: &[f32]| v.iter().map(|f| (f + 0.0).to_bits()).collect::<Vec<_>>();
                    let distinct: HashSet<Vec<u32>> = (0..n)
                        .map(|i| {
                            [
                                bits(&mesh.positions[i]),
                                bits(&mesh.normals[i]),
                                bits(&mesh.uvs[i]),
                                bits(&mesh.wind[i]),
                            ]
                            .concat()
                        })
                        .collect();
                    assert_eq!(distinct.len(), n, "{name}: repeated vertices");
                    let used: HashSet<u32> = mesh.indices.iter().copied().collect();
                    assert_eq!(used.len(), n, "{name}: unused vertices");
                    // Vertices are stored in the order the triangles first ask for them.
                    let mut next = 0;
                    for &i in &mesh.indices {
                        assert!(i <= next, "{name}: vertices out of order");
                        next = next.max(i + 1);
                    }
                    // Optimizing again finds nothing to remove and loses no triangle.
                    let mut again = mesh.clone();
                    again.optimize();
                    assert_eq!(again.positions.len(), n, "{name}");
                    assert_eq!(again.triangle_count(), mesh.triangle_count(), "{name}");
                    assert!(
                        (again.area() - mesh.area()).abs() <= mesh.area() * 1e-4,
                        "{name}"
                    );
                    // A vertex is worked out once at least. A far leaf on its stalk has
                    // seven to three triangles, and they share none of them.
                    let least = n as f32 / mesh.triangle_count() as f32;
                    assert!(
                        mesh.cache_misses_per_triangle() <= least.max(2.0),
                        "{name}: {} vertices worked out per triangle",
                        mesh.cache_misses_per_triangle()
                    );
                }
            }
        }
    }
}

#[test]
fn the_simplifier_takes_triangles_out_of_the_lower_levels() {
    let (mut with, mut without) = (0, 0);
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            let full = generate(&PlantSpec::preset(kind, preset, 3));
            for lod in Lod::levels(4) {
                let plain = full.at_lod(&Lod {
                    simplify: 0.0,
                    ..lod
                });
                let simplified = full.at_lod(&lod);
                let name = format!("{} {preset}", kind.label());
                assert!(
                    simplified.triangle_count() <= plain.triangle_count(),
                    "{name}"
                );
                // Leaves, needles, blades and petals are left as they are.
                for (a, b) in simplified.parts.iter().zip(&plain.parts) {
                    if a.material.thin {
                        if !full.spec.params.single_leaves() {
                            assert_eq!(a.mesh.positions, b.mesh.positions, "{name} {}", a.name);
                            assert_eq!(a.mesh.indices, b.mesh.indices, "{name} {}", a.name);
                            continue;
                        }
                        // Only the foot of a single leaf's stalk follows its twig, which
                        // loses joints, and the triangles are stored in another order.
                        assert_eq!(a.mesh.triangle_count(), b.mesh.triangle_count());
                        let room = lod.simplify * full.height * 1.01;
                        for p in &a.mesh.positions {
                            let kept = b.mesh.positions.iter().any(|q| {
                                let gap = sub(*p, *q);
                                dot(gap, gap) <= room * room
                            });
                            assert!(kept, "{name} {}: nothing was at {p:?}", a.name);
                        }
                    }
                }
                if lod.simplify == 0.0 {
                    assert!(same(&simplified, &plain), "{name}");
                } else if matches!(kind, PlantKind::Tree | PlantKind::Bush | PlantKind::Conifer) {
                    with += simplified.triangle_count();
                    without += plain.triangle_count();
                }
            }
        }
    }
    println!("woody plants, levels 1 to 3: {with} triangles, {without} without the simplifier");
    assert!(with * 100 <= without * 97, "{with} of {without}");
}

/// Trees stand several times below the height at which their trunk would buckle under
/// its own weight (McMahon found a margin of about four for record trees).
#[test]
fn trunks_stand_well_below_their_buckling_height() {
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            let spec = PlantSpec::preset(kind, i, 1);
            let mut least = 3.0;
            // Birches are slender: measured ones, 17.4 m tall on 18.6 cm, stand 1.5 times
            // below (Dubois et al. 2021).
            if *name == "Birch" {
                least = 2.5;
            }
            let (wood, radius, height) = match &spec.params {
                PlantParams::Bush(p) | PlantParams::Tree(p) => {
                    // A bramble's canes are no columns: they are too thin for their length
                    // to stand up straight, and arch over.
                    if p.panicle > 0.0 {
                        least = 2.0;
                    }
                    // The thinnest stems of a bush are 0.7 times as thick as the thickest.
                    let thinnest = if p.stems > 1 { 0.7 } else { 1.0 };
                    (p.wood, p.trunk_radius * thinnest, p.height)
                }
                PlantParams::Conifer(p) => (p.wood, p.trunk_radius, p.height),
                PlantParams::Palm(p) => (p.wood, p.trunk_radius, p.height),
                _ => continue,
            };
            let margin = wood.buckling_height(radius) / height;
            assert!(
                margin >= least,
                "{name}: only {margin:.1} times below buckling"
            );
        }
    }
}

/// Every tree, bush, conifer and palm, at every age, has stems for what it carries:
/// wood enough to feed its leaves, a column that does not buckle, a foot a gale does
/// not break. `generate` thickens a stem that falls short; at its own age no preset
/// does, so each is grown from its parameters as they are.
#[test]
fn stems_stand_by_what_they_carry() {
    use verdant_plants::plant::{LEAST_BUCKLING, LEAST_GALE, LEAST_PIPE};
    for kind in [
        PlantKind::Tree,
        PlantKind::Bush,
        PlantKind::Conifer,
        PlantKind::Palm,
    ] {
        for (i, name) in kind.presets().iter().enumerate() {
            let own = PlantSpec::preset(kind, i, 1);
            let mature = own.params.growth().unwrap().mature;
            for age in ages().into_iter().chain([mature]) {
                let plant = generate(&aged(kind, i, 1, age));
                let (s, wood) = (plant.stature, plant.spec.params.wood().unwrap());
                let name = format!("{} / {name} / age {age}", kind.label());
                assert!(s.stems >= 1, "{name}: no stem leaves the ground");
                // The second growth is near enough within a few hundredths.
                assert!(
                    s.pipe() >= LEAST_PIPE * 0.97,
                    "{name}: {:.2e} m² of stem per m² of leaf",
                    s.pipe()
                );
                assert!(
                    s.buckling(wood, plant.height) >= LEAST_BUCKLING * 0.97,
                    "{name}: {:.1} times below buckling",
                    s.buckling(wood, plant.height)
                );
                assert!(
                    s.gale(wood) >= LEAST_GALE * 0.97,
                    "{name}: breaks at {:.0} m/s",
                    s.gale(wood)
                );
                if age == mature {
                    assert_eq!(plant.spec.params, own.params, "{name}: thickened");
                }
            }
        }
    }
    // A wire under an oak's crown is thickened; lower levels are grown from the same
    // stem and report the same measures.
    let mut spec = PlantSpec::preset(PlantKind::Tree, 0, 1);
    let PlantParams::Tree(p) = &mut spec.params else {
        panic!("tree presets hold tree parameters");
    };
    let asked = p.height / 400.0;
    p.trunk_radius = asked;
    let wire = generate(&spec);
    let PlantParams::Tree(p) = &wire.spec.params else {
        unreachable!()
    };
    assert!(
        p.trunk_radius > asked * 1.5,
        "{} for {asked}",
        p.trunk_radius
    );
    let wood = &p.wood;
    assert!(wire.stature.wanting(wood, wire.height) <= 1.03);
    let level = wire.at_lod(&Lod::levels(4)[2]);
    assert_eq!(level.stature, wire.stature);
    assert_eq!(level.spec.params, wire.spec.params);
}

/// A tree preset with its parameters changed.
fn grown(preset: usize, change: impl FnOnce(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, preset, 7);
    let PlantParams::Tree(params) = &mut spec.params else {
        panic!("tree presets hold tree parameters");
    };
    change(params);
    generate(&spec)
}

#[test]
fn twigs_left_in_the_dark_are_shed() {
    // The elm sheds the most of the presets: as much as a plant may, at its own setting.
    const ELM: usize = 16;
    let leaves = |plant: &Plant| part(plant, "leaves").triangle_count();
    let kept = grown(ELM, |p| p.shed = 0.0);
    let modest = grown(ELM, |p| p.shed = 0.08);
    let greedy = grown(ELM, |p| p.shed = 0.4);
    assert!(
        leaves(&greedy) < leaves(&modest) && leaves(&modest) < leaves(&kept),
        "{} / {} / {} leaf triangles",
        leaves(&kept),
        leaves(&modest),
        leaves(&greedy)
    );
    // However much light it asks for, a plant keeps most of its twigs.
    assert!(leaves(&greedy) * 2 > leaves(&kept));
    // What is shed leaves nothing behind in the air.
    assert!(floating_parts(&greedy, 2.5, 1.7).is_empty());

    // Competition moves the branches without shedding any.
    const POPLAR: usize = 15;
    let even = grown(POPLAR, |p| (p.light, p.shed) = (0.0, 0.0));
    let lit = grown(POPLAR, |p| p.shed = 0.0);
    assert!(!same(&even, &lit));
    assert!(leaves(&lit) * 10 > leaves(&even) * 9);
    // A tufted shoot has fewer leaves in the shade, but it is still there.
    let wood = |plant: &Plant| {
        let parts = plant.parts.iter().filter(|p| p.name != "leaves");
        parts.map(|p| p.mesh.triangle_count()).sum::<usize>()
    };
    let even = grown(0, |p| (p.light, p.shed) = (0.0, 0.0));
    let lit = grown(0, |p| p.shed = 0.0);
    assert!(!same(&even, &lit));
    assert!(wood(&lit) * 10 > wood(&even) * 9);
    assert!(leaves(&lit) < leaves(&even));
}

#[test]
fn files_from_before_light_and_posture_grow_what_they_did() {
    // A parameter file written before these were added holds none of them.
    let spec = PlantSpec::preset(PlantKind::Tree, 0, 7);
    let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
    let params = json["params"]["Tree"].as_object_mut().unwrap();
    assert!(params.remove("light").is_some() && params.remove("shed").is_some());
    assert!(
        params["wood"]
            .as_object_mut()
            .unwrap()
            .remove("reaction")
            .is_some()
    );
    let old = PlantSpec::from_json(&json.to_string()).unwrap();
    let PlantParams::Tree(p) = &old.params else {
        panic!("a tree")
    };
    assert_eq!((p.light, p.shed, p.wood.reaction), (0.0, 0.0, 0.0));
}

#[test]
fn branches_hold_themselves_up_against_their_load() {
    // The apple tree carries fruit on thin twigs; limp wood shows what that does.
    let apple = |reaction: f32| {
        let plant = tree(2, |w| (w.flexibility, w.reaction) = (4.0, reaction));
        mean_height(part(&plant, "leaves"))
    };
    let (dead, usual, strong) = (apple(0.0), apple(2.0), apple(30.0));
    assert!(
        dead < usual - 0.03 && usual < strong - 0.01,
        "leaves at {dead} m, {usual} m and {strong} m"
    );
}

#[test]
fn wind_moves_a_plant_by_its_size() {
    // How far the twigs swing and the top leans, metres, in wind of strength 1.
    let moves = |plant: &Plant| {
        (
            plant.wind.sway * plant.height,
            plant.wind.bend * plant.height,
        )
    };
    let oak = grown(0, |_| {});
    assert!(oak.wind.limbs);
    let (sway, lean) = moves(&oak);
    assert!((0.02..1.0).contains(&sway), "twigs swing {sway} m");
    assert!((0.0002..0.05).contains(&lean), "the top leans {lean} m");
    // A stout trunk does not swing on its own; its twigs do.
    let bark = part(&oak, "bark");
    let top = bark.wind.iter().map(|w| w[1]).fold(0.0f32, f32::max);
    assert!(top > 0.1, "{top}");
    for (p, w) in bark.positions.iter().zip(&bark.wind) {
        assert!(p[1] > 1.0 || w[1] == 0.0, "the trunk swings at {p:?}");
    }
    // It follows the wind: its own frequency is far above the wind's.
    assert_eq!(oak.wind.rate, 1.0);

    // The same tree on a trunk a third as thick leans much further.
    let slender = grown(0, |p| p.trunk_radius /= 3.0);
    assert!(
        moves(&slender).1 > lean * 10.0,
        "{} m and {lean} m",
        moves(&slender).1
    );
    // A tall whip of limp wood could not stand. Its trunk is made as thick as it has
    // to be not to buckle, and then it follows the wind, a little behind it: it carries
    // the oak's heavy crown.
    let whip = grown(0, |p| {
        p.trunk_radius /= 6.0;
        p.height *= 1.5;
        p.wood.flexibility = 10.0;
    });
    assert!(whip.stature.thickened > 3.0, "{}", whip.stature.thickened);
    assert!(whip.wind.rate > 0.7, "{}", whip.wind.rate);
    assert_eq!(oak.stature.thickened, 1.0);
    // A very tall tree is too slow to follow the wind even on the trunk it needs.
    let tall = grown(0, |p| {
        p.trunk_radius /= 6.0;
        p.height *= 12.0;
        // Fewer twigs: the trunk is what is slow.
        p.levels = 3;
    });
    assert!(tall.wind.rate < 0.9, "{}", tall.wind.rate);
    // Stiffer wood moves less.
    let stiff = moves(&grown(0, |p| p.wood.flexibility = 0.2));
    let limp = moves(&grown(0, |p| p.wood.flexibility = 3.0));
    assert!(stiff.0 < limp.0 && stiff.1 < limp.1, "{stiff:?} {limp:?}");
    // A bare plant gives the wind little to hold: it moves less than one in leaf.
    let bare = moves(&grown(0, |p| p.leaves = false));
    assert!(bare.1 < lean, "{} m and {lean} m", bare.1);
}

/// A palm preset with its parameters changed.
fn palm(preset: usize, change: impl FnOnce(&mut verdant_plants::plant::PalmParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Palm, preset, 7);
    let PlantParams::Palm(params) = &mut spec.params else {
        panic!("palm presets hold palm parameters");
    };
    change(params);
    generate(&spec)
}

#[test]
fn palms_bend_and_swing_by_their_size() {
    let lean = |plant: &Plant| plant.wind.bend * plant.height;
    // How far the top of the trunk stands out from its foot, m.
    let out = |plant: &Plant| {
        let top = part(plant, "bark")
            .positions
            .iter()
            .fold([0.0f32; 3], |a, p| if p[1] > a[1] { *p } else { a });
        top[0].hypot(top[2])
    };
    let coconut = palm(0, |_| {});
    assert!(coconut.wind.limbs);
    assert!(
        (0.005..0.5).contains(&lean(&coconut)),
        "the top leans {} m",
        lean(&coconut)
    );
    // The trunk does not swing; the fronds do, from nothing where they join it.
    assert!(part(&coconut, "bark").wind.iter().all(|w| w[1] == 0.0));
    let fronds = part(&coconut, "fronds");
    let (least, most) = fronds
        .wind
        .iter()
        .fold((1.0f32, 0.0f32), |(a, b), w| (a.min(w[1]), b.max(w[1])));
    assert!(
        least == 0.0 && (0.2..=1.0).contains(&most),
        "{least} {most}"
    );

    // In wind: a thinner trunk leans further, stiffer wood and a smaller crown less.
    let slender = palm(0, |p| p.trunk_radius *= 0.6);
    let stiff = palm(0, |p| p.wood.flexibility = 0.5);
    let sparse = palm(0, |p| {
        p.fronds = 6;
        p.coconuts = 0;
    });
    assert!(lean(&slender) > lean(&coconut) * 2.0);
    assert!(lean(&stiff) < lean(&coconut) * 0.5);
    assert!(lean(&sparse) < lean(&coconut));

    // In still air: a leaning trunk bends further over under its crown, a straight one
    // carries it without bending.
    let limp = palm(0, |p| p.wood.flexibility = 10.0);
    assert!(
        out(&limp) > out(&coconut) + 0.05 && out(&coconut) > out(&stiff),
        "{} {} {}",
        out(&stiff),
        out(&coconut),
        out(&limp)
    );
    let heavy = palm(0, |p| p.coconuts = 40);
    assert!(out(&heavy) > out(&coconut));
    let straight = palm(0, |p| {
        p.trunk_curve = 0.0;
        p.wood.flexibility = 10.0;
    });
    assert!(out(&straight) < 1e-4, "{}", out(&straight));
}

#[test]
fn palm_fronds_show_every_age() {
    let has = |plant: &Plant, name: &str| plant.parts.iter().any(|p| p.name == name);
    let highest = |plant: &Plant, name: &str| {
        part(plant, name)
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MIN, f32::max)
    };
    // A coconut palm drops its dead leaves: it has green and yellowing fronds only.
    let coconut = palm(0, |_| {});
    assert!(has(&coconut, "fronds") && has(&coconut, "old fronds"));
    assert!(!has(&coconut, "dead fronds"));
    // The youngest frond is a spear standing straight up out of the crown, and the
    // yellowing ones hang lowest.
    let trunk_top = highest(&coconut, "bark");
    assert!(highest(&coconut, "fronds") > trunk_top + 1.5);
    assert!(mean_height(part(&coconut, "old fronds")) < mean_height(part(&coconut, "fronds")));
    // A date palm keeps a skirt of dead ones below the crown.
    let date = palm(1, |_| {});
    assert!(has(&date, "dead fronds"));
    assert!(mean_height(part(&date, "dead fronds")) < mean_height(part(&date, "old fronds")));
    // Asking for them adds them to the same palm.
    let skirted = palm(0, |p| p.dead_fronds = 8);
    assert!(has(&skirted, "dead fronds"));
    assert_eq!(
        part(&skirted, "fronds").triangle_count(),
        part(&coconut, "fronds").triangle_count()
    );
}

/// How far the edges of a part of `plant` are drawn out by the sway of its limbs in
/// strong, gusty wind, as shares of their length: the 95th percentile and the most.
fn drawn_out(plant: &Plant, mesh: &verdant_plants::meshdata::MeshData) -> (f32, f32) {
    out_of_shape(plant, mesh, false)
}

/// [`drawn_out`], counting edges pushed shorter as well as drawn out when `both_ways`
/// (a cube's edges should keep their length; a bending limb's chord shortens).
fn out_of_shape(
    plant: &Plant,
    mesh: &verdant_plants::meshdata::MeshData,
    both_ways: bool,
) -> (f32, f32) {
    let mut stretch = Vec::new();
    for time in [0.3f32, 1.1, 1.7, 2.9, 4.3, 5.2] {
        // Without the trembling of leaf edges, which is meant to move them.
        let moved: Vec<V3> = (0..mesh.positions.len())
            .map(|i| {
                let [bend, sway, _, phase] = mesh.wind[i];
                let weights = [bend, sway, 0.0, phase];
                add(
                    mesh.positions[i],
                    wind_offset(
                        plant,
                        mesh.positions[i],
                        mesh.normals[i],
                        weights,
                        mesh.limb[i],
                        2.5,
                        time,
                    ),
                )
            })
            .collect();
        for t in mesh.indices.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (a as usize, b as usize);
                let rest = sub(mesh.positions[a], mesh.positions[b]);
                let rest = dot(rest, rest).sqrt();
                if rest > 0.02 {
                    let now = sub(moved[a], moved[b]);
                    let change = dot(now, now).sqrt() / rest - 1.0;
                    stretch.push(if both_ways { change.abs() } else { change });
                }
            }
        }
    }
    stretch.sort_by(f32::total_cmp);
    match stretch.last() {
        Some(&most) => (stretch[(stretch.len() - 1) * 95 / 100], most),
        None => (0.0, 0.0),
    }
}

#[test]
fn limbs_are_not_drawn_out_in_wind() {
    // Each stretch of limb passes on only the part of the swing across it (the limb
    // matrix), so limbs turn about their feet. A small turn made as a shift across the
    // limb still lengthens it by the square of the turn; no stretch of a branch turns by
    // more than `FURTHEST`, and in strong wind limbs swing only a little further than in
    // wind of strength 1, which keeps that small. Before the limb matrix, palm fronds
    // were drawn out by 17% (95th percentile) and 43% at most.
    for kind in [PlantKind::Tree, PlantKind::Bush, PlantKind::Palm] {
        for (i, name) in kind.presets().iter().enumerate() {
            let plant = generate(&PlantSpec::preset(kind, i, 7));
            assert!(plant.wind.limbs);
            for part in &plant.parts {
                let (usual, most) = drawn_out(&plant, &part.mesh);
                assert!(
                    usual < 0.12 && most < 0.2,
                    "{name}, {}: {usual} {most}",
                    part.name
                );
            }
        }
    }
}

#[test]
fn bush_stems_lean_with_the_plant_and_do_not_swing() {
    // The stems of a bush lean with the wind together, as the trunk of a tree does; the
    // branches on them swing, each in a rhythm of its own.
    for (i, name) in PlantKind::Bush.presets().iter().enumerate() {
        let bush = generate(&PlantSpec::preset(PlantKind::Bush, i, 7));
        assert!(bush.wind.bend > 0.0, "{name}");
        // Where the skin of the branches is still green, they are a part of their own.
        let wood = ["bark", "young bark"]
            .into_iter()
            .filter_map(|name| bush.parts.iter().find(|p| p.name == name))
            .flat_map(|p| p.mesh.positions.iter().zip(&p.mesh.wind));
        // The stems are what reaches the ground; their rhythm is theirs alone.
        let stems: Vec<f32> = wood
            .clone()
            .filter(|(p, _)| p[1] < bush.height * 0.02)
            .map(|(_, w)| w[3])
            .collect();
        assert!(!stems.is_empty(), "{name}");
        let mut swinging = 0;
        for (_, w) in wood {
            if stems.contains(&w[3]) {
                assert_eq!(w[1], 0.0, "{name}: a stem swings");
            } else if w[1] > 0.0 {
                swinging += 1;
            }
        }
        assert!(swinging > 0, "{name}: no branch swings");
    }
}

/// FNV-1a over the bits of what a plant is made of.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn floats(&mut self, values: &[f32]) {
        self.u32(values.len() as u32);
        for v in values {
            self.u32(v.to_bits());
        }
    }
    fn mesh(&mut self, plant: &Plant) {
        let wind = plant.wind;
        self.floats(&[plant.height, plant.radius]);
        self.floats(&[wind.bend, wind.sway, wind.flutter, wind.rate]);
        self.u32(wind.limbs as u32);
        let mass = plant.mass;
        self.floats(&[mass.wood, mass.leaves, mass.flowers, mass.fruits]);
        self.u32(plant.parts.len() as u32);
        for part in &plant.parts {
            let mesh = &part.mesh;
            self.bytes(part.name.as_bytes());
            self.floats(mesh.positions.as_flattened());
            self.floats(mesh.normals.as_flattened());
            self.floats(mesh.uvs.as_flattened());
            self.floats(mesh.wind.as_flattened());
            self.floats(mesh.limb.as_flattened());
            // Only where there is some, so that plants without glow keep the number
            // they had before glow existed.
            if !mesh.glow.is_empty() {
                self.floats(&mesh.glow);
            }
            // The same for a gradient along the plant.
            if !mesh.tint.is_empty() {
                self.floats(&mesh.tint);
            }
            // And for crown shade.
            if !mesh.shade.is_empty() {
                self.floats(&mesh.shade);
            }
            self.u32(mesh.indices.len() as u32);
            for i in &mesh.indices {
                self.u32(*i);
            }
        }
    }
}

/// The meshes of the full plant, the meshes of its lower levels and its surfaces, each
/// as one number.
fn fingerprint(spec: &PlantSpec) -> String {
    let plant = generate(spec);
    let levels: Vec<(Lod, Plant)> = Lod::levels(4)
        .into_iter()
        .map(|lod| (lod, plant.at_lod(&lod)))
        .collect();
    let mut full = Fnv::new();
    full.mesh(&levels[0].1);
    let mut lower = Fnv::new();
    for (_, level) in &levels[1..] {
        lower.mesh(level);
    }
    let mut surface = Fnv::new();
    for part in &levels[0].1.parts {
        // A plain look paints nothing: the texture is the one `render` gives.
        let paint = part.material.paint();
        let texture = verdant_plants::texture::render_with(&part.material.texture, &paint, 64);
        surface.bytes(part.name.as_bytes());
        surface.floats(&[part.material.roughness]);
        surface.u32(part.material.thin as u32);
        surface.u32(texture.masked as u32);
        surface.u32(texture.tiles as u32);
        surface.bytes(&texture.rgba);
        surface.bytes(&texture.normal);
        // As for the meshes: only a part that glows adds to the number.
        let glow = &part.material.glow;
        if glow.is_on() {
            surface.bytes(format!("{:?} {:?}", glow.pattern, glow.place).as_bytes());
            surface.floats(&glow.color);
            surface.floats(&[glow.strength, glow.reach]);
            if let Some(map) = verdant_plants::texture::render_glow(
                &part.material.texture,
                &paint,
                glow.pattern,
                64,
            ) {
                surface.bytes(&map);
            }
        }
        // And only a part with a look of its own adds that.
        let look = &part.material.look;
        if !look.is_plain() {
            surface.bytes(format!("{look:?}").as_bytes());
        }
    }
    // The file an export writes, with every option that adds to it: card and voxel
    // levels, collision shapes, and small textures to keep the test fast. This pins the
    // glTF the program and the library write, not only the meshes inside it.
    let exported: Vec<(Lod, Plant)> = Lod::levels_for(4, true, true)
        .into_iter()
        .map(|lod| (lod, plant.at_lod(&lod)))
        .collect();
    let options = ExportOptions {
        texture_size: 64,
        cards: true,
        voxels: true,
        collision: Some(verdant_plants::plant::CollisionOptions::default()),
        ..ExportOptions::default()
    };
    let mut file = Fnv::new();
    file.bytes(&glb_levels(&exported, &options).unwrap());
    format!(
        "{:016x} {:016x} {:016x} {:016x}",
        full.0, lower.0, surface.0, file.0
    )
}

/// Every preset at seeds 1, 7 and 23 is the plant it was when
/// `crates/verdant-plants/tests/presets.snapshot` was written: the same meshes at four
/// levels of detail, the same textures and the same exported `.glb`. A change that is
/// meant to alter a plant rewrites the file with `VERDANT_BLESS=1`; look at the diff of
/// the file afterwards, since every line that changed is a plant that changed.
///
/// The numbers hold bit for bit on one machine. Another processor or maths library may
/// round a sine differently; if this fails on a fresh machine with untouched code,
/// write the file again there.
#[test]
fn presets_are_what_they_were() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/presets.snapshot");
    let mut now = Vec::new();
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            for seed in [1, 7, 23] {
                let spec = PlantSpec::preset(kind, i, seed);
                now.push((
                    format!("{} / {name} / seed {seed}", kind.label()),
                    fingerprint(&spec),
                ));
            }
        }
    }
    let mut fresh = String::from("# plant: full mesh, lower levels, surfaces, exported file\n");
    for (name, print) in &now {
        fresh += &format!("{name}: {print}\n");
    }
    if std::env::var("VERDANT_BLESS").is_ok() {
        std::fs::write(&file, fresh).unwrap();
        return;
    }
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|_| panic!("{} is missing; VERDANT_BLESS=1 writes it", file.display()));
    let was: std::collections::HashMap<&str, &str> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(": "))
        .collect();
    let mut wrong = Vec::new();
    for (name, print) in &now {
        match was.get(name.as_str()) {
            None => wrong.push(format!("{name}: not in the snapshot")),
            Some(old) if old != print => {
                let which: Vec<&str> = ["full mesh", "lower levels", "surfaces", "exported file"]
                    .into_iter()
                    .zip(old.split(' ').zip(print.split(' ')))
                    .filter(|(_, (a, b))| a != b)
                    .map(|(what, _)| what)
                    .collect();
                wrong.push(format!("{name}: {} changed", which.join(", ")));
            }
            Some(_) => {}
        }
    }
    let same = wrong.is_empty() && was.len() == now.len();
    // The snapshot this machine would write, so CI can hand it back (see AGENTS.md).
    let written = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("presets.snapshot");
    if !same {
        std::fs::write(&written, &fresh).unwrap();
    }
    assert!(
        same,
        "{} of {} presets differ from crates/verdant-plants/tests/presets.snapshot ({} lines):\n{}\n\
         This machine's snapshot is in {}",
        wrong.len(),
        now.len(),
        was.len(),
        wrong.join("\n"),
        written.display()
    );
}

/// The presets that give off light: kind, preset index and name.
fn glowing_presets() -> Vec<(PlantKind, usize, &'static str)> {
    let mut out = Vec::new();
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            if kind.preset(i).glow().is_on() {
                out.push((kind, i, *name));
            }
        }
    }
    out
}

/// The JSON part of a `.glb` file.
fn glb_json(bytes: &[u8]) -> serde_json::Value {
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}

#[test]
fn plants_glow_only_when_asked_to() {
    // No plant from before glow existed gives off light, in its meshes or materials.
    let glowing = glowing_presets();
    assert_eq!(glowing.len(), 13, "{glowing:?}");
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            if glowing.iter().any(|&(k, i, _)| k == kind && i == preset) {
                continue;
            }
            let mut spec = PlantSpec::preset(kind, preset, 7);
            spec.detail = 0.5;
            for part in &generate(&spec).parts {
                assert!(
                    part.mesh.glow.is_empty() && !part.material.glow.is_on(),
                    "{} {preset}: {} glows",
                    kind.label(),
                    part.name
                );
            }
        }
    }
    // A parameter file written before glow existed has no `glow` in it: it loads, and
    // grows the plant it always did. Recipes came after glow.
    for kind in PlantKind::ALL {
        if kind == PlantKind::Recipe {
            continue;
        }
        let spec = PlantSpec::preset(kind, 0, 7);
        let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
        let params = json["params"].as_object_mut().unwrap();
        let params = params.values_mut().next().unwrap().as_object_mut().unwrap();
        assert!(params.remove("glow").is_some(), "{}", kind.label());
        let old = PlantSpec::from_json(&json.to_string()).unwrap();
        assert_eq!(old, spec, "{}", kind.label());
        assert!(!old.params.glow().is_on());
        assert!(same(&generate(&old), &generate(&spec)), "{}", kind.label());
    }
    // Turning a glow on changes the light, never the plant.
    for (kind, preset, name) in glowing {
        let lit = PlantSpec::preset(kind, preset, 7);
        let mut dark: serde_json::Value = serde_json::from_str(&lit.to_json()).unwrap();
        let params = dark["params"].as_object_mut().unwrap();
        let params = params.values_mut().next().unwrap().as_object_mut().unwrap();
        params.remove("glow");
        let dark = PlantSpec::from_json(&dark.to_string()).unwrap();
        let (lit, dark) = (generate(&lit), generate(&dark));
        assert_eq!(lit.parts.len(), dark.parts.len(), "{name}");
        for (a, b) in lit.parts.iter().zip(&dark.parts) {
            assert!(
                a.mesh.positions == b.mesh.positions
                    && a.mesh.indices == b.mesh.indices
                    && a.mesh.wind == b.mesh.wind
                    && a.material.texture == b.material.texture,
                "{name}: glow changed the {}",
                a.name
            );
        }
    }
}

#[test]
fn glow_follows_the_plant_at_every_level() {
    use verdant_plants::plant::{GlowGroup, GlowPlace};
    for (kind, preset, name) in glowing_presets() {
        for seed in seeds() {
            let spec = PlantSpec::preset(kind, preset, seed);
            for (index, (_, level)) in generate_lods(&spec, lod_count()).iter().enumerate() {
                let mut lit = 0;
                // The most and the least of each group of parts that fades.
                let mut range: Vec<(GlowGroup, f32, f32)> = Vec::new();
                for part in &level.parts {
                    let (glow, mesh) = (&part.material.glow, &part.mesh);
                    let what = format!("{name} / seed {seed} / level {index} / {}", part.name);
                    if !glow.is_on() {
                        assert!(mesh.glow.is_empty(), "{what}: glow values without a glow");
                        continue;
                    }
                    lit += 1;
                    if glow.place == GlowPlace::Even || mesh.positions.is_empty() {
                        assert!(mesh.glow.is_empty(), "{what}: an even glow needs no values");
                        continue;
                    }
                    assert_eq!(mesh.glow.len(), mesh.positions.len(), "{what}");
                    assert!(
                        mesh.glow.iter().all(|g| (0.0..=1.0).contains(g)),
                        "{what}: glow outside 0 to 1"
                    );
                    let most = mesh.glow.iter().copied().fold(0.0f32, f32::max);
                    let least = mesh.glow.iter().copied().fold(1.0f32, f32::min);
                    let group = GlowGroup::of(part.name).expect("a part that glows has a group");
                    match range.iter_mut().find(|(g, ..)| *g == group) {
                        Some((_, a, b)) => (*a, *b) = (a.max(most), b.min(least)),
                        None => range.push((group, most, least)),
                    }
                }
                // It goes from lit to dim somewhere along the plant. That holds for a
                // group, not for each of its parts: strings that hang in the crown of
                // a tree lit from its roots are all on the dim side.
                for (group, most, least) in range {
                    assert!(
                        most > 0.9 && least < 0.5,
                        "{name} / seed {seed} / level {index} / {}: {least} to {most}",
                        group.label()
                    );
                }
                assert!(
                    lit > 0,
                    "{name} / seed {seed} / level {index}: nothing glows"
                );
            }
        }
    }
}

#[test]
fn glb_carries_the_glow() {
    for (kind, preset, name) in glowing_presets() {
        let plant = generate(&PlantSpec::preset(kind, preset, 3));
        let options = ExportOptions {
            texture_size: 64,
            lods: 4,
            ..ExportOptions::default()
        };
        let bytes = glb(&plant, &options).unwrap();
        let json = glb_json(&bytes);
        let used = json["extensionsUsed"].as_array().unwrap();
        for extension in ["KHR_materials_emissive_strength", "MSFT_lod"] {
            assert!(used.iter().any(|e| e == extension), "{name}: {extension}");
        }
        assert_eq!(
            json["nodes"][0]["extras"]["verdant"]["glow"]["attribute"],
            "_GLOW"
        );
        let (doc, _, _) = gltf::import_slice(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mesh = doc.meshes().next().unwrap();
        for (part, primitive) in plant.parts.iter().zip(mesh.primitives()) {
            let glow = &part.material.glow;
            let material = primitive.material();
            let what = format!("{name} / {}", part.name);
            let written = &json["materials"][material.index().unwrap()];
            let strength = &written["extensions"]["KHR_materials_emissive_strength"];
            let values = primitive
                .attributes()
                .find(|(semantic, _)| matches!(semantic, gltf::Semantic::Extras(n) if n == "GLOW"))
                .map(|(_, accessor)| accessor);
            if !glow.is_on() {
                assert_eq!(material.emissive_factor(), [0.0; 3], "{what}");
                assert!(material.emissive_texture().is_none(), "{what}");
                assert!(strength.is_null() && values.is_none(), "{what}");
                continue;
            }
            assert!(
                material.emissive_factor().iter().any(|&c| c > 0.0),
                "{what}"
            );
            assert!(
                material.emissive_factor().iter().all(|&c| c <= 1.0),
                "{what}"
            );
            assert_eq!(
                strength["emissiveStrength"].as_f64().unwrap() as f32,
                glow.strength,
                "{what}"
            );
            assert_eq!(
                material.emissive_texture().is_some(),
                glow.pattern.has_map(),
                "{what}: glow map"
            );
            match values {
                Some(accessor) => {
                    assert_eq!(accessor.count(), part.mesh.positions.len(), "{what}");
                    assert_eq!(accessor.dimensions(), gltf::accessor::Dimensions::Scalar);
                }
                None => assert!(part.mesh.glow.is_empty(), "{what}: _GLOW is missing"),
            }
        }
    }
    // A plant without glow is written as it always was.
    let plant = generate(&PlantSpec::preset(PlantKind::Tree, 0, 3));
    for lods in [1, 4] {
        let options = ExportOptions {
            texture_size: 64,
            lods,
            ..ExportOptions::default()
        };
        let json = glb_json(&glb(&plant, &options).unwrap());
        let text = json.to_string();
        assert!(!text.contains("emissive") && !text.contains("_GLOW"));
        assert!(json["nodes"][0]["extras"]["verdant"]["glow"].is_null());
        if lods == 1 {
            assert!(json["extensionsUsed"].is_null());
        } else {
            assert_eq!(json["extensionsUsed"], serde_json::json!(["MSFT_lod"]));
        }
    }
}

/// A conifer file written before pines, gaps, hanging sprigs, stubs and needle
/// pictures existed loads and grows the tree it always did.
#[test]
fn conifer_files_from_before_pines_grow_what_they_did() {
    for preset in 0..4 {
        let spec = PlantSpec::preset(PlantKind::Conifer, preset, 7);
        let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
        let params = json["params"].as_object_mut().unwrap();
        let params = params.values_mut().next().unwrap().as_object_mut().unwrap();
        for field in [
            "habit",
            "gaps",
            "hang",
            "stubs",
            "needle_shape",
            "real_needles",
            "fan",
            "lift",
            "nest",
            "young_bark",
        ] {
            assert!(params.remove(field).is_some(), "{field}");
        }
        let old = PlantSpec::from_json(&json.to_string()).unwrap();
        assert_eq!(old, spec, "preset {preset}");
        assert!(same(&generate(&old), &generate(&spec)), "preset {preset}");
    }
}

/// The presets with a look of their own: a gradient, a sheen, a membrane or shaped leaves.
fn styled_presets() -> Vec<(PlantKind, usize, &'static str)> {
    let mut out = Vec::new();
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            if !kind.preset(i).look().is_plain() {
                out.push((kind, i, *name));
            }
        }
    }
    out
}

#[test]
fn plants_look_as_they_did_unless_asked_to() {
    use verdant_plants::plant::{Along, Gradient, Look};
    // No plant from before the look existed carries any of it.
    let styled = styled_presets();
    // Eight from when the look came, and the Scots pine's orange upper bark.
    assert_eq!(styled.len(), 9, "{styled:?}");
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            if styled.iter().any(|&(k, i, _)| k == kind && i == preset) {
                continue;
            }
            let mut spec = PlantSpec::preset(kind, preset, 7);
            spec.detail = 0.5;
            for part in &generate(&spec).parts {
                assert!(
                    part.mesh.tint.is_empty()
                        && part.mesh.form.is_plain()
                        && part.material.look.is_plain()
                        && part.material.paint().is_plain(),
                    "{} {preset}: {} has a look",
                    kind.label(),
                    part.name
                );
                if part.material.thin {
                    assert_eq!(part.material.translucency(), Look::LEAF_TRANSLUCENCY);
                }
            }
        }
    }
    // A parameter file written before the look existed has no `look` in it: it loads,
    // and grows the plant it always did.
    for kind in PlantKind::ALL {
        let spec = PlantSpec::preset(kind, 0, 7);
        let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
        let params = json["params"].as_object_mut().unwrap();
        let params = params.values_mut().next().unwrap().as_object_mut().unwrap();
        assert!(params.remove("look").is_some(), "{}", kind.label());
        let old = PlantSpec::from_json(&json.to_string()).unwrap();
        assert_eq!(old, spec, "{}", kind.label());
        assert!(same(&generate(&old), &generate(&spec)), "{}", kind.label());
    }
    // Colour, sheen and translucency change the surface, never the mesh.
    let plain = PlantSpec::preset(PlantKind::Tree, 0, 7);
    let mut painted = plain.clone();
    let look = painted.params.look_mut();
    look.leaves = Look {
        gradient: Gradient {
            amount: 0.8,
            ..Gradient::default()
        },
        iridescence: 0.7,
        translucency: 0.9,
        cells: 8.0,
        ..Look::default()
    };
    look.wood.gradient = Gradient {
        amount: 0.6,
        along: Along::Up,
        ..Gradient::default()
    };
    let (plain, painted) = (generate(&plain), generate(&painted));
    assert_eq!(plain.parts.len(), painted.parts.len());
    for (a, b) in plain.parts.iter().zip(&painted.parts) {
        assert!(
            a.mesh.positions == b.mesh.positions
                && a.mesh.normals == b.mesh.normals
                && a.mesh.indices == b.mesh.indices
                && a.mesh.wind == b.mesh.wind
                && a.material.texture == b.material.texture,
            "the look changed the mesh of the {}",
            a.name
        );
    }
    // The leaves' gradient and cells are painted into their texture; the wood's runs up
    // the plant, vertex by vertex.
    let leaves = painted.parts.iter().find(|p| p.name == "leaves").unwrap();
    assert!(leaves.mesh.tint.is_empty() && !leaves.material.paint().is_plain());
    assert_eq!(leaves.material.translucency(), 0.9);
    let bark = painted.parts.iter().find(|p| p.name == "bark").unwrap();
    assert!(bark.material.paint().is_plain());
    assert_eq!(bark.mesh.tint.len(), bark.mesh.positions.len());
    assert_eq!(
        bark.material.translucency(),
        0.0,
        "wood lets no light through"
    );
}

#[test]
fn gradients_follow_the_plant_at_every_level() {
    let mut by_vertex = 0;
    for (kind, preset, name) in styled_presets() {
        for seed in seeds() {
            let spec = PlantSpec::preset(kind, preset, seed);
            for (index, (_, level)) in generate_lods(&spec, lod_count()).iter().enumerate() {
                for part in &level.parts {
                    let (look, mesh) = (&part.material.look, &part.mesh);
                    let what = format!("{name} / seed {seed} / level {index} / {}", part.name);
                    let painted = part.material.paint().amount > 0.0;
                    if !look.gradient.is_on() || painted || mesh.positions.is_empty() {
                        assert!(mesh.tint.is_empty(), "{what}: tint values without need");
                        continue;
                    }
                    by_vertex += 1;
                    assert_eq!(mesh.tint.len(), mesh.positions.len(), "{what}");
                    assert!(
                        mesh.tint.iter().all(|t| (0.0..=1.0).contains(t)),
                        "{what}: tint outside 0 to 1"
                    );
                    // It runs from the part's own colour most of the way to the other (a
                    // trunk ends below the top of its crown).
                    let most = mesh.tint.iter().copied().fold(0.0f32, f32::max);
                    let least = mesh.tint.iter().copied().fold(1.0f32, f32::min);
                    assert!(most > 0.7 && least < 0.3, "{what}: {least} to {most}");
                }
            }
        }
    }
    assert!(by_vertex > 0, "no preset has a gradient along its wood");
}

#[test]
fn large_leaves_stay_inside_the_tree_at_every_level() {
    // The leaves left at a lower level grow to cover for the ones that went, up to
    // threefold. A leaf a metre long at the top of a tree would then stand two metres
    // above the full tree (the Glassleaf tree did, at its sixth level), so a tree's
    // leaf is grown to a quarter of the tree's height at most.
    let glassleaf = PlantKind::Tree
        .presets()
        .iter()
        .position(|name| name.contains("Glassleaf"))
        .unwrap();
    let mut giant = PlantSpec::preset(PlantKind::Tree, 0, 7);
    let PlantParams::Tree(p) = &mut giant.params else {
        unreachable!()
    };
    p.leaf_size *= 6.0;
    let mut specs = vec![("an oak with giant leaves", giant)];
    for seed in 1..=12 {
        let spec = PlantSpec::preset(PlantKind::Tree, glassleaf, seed);
        specs.push(("Glassleaf tree", spec));
    }
    for (name, spec) in specs {
        let lods = generate_lods(&spec, 6);
        let full = lods[0].1.height;
        for (index, (_, plant)) in lods.iter().enumerate() {
            let leaves = plant.parts.iter().find(|p| p.name == "leaves").unwrap();
            let (_, hi) = leaves.mesh.bounds().unwrap();
            assert!(
                hi.y <= full * 1.25,
                "{name}, seed {}, level {index}: leaves reach {} m on a {full} m tree",
                spec.seed,
                hi.y
            );
        }
    }
}

#[test]
fn shaped_leaves_are_finer_and_stay_put() {
    use verdant_plants::{meshdata::LeafForm, plant::Look};
    let flat = PlantSpec::preset(PlantKind::Tree, 0, 7);
    let mut shaped = flat.clone();
    shaped.params.look_mut().leaves = Look {
        form: LeafForm {
            twist: 0.8,
            roll: 1.2,
            wave: 0.2,
            waves: 2.0,
            columns: 6,
        },
        ..Look::default()
    };
    let (flat, shaped) = (generate(&flat), generate(&shaped));
    let (a, b) = (part(&flat, "leaves"), part(&shaped, "leaves"));
    assert!(
        b.positions.len() > a.positions.len() * 2,
        "{} against {} vertices",
        b.positions.len(),
        a.positions.len()
    );
    // The same leaves at the same places: only their shape differs.
    assert_eq!(a.anchors().len(), b.anchors().len());
    assert_eq!(
        part(&flat, "bark").positions,
        part(&shaped, "bark").positions
    );
    for strength in [0.0, 1.0, 2.5] {
        let loose = floating_parts(&shaped, strength, 3.0);
        assert!(loose.is_empty(), "wind {strength}: {loose:?}");
    }
    // A leaf a metre wide is not a flat card any more.
    let glass = generate(&PlantSpec::preset(PlantKind::Tree, 7, 7));
    let leaves = part(&glass, "leaves");
    assert!(leaves.form.columns >= 6 && leaves.form.wave > 0.0);
}

#[test]
fn glb_carries_the_look() {
    let mut seen = (0, 0, 0);
    for (kind, preset, name) in styled_presets() {
        let plant = generate(&PlantSpec::preset(kind, preset, 3));
        let options = ExportOptions {
            texture_size: 64,
            lods: 2,
            ..ExportOptions::default()
        };
        let bytes = glb(&plant, &options).unwrap();
        let json = glb_json(&bytes);
        let used = json["extensionsUsed"].as_array().unwrap();
        let uses = |extension: &str| used.iter().any(|e| e == extension);
        let (doc, _, _) = gltf::import_slice(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mesh = doc.meshes().next().unwrap();
        for (part, primitive) in plant.parts.iter().zip(mesh.primitives()) {
            let look = &part.material.look;
            let what = format!("{name} / {}", part.name);
            let written = &json["materials"][primitive.material().index().unwrap()];
            let film = &written["extensions"]["KHR_materials_iridescence"];
            if look.iridescence > 0.0 {
                seen.0 += 1;
                assert!(uses("KHR_materials_iridescence"), "{what}");
                assert_eq!(
                    film["iridescenceFactor"].as_f64().unwrap() as f32,
                    look.iridescence,
                    "{what}"
                );
                assert_eq!(
                    film["iridescenceThicknessMaximum"].as_f64().unwrap() as f32,
                    look.film,
                    "{what}"
                );
            } else {
                assert!(film.is_null(), "{what}");
            }
            let through = &written["extensions"]["KHR_materials_diffuse_transmission"];
            if part.material.thin
                && look.translucency != verdant_plants::plant::Look::LEAF_TRANSLUCENCY
            {
                seen.1 += 1;
                assert!(uses("KHR_materials_diffuse_transmission"), "{what}");
                assert_eq!(
                    through["diffuseTransmissionFactor"].as_f64().unwrap() as f32,
                    look.translucency,
                    "{what}"
                );
            } else {
                assert!(through.is_null(), "{what}");
            }
            let values = primitive
                .attributes()
                .find(|(semantic, _)| matches!(semantic, gltf::Semantic::Extras(n) if n == "TINT"))
                .map(|(_, accessor)| accessor);
            let tint = &written["extras"]["verdant"]["tint"];
            match values {
                Some(accessor) => {
                    seen.2 += 1;
                    assert_eq!(accessor.count(), part.mesh.positions.len(), "{what}");
                    assert_eq!(accessor.dimensions(), gltf::accessor::Dimensions::Scalar);
                    assert_eq!(tint["attribute"], "_TINT", "{what}");
                    assert_eq!(
                        tint["amount"].as_f64().unwrap() as f32,
                        look.gradient.amount,
                        "{what}"
                    );
                }
                None => {
                    assert!(part.mesh.tint.is_empty(), "{what}: _TINT is missing");
                    assert!(tint.is_null(), "{what}");
                }
            }
        }
    }
    assert!(
        seen.0 > 0 && seen.1 > 0 && seen.2 > 0,
        "sheen, translucency, tint: {seen:?}"
    );
    // A plant without a look is written without any of it.
    let plant = generate(&PlantSpec::preset(PlantKind::Tree, 0, 3));
    let options = ExportOptions {
        texture_size: 64,
        lods: 1,
        ..ExportOptions::default()
    };
    let json = glb_json(&glb(&plant, &options).unwrap());
    assert!(json["extensionsUsed"].is_null());
    assert!(json["nodes"][0]["extras"]["verdant"]["tint_attribute"].is_null());
    // (The parameters stored with the model name every setting, used or not.)
    let text = format!("{} {}", json["materials"], json["meshes"]);
    for word in ["iridescence", "diffuse_transmission", "_TINT", "tint"] {
        assert!(!text.contains(word), "a plain oak has '{word}' in its file");
    }
}

#[test]
fn every_skin_has_relief_and_cracks_to_light() {
    use verdant_plants::texture::{
        BarkStyle, GlowPattern, LeafShape, Paint, TextureSpec, render_glow, render_with,
    };
    let lit = |map: &[u8]| {
        map.as_chunks::<4>().0.iter().filter(|p| p[0] > 128).count() as f32 / (map.len() / 4) as f32
    };
    for style in BarkStyle::ALL {
        let spec = TextureSpec::Bark {
            style,
            color: [0.4, 0.3, 0.25],
            seed: 5,
            youth: 0.0,
        };
        let texture = render_with(&spec, &Paint::default(), 64);
        let (least, most) = texture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0] as u32 + p[1] as u32 + p[2] as u32)
            .fold((u32::MAX, 0), |(a, b), v| (a.min(v), b.max(v)));
        assert!(most > least + 30, "{}: flat colour", style.label());
        let cracks = render_glow(&spec, &Paint::default(), GlowPattern::Cracks, 128).unwrap();
        let share = lit(&cracks);
        assert!(
            (0.05..=0.4).contains(&share),
            "{}: {:.0}% of the skin is lit",
            style.label(),
            share * 100.0
        );
    }
    // A membrane leaf has walls between its veins, and light comes through its cells in
    // their own colour.
    let leaf = TextureSpec::Leaf {
        shape: LeafShape::Round,
        color: [0.05, 0.3, 0.34],
        accent: [0.1, 0.55, 0.4],
        spray: 1,
    };
    let membrane = Paint {
        cells: 9.0,
        tint: [0.9, 0.25, 0.7],
        amount: 0.85,
        ..Paint::default()
    };
    let plain = render_glow(&leaf, &Paint::default(), GlowPattern::Veins, 128).unwrap();
    let glass = render_glow(&leaf, &membrane, GlowPattern::Veins, 128).unwrap();
    assert!(lit(&glass) > lit(&plain) * 1.3, "cells add no walls");
    assert!(
        plain
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2])
    );
    assert!(
        glass
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0].abs_diff(p[1]) > 20)
    );
    assert_ne!(
        render_with(&leaf, &membrane, 64).rgba,
        render_with(&leaf, &Paint::default(), 64).rgba
    );
}

/// Writes textures as pictures, to look at one without the viewer. Not run by default:
/// `SWATCHES=/some/folder cargo test --release -- --ignored swatches`
/// writes every bark style with its glowing cracks beside it, and leaves with cells
/// and a gradient.
#[test]
#[ignore]
fn swatches() {
    use verdant_plants::texture::{
        BarkStyle, GlowPattern, LeafShape, Paint, TextureSpec, render_glow, render_with,
    };
    let folder = std::path::PathBuf::from(std::env::var("SWATCHES").expect("SWATCHES"));
    std::fs::create_dir_all(&folder).unwrap();
    let size = 256u32;
    let save = |name: &str, spec: &TextureSpec, paint: &Paint, pattern: GlowPattern| {
        let texture = render_with(spec, paint, size);
        let glow = render_glow(spec, paint, pattern, size).unwrap();
        let lit = glow
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0] as f32 / 255.0)
            .sum::<f32>()
            / (size * size) as f32;
        println!("{name}: {:.0}% lit", lit * 100.0);
        let mut wide = vec![0u8; (size * 3 * size * 4) as usize];
        for y in 0..size as usize {
            for (k, source) in [&texture.rgba, &texture.normal, &glow].iter().enumerate() {
                let row = y * size as usize * 4;
                let to = (y * size as usize * 3 + k * size as usize) * 4;
                wide[to..to + size as usize * 4]
                    .copy_from_slice(&source[row..row + size as usize * 4]);
            }
        }
        image::save_buffer(
            folder.join(format!("{name}.png")),
            &wide,
            size * 3,
            size,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    };
    for style in BarkStyle::ALL {
        let spec = TextureSpec::Bark {
            style,
            color: [0.42, 0.33, 0.25],
            seed: 3,
            youth: 0.0,
        };
        save(
            &format!("bark-{}", style.label().to_lowercase().replace(' ', "-")),
            &spec,
            &Paint::default(),
            GlowPattern::Cracks,
        );
    }
    for (name, shape, cells) in [
        ("leaf-ovate-cells", LeafShape::Ovate, 9.0),
        ("leaf-round-cells", LeafShape::Round, 14.0),
        ("leaf-ovate-plain", LeafShape::Ovate, 0.0),
    ] {
        let spec = TextureSpec::Leaf {
            shape,
            color: [0.1, 0.45, 0.5],
            accent: [0.3, 0.75, 0.7],
            spray: 1,
        };
        let paint = Paint {
            tint: [0.85, 0.2, 0.65],
            amount: 0.9,
            reach: 0.7,
            cells,
        };
        save(name, &spec, &paint, GlowPattern::Veins);
    }
    for shape in LeafShape::COMPOUND {
        let spec = TextureSpec::Leaf {
            shape,
            color: [0.16, 0.36, 0.08],
            accent: [0.3, 0.46, 0.12],
            spray: 1,
        };
        let name = shape.label().to_lowercase();
        let name: String = name
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ')
            .collect();
        save(
            &format!("leaf-{}", name.replace(' ', "-")),
            &spec,
            &Paint::default(),
            GlowPattern::Veins,
        );
    }
}

/// Old presets with organs switched on: the name, the kind and preset, and what is
/// changed about it. Trees get one organ each; a bush has no preset with organs, so the
/// bushes here carry several.
fn organ_cases() -> Vec<(
    &'static str,
    PlantKind,
    usize,
    fn(&mut verdant_plants::plant::WoodyParams),
)> {
    use verdant_plants::plant::OrganKind;
    vec![
        ("an oak with orbs", PlantKind::Tree, 0, |p| {
            p.organs.tip.kind = OrganKind::Orb;
            p.organs.tip.size = 0.2;
            p.organs.tip.width = 1.0;
        }),
        (
            "a birch with hanging ribbed bulbs",
            PlantKind::Tree,
            1,
            |p| {
                p.organs.tip.kind = OrganKind::Bulb;
                p.organs.tip.hang = 0.3;
                p.organs.tip.ribs = 6;
                p.organs.tip.share = 0.5;
            },
        ),
        ("an apple tree with bent pods", PlantKind::Tree, 2, |p| {
            p.organs.tip.kind = OrganKind::Pod;
            p.organs.tip.size = 0.4;
            p.organs.tip.bend = 0.6;
            p.organs.tip.ribs = 5;
        }),
        ("a bare oak with caps", PlantKind::Tree, 0, |p| {
            p.leaves = false;
            p.organs.tip.kind = OrganKind::Cap;
            p.organs.tip.width = 1.6;
        }),
        ("a willow with hanging bells", PlantKind::Tree, 5, |p| {
            p.organs.tip.kind = OrganKind::Bell;
            p.organs.tip.hang = 0.15;
            p.organs.tip.share = 0.6;
        }),
        ("a bare oak with clubs", PlantKind::Tree, 0, |p| {
            p.leaves = false;
            p.organs.tip.kind = OrganKind::Club;
            p.organs.tip.size = 0.4;
            p.organs.tip.width = 0.25;
        }),
        ("a bare maple with curls", PlantKind::Tree, 4, |p| {
            p.leaves = false;
            p.organs.tip.kind = OrganKind::Curl;
            p.organs.tip.size = 0.3;
        }),
        ("a birch with blossoms", PlantKind::Tree, 1, |p| {
            p.organs.tip.kind = OrganKind::Blossom;
            p.organs.tip.size = 0.5;
            p.organs.tip.share = 0.4;
        }),
        ("an oak with thorns", PlantKind::Tree, 0, |p| {
            p.organs.thorns.density = 14.0;
        }),
        (
            "a birch with bristles on stem and limbs",
            PlantKind::Tree,
            1,
            |p| {
                p.organs.fringe.density = 60.0;
                p.organs.fringe.levels = 1;
            },
        ),
        ("an oak with beaded strings", PlantKind::Tree, 0, |p| {
            p.organs.beard.density = 2.5;
            p.organs.beard.beads = 3;
        }),
        ("a willow with mossy strings", PlantKind::Tree, 5, |p| {
            p.organs.beard.density = 3.0;
            p.organs.beard.fuzz = 3;
            p.organs.beard.length = 1.2;
        }),
        ("an oak with a bottle trunk", PlantKind::Tree, 0, |p| {
            p.organs.flesh.base = 0.8;
            p.organs.flesh.belly = 0.9;
        }),
        ("a bare cherry with club ends", PlantKind::Tree, 3, |p| {
            p.leaves = false;
            p.flowers = false;
            p.organs.flesh.club = 1.4;
        }),
        ("an oak of five strands", PlantKind::Tree, 0, |p| {
            p.organs.strands.count = 5;
        }),
        (
            "a birch of three strands without roots",
            PlantKind::Tree,
            1,
            |p| {
                p.organs.strands.count = 3;
                p.organs.strands.roots = 0.0;
                p.organs.strands.twist = 1.4;
            },
        ),
        (
            "a berry bush with thorns, beaded strings and bells",
            PlantKind::Bush,
            1,
            |p| {
                p.organs.thorns.density = 14.0;
                p.organs.thorns.length = 0.05;
                p.organs.beard.density = 2.0;
                p.organs.beard.length = 0.5;
                p.organs.beard.beads = 3;
                p.organs.tip.kind = OrganKind::Bell;
                p.organs.tip.size = 0.14;
                p.organs.tip.share = 0.5;
                p.organs.tip.hang = 0.1;
            },
        ),
        (
            "a bare thicket with curls and bristles",
            PlantKind::Bush,
            4,
            |p| {
                p.organs.tip.kind = OrganKind::Curl;
                p.organs.tip.size = 0.12;
                p.organs.fringe.density = 80.0;
                p.organs.fringe.length = 0.04;
                p.organs.fringe.levels = 1;
            },
        ),
        (
            "a rose bush with swollen stems of three strands",
            PlantKind::Bush,
            3,
            |p| {
                p.organs.flesh.base = 0.8;
                p.organs.strands.count = 3;
            },
        ),
    ]
}

fn with_organs(
    kind: PlantKind,
    preset: usize,
    seed: u32,
    change: fn(&mut verdant_plants::plant::WoodyParams),
) -> PlantSpec {
    let mut spec = PlantSpec::preset(kind, preset, seed);
    let (PlantParams::Tree(params) | PlantParams::Bush(params)) = &mut spec.params else {
        panic!("tree and bush presets hold woody parameters");
    };
    change(params);
    spec
}

#[test]
fn organs_stay_on_the_plant_at_every_level() {
    let mut failures = Vec::new();
    for (name, kind, preset, change) in organ_cases() {
        for seed in seeds() {
            let spec = with_organs(kind, preset, seed, change);
            let plain = generate(&PlantSpec::preset(kind, preset, seed));
            let lods = generate_lods(&spec, lod_count());
            let full = &lods[0].1;
            if same(full, &plain) {
                failures.push(format!("{name}, seed {seed}: nothing changed"));
            }
            if !same(full, &generate(&spec)) {
                failures.push(format!(
                    "{name}, seed {seed}: grown differently a second time"
                ));
            }
            let counts: Vec<usize> = lods.iter().map(|(_, p)| p.triangle_count()).collect();
            if !counts.windows(2).all(|w| w[1] <= w[0]) {
                failures.push(format!(
                    "{name}, seed {seed}: a level is heavier: {counts:?}"
                ));
            }
            for (index, (_, plant)) in lods.iter().enumerate() {
                for part in &plant.parts {
                    let Some((lo, hi)) = part.mesh.bounds() else {
                        continue;
                    };
                    // Leaves that cover for the ones a level leaves out may reach the
                    // ground under a weeping tree; what is new here may not.
                    let low = part.name != "leaves" && lo.y < -0.05 - full.height * 0.03;
                    if hi.y > full.height * 1.25 + 0.05 || low {
                        failures.push(format!(
                            "{name}, seed {seed}, level {index}: {} spans {} to {} m on a {} m \
                             plant",
                            part.name, lo.y, hi.y, full.height
                        ));
                    }
                    if !part
                        .mesh
                        .wind
                        .iter()
                        .flatten()
                        .all(|w| (0.0..=1.0).contains(w))
                    {
                        failures.push(format!(
                            "{name}, seed {seed}, level {index}: wind weights out of range"
                        ));
                    }
                }
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                    let floating = floating_parts(plant, strength, time);
                    if !floating.is_empty() {
                        failures.push(format!(
                            "{name}, seed {seed}, level {index}, wind {strength} at {time} s: \
                             {floating:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "organs:\n{}", failures.join("\n"));
}

#[test]
fn organs_weigh_on_their_branches() {
    // Pods at every twig end: the plant is heavier by what they weigh, and the limbs
    // that carry them hang lower and grow thicker.
    let plain = grown(0, |_| {});
    let laden = grown(0, |p| {
        p.organs.tip.kind = verdant_plants::plant::OrganKind::Orb;
        p.organs.tip.size = 0.45;
        p.organs.tip.width = 1.0;
    });
    assert_eq!(plain.mass.fruits, 0.0);
    assert!(laden.mass.fruits > 20.0, "pods weigh {:?}", laden.mass);
    assert!(
        laden.mass.wood > plain.mass.wood,
        "wood under pods: {} kg, without: {} kg",
        laden.mass.wood,
        plain.mass.wood
    );
    assert!(
        mean_height(part(&laden, "leaves")) < mean_height(part(&plain, "leaves")),
        "a laden crown hangs lower"
    );
    // Flesh is lighter than the wood it is drawn around.
    let bottle = grown(0, |p| {
        p.organs.flesh.base = 1.0;
        p.organs.flesh.belly = 1.0;
    });
    let woody = grown(0, |p| {
        p.organs.flesh.base = 1.0;
        p.organs.flesh.belly = 1.0;
        p.organs.flesh.density = p.wood.density;
    });
    assert!(
        bottle.mass.wood > plain.mass.wood * 1.2,
        "a bottle trunk weighs more: {} kg, plain {} kg",
        bottle.mass.wood,
        plain.mass.wood
    );
    assert!(
        woody.mass.wood > bottle.mass.wood * 1.3,
        "flesh is lighter than wood: {} kg as wood, {} kg as flesh",
        woody.mass.wood,
        bottle.mass.wood
    );
}

#[test]
fn files_from_before_organs_grow_what_they_did() {
    let spec = PlantSpec::preset(PlantKind::Tree, 0, 7);
    let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
    let params = json["params"]["Tree"].as_object_mut().unwrap();
    assert!(params.remove("organs").is_some());
    let old = PlantSpec::from_json(&json.to_string()).unwrap();
    assert_eq!(old, spec);
    assert!(same(&generate(&old), &generate(&spec)));
    // Part of an organ's settings is enough: the rest is as by default.
    let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
    json["params"]["Tree"]["organs"] = serde_json::json!({ "thorns": { "density": 9.0 } });
    let PlantParams::Tree(p) = PlantSpec::from_json(&json.to_string()).unwrap().params else {
        panic!("a tree")
    };
    assert_eq!(p.organs.thorns.density, 9.0);
    assert_eq!(
        p.organs.thorns.length,
        verdant_plants::plant::Thorns::default().length
    );
    assert!(p.organs.any());
}

#[test]
fn cards_are_the_same_plant_with_less() {
    // Off unless asked for, and then only on the last two levels.
    assert_eq!(Lod::levels_with(4, false), Lod::levels(4));
    let cards = |count| -> Vec<u32> {
        Lod::levels_with(count, true)
            .iter()
            .map(|l| l.cards)
            .collect()
    };
    assert_eq!(cards(4), [0, 0, 1, 2]);
    assert_eq!(cards(2), [0, 1]);
    assert_eq!(cards(1), [0]);
    assert!(
        Lod::levels_with(4, true)
            .iter()
            .skip(2)
            .all(|l| !l.is_full())
    );
    // A level stored before cards existed has none.
    let old: Lod = serde_json::from_str(r#"{"mesh":0.5,"keep":0.3,"screen_height":0.1}"#).unwrap();
    assert_eq!(old.cards, 0);

    let mut failures = Vec::new();
    let count = lod_count().clamp(2, 6);
    for (name, full) in all_plants(1.0) {
        let woody = full.spec.kind().has_cards();
        let plain = Lod::levels(count);
        for (index, lod) in Lod::levels_with(count, true).iter().enumerate() {
            if lod.cards == 0 {
                continue;
            }
            let without = full.at_lod(&plain[index]);
            let with = full.at_lod(lod);
            let carded = with.parts.iter().find(|p| p.name == "cards");
            if !woody {
                // Only trees, bushes and conifers have cards; the rest is as it was.
                if !same(&with, &without) {
                    failures.push(format!("{name}, level {index}: changed without cards"));
                }
                continue;
            }
            let Some(carded) = carded else {
                failures.push(format!("{name}, level {index}: no cards"));
                continue;
            };
            if with.triangle_count() >= without.triangle_count() {
                failures.push(format!(
                    "{name}, level {index}: {} triangles with cards, {} without",
                    with.triangle_count(),
                    without.triangle_count()
                ));
            }
            if !same(&with, &full.at_lod(lod)) {
                failures.push(format!("{name}, level {index}: not the same twice"));
            }
            if (with.height, with.radius, with.mass) != (full.height, full.radius, full.mass) {
                failures.push(format!("{name}, level {index}: size or weight differs"));
            }
            let (_, hi) = carded.mesh.bounds().unwrap();
            if hi.y > full.height * 1.25 + 0.05 {
                failures.push(format!(
                    "{name}, level {index}: cards reach {} m on a {} m plant",
                    hi.y, full.height
                ));
            }
            if !carded
                .mesh
                .wind
                .iter()
                .flatten()
                .all(|w| (0.0..=1.0).contains(w))
            {
                failures.push(format!("{name}, level {index}: wind weights out of range"));
            }
            // The picture shows something, and not one solid sheet. Hanging strands
            // (thorn-moss) cover under 2% of it.
            let image = verdant_plants::texture::render_with(
                &carded.material.texture,
                &carded.material.paint(),
                256,
            );
            let covered = image
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 127)
                .count() as f32
                / (image.size * image.size) as f32;
            if !(0.005..0.9).contains(&covered) {
                failures.push(format!(
                    "{name}, level {index}: the cards' picture covers {covered:.3}"
                ));
            }
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                let floating = floating_parts(&with, strength, time);
                if !floating.is_empty() {
                    failures.push(format!(
                        "{name}, level {index}, wind {strength} at {time} s: {floating:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "cards:\n{}", failures.join("\n"));
}

/// Cards and voxels that stand for leaves with an underside of their own say so, and a
/// card's picture says where it shows one.
#[test]
fn far_levels_know_the_undersides_of_their_leaves() {
    use verdant_plants::{
        plant::generate_lod,
        texture::{self, TextureSpec},
    };
    let far = |preset, voxels| {
        let spec = PlantSpec::preset(PlantKind::Tree, preset, 1);
        let lods = Lod::levels_for(4, true, voxels);
        let plant = generate_lod(&spec, lods.last().unwrap());
        let drawn = plant
            .parts
            .iter()
            .map(|part| part.material.texture.clone())
            .find(|t| matches!(t, TextureSpec::Cards(_) | TextureSpec::Voxels(_)));
        drawn.expect("a far level of cards or voxels")
    };
    // An oak's, an ash's and a horse chestnut's leaves have an underside of their own.
    for preset in [0, 17, 20] {
        for voxels in [false, true] {
            let texture = far(preset, voxels);
            let below = texture.far_below().expect("leaves with an underside");
            assert!(texture.veined_below());
            assert_eq!(texture.pale_below(), below.pale);
            assert_eq!(texture.felted_below(), below.felted);
        }
        // Most leaves on a card show their top to its front, and some their underside.
        let image = texture::render(&far(preset, false), 512);
        let (mut turned, mut count) = (0.0, 0.0);
        for (colour, normal) in image.rgba.chunks(4).zip(image.normal.chunks(4)) {
            if colour[3] > 127 {
                turned += normal[3] as f32 / 255.0;
                count += 1.0;
            }
        }
        let share: f32 = turned / count;
        assert!(
            share > 0.03 && share < 0.5,
            "tree {preset}: {share:.2} of the cards show undersides from the front"
        );
    }
    // A birch's cards of many leaves show either face as it is.
    for voxels in [false, true] {
        let texture = far(1, voxels);
        assert_eq!(texture.far_below(), None);
        assert!(!texture.veined_below());
    }
    let image = texture::render(&far(1, false), 512);
    assert!(image.normal.chunks(4).all(|n| n[3] == 255));
}

/// Only leaves have undersides: a bramble's berries on a far level say they have none, so
/// that they keep their colour from behind and from below.
#[test]
fn far_levels_tell_berries_from_leaves() {
    use verdant_plants::{
        plant::generate_lod,
        texture::{self, TextureSpec},
    };
    let spec = PlantSpec::preset(PlantKind::Bush, 17, 1);
    let red = |c: &[u8]| c[0] > 60 && c[0] as u32 > 2 * c[1] as u32;
    let green = |c: &[u8]| c[1] > c[0] && c[1] > 60;
    for voxels in [false, true] {
        let levels = Lod::levels_for(4, true, voxels);
        let plant = generate_lod(&spec, levels.last().unwrap());
        let texture = plant
            .parts
            .iter()
            .map(|part| part.material.texture.clone())
            .find(|t| matches!(t, TextureSpec::Cards(_) | TextureSpec::Voxels(_)))
            .expect("a far level of cards or voxels");
        let image = texture::render(&texture, 512);
        // How much of the pixels of a colour is leaves.
        let leaves = |of: &dyn Fn(&[u8]) -> bool| {
            let shares: Vec<f32> = image
                .rgba
                .chunks(4)
                .zip(image.normal.chunks(4))
                .filter(|(c, _)| c[3] > 127 && of(c))
                .map(|(_, n)| match voxels {
                    true => n[3] as f32 / 255.0,
                    false => (n[2] as f32 - 191.0) / 64.0,
                })
                .collect();
            assert!(shares.len() > 20, "voxels {voxels}: {}", shares.len());
            shares.iter().sum::<f32>() / shares.len() as f32
        };
        let (berries, blades) = (leaves(&red), leaves(&green));
        assert!(
            berries < 0.5 && blades > 0.8,
            "voxels {voxels}: berries {berries:.2}, leaves {blades:.2}"
        );
        // Another renderer gets a plain normal map.
        for n in texture.plain_normal(&image).chunks(4) {
            let n = [n[0], n[1], n[2], n[3]].map(|v| v as f32 / 127.5 - 1.0);
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!(n[3] == 1.0 && n[2] >= 0.0 && (length - 1.0).abs() < 0.02);
        }
        let Some(bricks) = &plant.bricks else {
            assert!(!voxels);
            continue;
        };
        let shares = || bricks.levels[0].colours.iter().map(|c| c[3]);
        assert!(shares().max() > Some(200) && shares().min() < Some(128));
    }
}

/// Voxels take part of the sun's light off for the shade in a crown in leaf, none for a
/// bare one, and the bricks say the same as the cubes.
#[test]
fn voxels_know_the_shade_in_their_crown() {
    use verdant_plants::{plant::Season, texture::TextureSpec};
    let levels = Lod::levels_for(4, true, true);
    let sun = |kind, preset, season| {
        let plant = &in_season(kind, preset, 1, season, &levels[3..])[0];
        let palette = plant
            .parts
            .iter()
            .find_map(|part| match &part.material.texture {
                TextureSpec::Voxels(palette) => Some(palette.clone()),
                _ => None,
            })
            .expect("voxels");
        let bricks = plant.bricks.as_ref().expect("bricks");
        assert_eq!(bricks.sun, palette.sun());
        assert_eq!(bricks.below, palette.below());
        palette.sun()
    };
    for (kind, preset) in [
        (PlantKind::Tree, 0),
        (PlantKind::Bush, 7),
        (PlantKind::Conifer, 0),
    ] {
        let summer = sun(kind, preset, Season::Summer);
        assert!(summer > 0.5 && summer < 1.0, "{kind:?} {preset}: {summer}");
        let winter = sun(kind, preset, Season::Winter);
        if kind == PlantKind::Conifer {
            assert_eq!(winter, summer, "a spruce keeps its needles");
        } else {
            assert!(winter > 0.95, "{kind:?} {preset} in winter: {winter}");
        }
    }
}

/// The bricks a renderer traces hold the voxel level: every copy's colours match its
/// masks, the first copy fills the cells the cubes fill, and each next copy is coarser,
/// down to a plant at most four cells high. Other levels have none.
#[test]
fn voxel_levels_come_as_bricks() {
    for (kind, preset) in [
        (PlantKind::Conifer, 5),
        (PlantKind::Conifer, 4),
        (PlantKind::Tree, 0),
    ] {
        for seed in [1, 7] {
            let spec = PlantSpec::preset(kind, preset, seed);
            let full = generate(&spec);
            let levels = Lod::levels_for(4, true, true);
            assert!(full.at_lod(&levels[2]).bricks.is_none());
            let plant = full.at_lod(&levels[3]);
            let Some(bricks) = &plant.bricks else {
                panic!("{kind:?} {preset} seed {seed}: no bricks");
            };
            assert!(bricks.cell > 0.0 && bricks.levels.len() >= 2);
            let mut filled = Vec::new();
            for level in &bricks.levels {
                let set: u32 = level.bricks.iter().map(|b| b.mask.count_ones()).sum();
                assert_eq!(set as usize, level.colours.len());
                for pair in level.bricks.windows(2) {
                    assert_eq!(pair[1].first, pair[0].first + pair[0].mask.count_ones());
                }
                assert!(level.bricks.iter().all(|b| b.mask != 0));
                filled.push(set);
            }
            for pair in filled.windows(2) {
                assert!(
                    pair[1] < pair[0],
                    "{kind:?} {preset} seed {seed}: {filled:?}"
                );
            }
            // The cubes' level holds as many cells as faces need: at least a cube's
            // worth of faces for every 6 filled cells (they share faces).
            let cubes = plant.parts.iter().find(|p| p.name == "voxels").unwrap();
            assert!(cubes.mesh.triangle_count() as u32 >= filled[0] / 3);
            let last = bricks.levels.last().unwrap();
            assert!(
                last.bricks.len() <= 8,
                "{kind:?} {preset} seed {seed}: {}",
                last.bricks.len()
            );
        }
    }
}

#[test]
fn voxels_are_the_same_plant_with_less() {
    // Only on the last level, as many orders up as cards would go there.
    assert_eq!(Lod::levels_for(4, true, false), Lod::levels_with(4, true));
    let levels = |count, cards| -> Vec<(u32, bool)> {
        Lod::levels_for(count, cards, true)
            .iter()
            .map(|l| (l.cards, l.voxels))
            .collect()
    };
    assert_eq!(
        levels(4, false),
        [(0, false), (0, false), (0, false), (2, true)]
    );
    assert_eq!(
        levels(4, true),
        [(0, false), (0, false), (1, false), (2, true)]
    );
    assert_eq!(levels(2, false), [(0, false), (1, true)]);
    assert_eq!(levels(1, false), [(0, false)]);
    // A level stored before voxels existed has none.
    let old: Lod =
        serde_json::from_str(r#"{"mesh":0.5,"keep":0.3,"screen_height":0.1,"cards":2}"#).unwrap();
    assert!(!old.voxels);

    let mut failures = Vec::new();
    let count = lod_count().clamp(2, 6);
    for (name, full) in all_plants(1.0) {
        let woody = full.spec.kind().has_cards();
        let plain = Lod::levels(count);
        let lod = Lod::levels_for(count, false, true)[count - 1];
        let without = full.at_lod(&plain[count - 1]);
        let with = full.at_lod(&lod);
        let voxels = with.parts.iter().find(|p| p.name == "voxels");
        if !woody {
            if !same(&with, &without) {
                failures.push(format!("{name}: changed without voxels"));
            }
            continue;
        }
        if with.parts.iter().any(|p| p.name == "cards") {
            failures.push(format!("{name}: cards beside the voxels"));
        }
        // A plant without leaves, or one whose voxels would cost more than they
        // save, keeps the plain level.
        let Some(voxels) = voxels else {
            if !same(&with, &without) {
                failures.push(format!("{name}: no voxels, and not the plain level"));
            }
            continue;
        };
        if with.triangle_count() >= without.triangle_count() {
            failures.push(format!(
                "{name}: {} triangles with voxels, {} without",
                with.triangle_count(),
                without.triangle_count()
            ));
        }
        if !same(&with, &full.at_lod(&lod)) {
            failures.push(format!("{name}: not the same twice"));
        }
        if (with.height, with.radius, with.mass) != (full.height, full.radius, full.mass) {
            failures.push(format!("{name}: size or weight differs"));
        }
        let (_, hi) = voxels.mesh.bounds().unwrap();
        if hi.y > full.height * 1.25 + 0.05 {
            failures.push(format!(
                "{name}: voxels reach {} m on a {} m plant",
                hi.y, full.height
            ));
        }
        if !voxels
            .mesh
            .wind
            .iter()
            .flatten()
            .all(|w| (0.0..=1.0).contains(w))
        {
            failures.push(format!("{name}: wind weights out of range"));
        }
        // Every cube's corners look up the middle of one square of the palette. A cell
        // shut in on every side draws no face, so its colour may go unused.
        let verdant_plants::texture::TextureSpec::Voxels(palette) = &voxels.material.texture else {
            failures.push(format!("{name}: the voxels have no palette"));
            continue;
        };
        let image = verdant_plants::texture::render_with(
            &voxels.material.texture,
            &voxels.material.paint(),
            64,
        );
        let size = image.size as i64;
        let pixel = |uv: [f32; 2], dx: i64, dy: i64| {
            let x = ((uv[0] * size as f32) as i64 + dx).clamp(0, size - 1);
            let y = ((uv[1] * size as f32) as i64 + dy).clamp(0, size - 1);
            let at = ((y * size + x) * 4) as usize;
            [image.rgba[at], image.rgba[at + 1], image.rgba[at + 2]]
        };
        let mut seen = std::collections::HashSet::new();
        for &uv in &voxels.mesh.uvs {
            let middle = pixel(uv, 0, 0);
            if [(-2, -2), (2, -2), (-2, 2), (2, 2)]
                .iter()
                .any(|&(dx, dy)| pixel(uv, dx, dy) != middle)
            {
                failures.push(format!(
                    "{name}: a cube's uv {uv:?} is not in a square's middle"
                ));
                break;
            }
            seen.insert(middle);
        }
        if seen.is_empty() || seen.len() > palette.len() {
            failures.push(format!(
                "{name}: the cubes use {} colours of a palette of {}",
                seen.len(),
                palette.len()
            ));
        }
        for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
            let floating = floating_parts(&with, strength, time);
            if !floating.is_empty() {
                failures.push(format!("{name}, wind {strength} at {time} s: {floating:?}"));
            }
        }
        // The stems of a bush swing apart; cubes shared between them were drawn out to
        // more than twice their size. Cubes pushed smaller count as well.
        // Where two limbs of an oak pass a hand apart, a cube between them follows both:
        // the worst of 40 seeds is drawn out by 0.44, the next by 0.36.
        // A cherry's low limbs spread side by side and swing apart, and its blossom fills
        // the cells between them: 0.09 to 0.118 usually on seeds 1 to 24.
        let limit = if name.contains("Cherry") { 0.12 } else { 0.1 };
        let (usual, most) = out_of_shape(&with, &voxels.mesh, true);
        if usual > limit || most > 0.5 {
            failures.push(format!(
                "{name}: voxels out of shape by {usual:.3} usually, {most:.3} at most"
            ));
        }
    }
    assert!(failures.is_empty(), "voxels:\n{}", failures.join("\n"));
}

#[test]
fn a_willows_curtain_keeps_its_cubes_square() {
    // The curtain hangs metres below the bark a voxel level draws. Neighbouring corners
    // there took the wind of a limb and of the still trunk, and cubes were drawn out by
    // up to 0.91 on these seeds.
    for seed in [2, 5, 10, 18] {
        let full = generate(&PlantSpec::preset(PlantKind::Tree, WILLOW, seed));
        let level = full.at_lod(&Lod::levels_for(4, false, true)[3]);
        let voxels = level.parts.iter().find(|p| p.name == "voxels").unwrap();
        let (usual, most) = out_of_shape(&level, &voxels.mesh, true);
        assert!(
            usual <= 0.1 && most <= 0.5,
            "seed {seed}: {usual:.3} {most:.3}"
        );
    }
}

#[test]
fn glb_holds_the_voxels_of_the_last_level() {
    let full = generate(&PlantSpec::preset(PlantKind::Tree, 0, 1));
    let options = ExportOptions {
        voxels: true,
        ..ExportOptions::default()
    };
    let json = glb_json(&glb(&full, &options).unwrap());
    let plain = glb_json(&glb(&full, &ExportOptions::default()).unwrap());
    let materials = json["materials"].as_array().unwrap();
    let before = plain["materials"].as_array().unwrap().len();
    assert_eq!(materials.len(), before + 1, "{}", json["materials"]);
    // Solid: no alpha test, drawn from one side.
    let voxels = materials
        .iter()
        .find(|m| m["name"].as_str().is_some_and(|n| n.contains("voxels")))
        .unwrap_or_else(|| panic!("no voxel material in {}", json["materials"]));
    assert_ne!(voxels["alphaMode"], "MASK");
    assert_ne!(voxels["doubleSided"], true);
    let lods = &json["nodes"][0]["extras"]["verdant"]["lods"];
    let flags: Vec<bool> = lods
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["voxels"].as_bool().unwrap_or(false))
        .collect();
    assert_eq!(flags, [false, false, false, true]);
    // A file without cards or voxels is what it was before they existed.
    for level in plain["nodes"][0]["extras"]["verdant"]["lods"]
        .as_array()
        .unwrap()
    {
        let level = level.as_object().unwrap();
        assert!(
            !level.contains_key("cards") && !level.contains_key("voxels"),
            "{level:?}"
        );
    }
}

/// A conifer's flat branches seen from the side: the cards that lie in them are edge-on
/// there and fade out, so each cluster needs upright cards too, or the far tree is a
/// bare trunk. Two orders up a whole ring of branches is one cluster, with far fewer
/// cards than its branches have between them.
#[test]
fn conifer_cards_show_from_the_side_and_rings_take_fewer() {
    for i in 0..PlantKind::Conifer.presets().len().min(2) {
        let name = PlantKind::Conifer.presets()[i];
        let full = generate(&PlantSpec::preset(PlantKind::Conifer, i, 7));
        let level = Lod::levels(4)[2];
        let cards_of = |rings: bool| {
            let plant = full.at_lod(&Lod {
                cards: 1,
                keep: 1.0,
                rings,
                ..level
            });
            let cards = plant
                .parts
                .iter()
                .find(|p| p.name == "cards")
                .unwrap_or_else(|| panic!("{name}: no cards (rings {rings})"));
            // Five vertices a card, all with the card's normal.
            let all = cards.mesh.normals.len() / 5;
            let upright = cards
                .mesh
                .normals
                .chunks(5)
                .filter(|n| n[0][1].abs() < 0.5)
                .count();
            (all, upright, plant.triangle_count())
        };
        let (branch_cards, branch_upright, branch_triangles) = cards_of(false);
        let (ring_cards, ring_upright, ring_triangles) = cards_of(true);
        // The spruce's branches are the flat ones; a pine's rise, and its cards with them.
        assert!(
            i > 0 || (branch_upright * 5 > branch_cards && ring_upright * 3 > ring_cards),
            "{name}: {branch_upright} of {branch_cards} branch cards and {ring_upright} of \
             {ring_cards} ring cards stand upright"
        );
        assert!(
            ring_cards * 3 < branch_cards && ring_triangles * 2 < branch_triangles,
            "{name}: {ring_cards} ring cards ({ring_triangles} triangles), {branch_cards} \
             branch cards ({branch_triangles})"
        );
    }
}

/// Rings are asked for: the levels `Lod::levels_for` makes draw a conifer's branches as
/// cards whatever the depth, as they did before rings.
#[test]
fn default_card_levels_keep_a_conifers_branch_cards() {
    let full = generate(&PlantSpec::preset(PlantKind::Conifer, 0, 7));
    let levels = Lod::levels_for(4, true, false);
    let last = levels.last().unwrap();
    assert!(last.cards >= 2 && !last.rings);
    let branch = full.at_lod(&Lod { cards: 1, ..*last });
    assert_eq!(
        full.at_lod(last).triangle_count(),
        branch.triangle_count(),
        "a conifer's cards at depth {} are not its branch cards",
        last.cards
    );
}

#[test]
fn default_card_levels_of_trees_and_bushes_are_what_they_were() {
    // Triangles at each default level before conifers had view and ring cards. Exact
    // counts hold on Apple silicon only; CI skips this test on x86 (see AGENTS.md).
    for (kind, was) in [
        (PlantKind::Tree, [261721, 155251, 59690, 8556]),
        (PlantKind::Bush, [12630, 8098, 3463, 2368]),
    ] {
        let full = generate(&PlantSpec::preset(kind, 0, 1));
        let now: Vec<usize> = Lod::levels_for(4, true, false)
            .iter()
            .map(|lod| full.at_lod(lod).triangle_count())
            .collect();
        assert_eq!(now, was, "{kind:?}");
    }
}

#[test]
fn glb_holds_the_cards_of_each_level() {
    let full = generate(&PlantSpec::preset(PlantKind::Tree, 0, 1));
    let options = ExportOptions {
        cards: true,
        ..ExportOptions::default()
    };
    let json = glb_json(&glb(&full, &options).unwrap());
    let plain = glb_json(&glb(&full, &ExportOptions::default()).unwrap());
    // The two card levels show different pictures, so each has a material of its own.
    let materials = json["materials"].as_array().unwrap().len();
    let before = plain["materials"].as_array().unwrap().len();
    assert_eq!(materials, before + 2, "{}", json["materials"]);
    let lods = &json["nodes"][0]["extras"]["verdant"]["lods"];
    let cards: Vec<u64> = lods
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["cards"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(cards, [0, 0, 1, 2]);
}

/// A recipe file written by hand: what it leaves out keeps its default, and a rule may
/// name itself, which the limits on depth and counts end.
#[test]
fn recipe_files_load_and_grow() {
    use verdant_plants::plant::{Grows, Place, RecipeParams};
    let json = r#"{ "params": { "Recipe": {
        "stems": 3,
        "rules": [
            { "length": 1.2, "grows": [
                { "grows": { "Axis": 0 }, "place": "Along", "count": 4, "scale": 0.7 },
                { "grows": { "Leaf": { "size": 0.1 } }, "place": "Rings", "count": 3 },
                { "grows": { "Organ": { "kind": "Orb", "size": 0.08 } }, "place": "Tip" }
            ] }
        ]
    } } }"#;
    let spec = PlantSpec::from_json(json).unwrap();
    let PlantParams::Recipe(recipe) = &spec.params else {
        panic!("a recipe was asked for");
    };
    assert_eq!(recipe.stems, 3);
    assert_eq!(recipe.rules[0].grows[0].grows, Grows::Axis(0));
    assert_eq!(recipe.rules[0].grows[1].place, Place::Rings);
    assert_eq!(
        recipe.rules[0].radius,
        RecipeParams::default().rules[0].radius
    );
    assert_eq!(PlantSpec::from_json(&spec.to_json()).unwrap(), spec);
    let plant = generate(&spec);
    assert!(plant.triangle_count() > 0);
    assert!(plant.parts.iter().any(|p| p.name == "leaves"));
    assert!(plant.parts.iter().any(|p| p.name == "pods"));
    for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
        let floating = floating_parts(&plant, strength, time);
        assert!(floating.is_empty(), "wind {strength}: {floating:?}");
    }
    // An empty recipe is one plain stem, not a panic.
    let empty = PlantSpec::from_json(r#"{ "params": { "Recipe": { "rules": [] } } }"#).unwrap();
    assert!(generate(&empty).triangle_count() > 0);
}

/// Recipes nobody tried, drawn from the ranges the panel offers: each must build, the
/// same twice, stay joined in still air and wind at full detail, at less detail and at
/// the lowest level, and keep within the limits.
#[test]
fn random_recipes_hold_together() {
    use verdant_plants::{plant::RecipeParams, rng::Rng};
    let count: u64 = std::env::var("VERDANT_RECIPES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(20);
    let mut failures = Vec::new();
    for k in 0..count {
        let params = RecipeParams::random(&mut Rng::new(k * 7919 + 13));
        for detail in [1.0, 0.4] {
            let spec = PlantSpec {
                seed: k as u32,
                detail,
                params: PlantParams::Recipe(params.clone()),
            };
            let started = std::time::Instant::now();
            let lods = generate_lods(&spec, 4);
            let took = started.elapsed().as_secs_f32();
            let full = &lods[0].1;
            if took > 20.0 {
                failures.push(format!("recipe {k}, detail {detail}: took {took:.1} s"));
            }
            if !same(full, &generate(&spec)) {
                failures.push(format!("recipe {k}, detail {detail}: grown differently"));
            }
            if full.triangle_count() > 3_000_000 {
                failures.push(format!("recipe {k}: {} triangles", full.triangle_count()));
            }
            for (index, (_, plant)) in lods.iter().enumerate() {
                if index != 0 && index != lods.len() - 1 {
                    continue;
                }
                for part in &plant.parts {
                    if !part.mesh.positions.iter().flatten().all(|v| v.is_finite()) {
                        failures.push(format!(
                            "recipe {k}: {} has a vertex at infinity",
                            part.name
                        ));
                    }
                    if !part
                        .mesh
                        .wind
                        .iter()
                        .flatten()
                        .all(|w| (0.0..=1.0).contains(w))
                    {
                        failures.push(format!("recipe {k}: wind weights out of range"));
                    }
                }
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                    let floating = floating_parts(plant, strength, time);
                    if !floating.is_empty() {
                        failures.push(format!(
                            "recipe {k}, detail {detail}, level {index}, wind {strength} at \
                             {time} s: {floating:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "random recipes:\n{}",
        failures.join("\n")
    );
}

/// Prints random recipe `RECIPE` (see `random_recipes_hold_together`) as a parameter
/// file, for `--params` in the viewer.
#[test]
#[ignore]
fn recipe_dump() {
    use verdant_plants::{plant::RecipeParams, rng::Rng};
    let k: u64 = std::env::var("RECIPE").expect("RECIPE").parse().unwrap();
    let spec = PlantSpec {
        seed: k as u32,
        detail: 1.0,
        params: PlantParams::Recipe(RecipeParams::random(&mut Rng::new(k * 7919 + 13))),
    };
    println!("{}", serde_json::to_string_pretty(&spec).unwrap());
}

/// `describe` reads the notes and the names of the parameters from the source. A
/// declaration it cannot read shows as a value without one.
#[test]
fn every_parameter_is_described() {
    for kind in PlantKind::ALL {
        for preset in 0..kind.presets().len() {
            let spec = PlantSpec::preset(kind, preset, 1);
            let (fields, lost) = verdant_plants::describe::fields(&spec);
            assert_eq!(lost, Vec::<String>::new(), "{} {preset}", kind.slug());
            // Every value of the file is there, at the path it has in the file.
            let file: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
            for field in fields.iter().filter(|f| f.value.is_some()) {
                let mut at = &file;
                for step in field.path.split(['.', '[']) {
                    at = match step.strip_suffix(']') {
                        Some(index) => &at[index.parse::<usize>().unwrap()],
                        None => &at[step],
                    };
                }
                let value = field.value.as_ref().unwrap();
                // An enum that holds a value is told by its name alone.
                let same = at == value || at.get(value.as_str().unwrap_or("")).is_some();
                assert!(same, "{}: {value} is not {at}", field.path);
            }
        }
    }
    let spec = PlantSpec::preset(PlantKind::Grass, 0, 1);
    let (fields, _) = verdant_plants::describe::fields(&spec);
    let field = |path: &str| fields.iter().find(|f| f.path == path).expect(path);
    assert_eq!(field("params.Grass.height").doc, "Metres.");
    assert_eq!(field("params.Grass.height").ty, "f32");
    let heads = field("params.Grass.seed_head");
    let names: Vec<&str> = heads.options.iter().map(|o| o.name.as_str()).collect();
    for head in verdant_plants::plant::SeedHead::ALL {
        assert!(names.contains(&format!("{head:?}").as_str()), "{head:?}");
    }
    assert_eq!(names.len(), verdant_plants::plant::SeedHead::ALL.len());
}

/// Crown shade: off, no plant carries any; on, every vertex of every level gets the
/// share of the sky the full plant's crown leaves it, and the inside of the crown and
/// the trunk under it get less than the top.
#[test]
fn crown_shade_darkens_the_inside_of_the_crown_at_every_level() {
    for (_, level) in generate_lods(&PlantSpec::preset(PlantKind::Bush, 0, 1), 4) {
        assert!(level.parts.iter().all(|p| p.mesh.shade.is_empty()));
    }
    let mut spec = PlantSpec::preset(PlantKind::Bush, 0, 1);
    spec.params.look_mut().crown_shade = 1.0;
    let levels = generate_lods(&spec, 4);
    // Mean shade of the leaves in the top and the bottom fifth of the plant.
    let band = |plant: &Plant, lo: f32, hi: f32| {
        let (mut sum, mut n) = (0.0, 0);
        for part in plant.parts.iter().filter(|p| p.material.thin) {
            for (p, s) in part.mesh.positions.iter().zip(&part.mesh.shade) {
                let up = p[1] / plant.height;
                if (lo..hi).contains(&up) {
                    sum += s;
                    n += 1;
                }
            }
        }
        sum / n.max(1) as f32
    };
    let (full_top, full_low) = (band(&levels[0].1, 0.8, 1.01), band(&levels[0].1, 0.0, 0.4));
    assert!(full_top > full_low + 0.15, "top {full_top}, low {full_low}");
    for (lod, level) in &levels {
        for part in &level.parts {
            assert_eq!(
                part.mesh.shade.len(),
                part.mesh.positions.len(),
                "{}",
                part.name
            );
            assert!(part.mesh.shade.iter().all(|s| (0.0..=1.0).contains(s)));
        }
        // A lower level is shaded by the full plant's crown, so it is about as dark.
        // Its fewer, larger leaves reach further out of the crown, into more light:
        // the Berry bush's last level is 0.12 brighter at the top and 0.13 at the foot.
        let (top, low) = (band(level, 0.8, 1.01), band(level, 0.0, 0.4));
        assert!(
            (top - full_top).abs() < 0.15 && (low - full_low).abs() < 0.15,
            "{lod:?}: top {top} against {full_top}, low {low} against {full_low}"
        );
        assert!(top > low + 0.15, "{lod:?}: top {top}, low {low}");
    }
    let json = glb_json(&glb(&levels[0].1, &ExportOptions::default()).unwrap());
    let attributes = &json["meshes"][0]["primitives"][0]["attributes"];
    assert!(attributes["_SHADE"].is_u64(), "{attributes}");
    assert_eq!(
        json["nodes"][0]["extras"]["verdant"]["shade_attribute"],
        "_SHADE"
    );
}

/// Collision shapes go into the file only when asked for, as `KHR_implicit_shapes`
/// on collider nodes under one node in the scene.
#[test]
fn glb_holds_collision_shapes_when_asked() {
    use verdant_plants::plant::CollisionOptions;
    let full = generate(&PlantSpec::preset(PlantKind::Tree, 0, 1));
    let plain = glb_json(&glb(&full, &ExportOptions::default()).unwrap());
    assert!(plain["extensions"].is_null());
    assert_eq!(plain["scenes"][0]["nodes"], serde_json::json!([0]));

    let asked = CollisionOptions {
        foliage: true,
        ..CollisionOptions::default()
    };
    let shapes = full.collision(&asked);
    assert!(shapes.capsules.len() > 5 && !shapes.spheres.is_empty());
    let options = ExportOptions {
        collision: Some(asked),
        ..ExportOptions::default()
    };
    let json = glb_json(&glb(&full, &options).unwrap());
    let all = json["extensions"]["KHR_implicit_shapes"]["shapes"]
        .as_array()
        .unwrap();
    assert_eq!(all.len(), shapes.capsules.len() + shapes.spheres.len());
    let root = json["nodes"][0]["extras"]["verdant"]["collision"]["node"]
        .as_u64()
        .unwrap() as usize;
    assert_eq!(json["scenes"][0]["nodes"], serde_json::json!([0, root]));
    let children = json["nodes"][root]["children"].as_array().unwrap();
    assert_eq!(children.len(), all.len());
    // The first capsule stands on the ground at the foot of the trunk, upright.
    let first = &json["nodes"][children[0].as_u64().unwrap() as usize];
    let shape = first["extensions"]["KHR_physics_rigid_bodies"]["collider"]["geometry"]["shape"]
        .as_u64()
        .unwrap() as usize;
    assert_eq!(all[shape]["type"], "capsule");
    let c = shapes.capsules[0];
    assert!(c.a.y.abs() < 0.2 && c.a.x.hypot(c.a.z) < 0.5, "{c:?}");
    let used: Vec<&str> = json["extensionsUsed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e.as_str())
        .collect();
    assert!(used.contains(&"KHR_implicit_shapes") && used.contains(&"KHR_physics_rigid_bodies"));
}

/// The wood of a plant of `kind`, if it has any.
fn wood_of(params: &mut PlantParams) -> Option<&mut Wood> {
    match params {
        PlantParams::Bush(p) | PlantParams::Tree(p) => Some(&mut p.wood),
        PlantParams::Conifer(p) => Some(&mut p.wood),
        PlantParams::Palm(p) => Some(&mut p.wood),
        PlantParams::Recipe(p) => Some(&mut p.wood),
        _ => None,
    }
}

#[test]
fn sunk_trunks_reach_into_the_ground_and_change_nothing_above_it() {
    const SINK: f32 = 0.6;
    let mut failures = Vec::new();
    for kind in [
        PlantKind::Tree,
        PlantKind::Bush,
        PlantKind::Conifer,
        PlantKind::Palm,
        PlantKind::Recipe,
    ] {
        for seed in seeds() {
            let plain_spec = PlantSpec::preset(kind, 0, seed);
            let mut spec = plain_spec.clone();
            *wood_of(&mut spec.params).expect("woody kinds have wood") = Wood {
                sink: SINK,
                ..*wood_of(&mut plain_spec.clone().params).unwrap()
            };
            let name = format!("{}, seed {seed}", kind.label());
            let plain = generate(&plain_spec);
            let sunk = generate(&spec);
            let lowest = part(&sunk, "bark")
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::MAX, f32::min);
            if (lowest + SINK).abs() > 0.05 {
                failures.push(format!("{name}: the bark reaches down to {lowest} m"));
            }
            // What is above the ground is what it was; the mass counts none of the rest.
            if (sunk.height - plain.height).abs() > 1e-4 {
                failures.push(format!(
                    "{name}: {} m high, was {}",
                    sunk.height, plain.height
                ));
            }
            let (a, b) = (sunk.mass.total(), plain.mass.total());
            if (a - b).abs() > b * 1e-3 {
                failures.push(format!("{name}: weighs {a} kg, was {b}"));
            }
            for (other, base) in sunk.parts.iter().zip(&plain.parts) {
                if other.name != "bark" && other.mesh.positions != base.mesh.positions {
                    failures.push(format!("{name}: {} moved", other.name));
                }
            }
            if !floating_parts(&sunk, 2.5, 1.7).is_empty() {
                failures.push(format!("{name}: parts float"));
            }
            // The collision shapes follow the trunk down.
            let shapes = sunk.collision(&verdant_plants::plant::CollisionOptions::default());
            let deepest = shapes
                .capsules
                .iter()
                .map(|c| c.a.y.min(c.b.y))
                .fold(f32::MAX, f32::min);
            if deepest > -SINK * 0.9 {
                failures.push(format!("{name}: the lowest capsule ends at {deepest} m"));
            }
        }
    }
    assert!(failures.is_empty(), "sink:\n{}", failures.join("\n"));
}

#[test]
fn broken_limbs_are_stubs_that_stay_on_the_tree() {
    let mut failures = Vec::new();
    for (kind, preset) in [
        (PlantKind::Tree, 0),
        (PlantKind::Tree, 1),
        (PlantKind::Tree, 2),
        (PlantKind::Bush, 0),
    ] {
        for seed in seeds() {
            let plain_spec = PlantSpec::preset(kind, preset, seed);
            let mut spec = plain_spec.clone();
            let (PlantParams::Tree(p) | PlantParams::Bush(p)) = &mut spec.params else {
                panic!("trees and bushes hold woody parameters");
            };
            p.broken = 0.4;
            let name = format!("{} {preset}, seed {seed}", kind.label());
            let plain = generate(&plain_spec);
            let lods = generate_lods(&spec, lod_count());
            let full = &lods[0].1;
            if !same(full, &generate(&spec)) {
                failures.push(format!("{name}: grown differently a second time"));
            }
            // Whatever grew on a broken limb went with it.
            let leaves = |plant: &Plant| part(plant, "leaves").triangle_count();
            if leaves(full) >= leaves(&plain) {
                failures.push(format!(
                    "{name}: {} leaf triangles, {} without breaks",
                    leaves(full),
                    leaves(&plain)
                ));
            }
            let counts: Vec<usize> = lods.iter().map(|(_, p)| p.triangle_count()).collect();
            if !counts.windows(2).all(|w| w[1] <= w[0]) {
                failures.push(format!("{name}: a level is heavier: {counts:?}"));
            }
            // Plain levels, and the levels drawn with cards and with voxels: a stub of
            // the order drawn as cards opens a cluster that holds only its own bark.
            let count = lod_count().clamp(2, 6);
            let drawn = lods
                .iter()
                .map(|(_, plant)| ("plain", plant.clone()))
                .chain(
                    Lod::levels_with(count, true)
                        .into_iter()
                        .map(|lod| ("cards", full.at_lod(&lod))),
                )
                .chain(
                    Lod::levels_for(count, false, true)
                        .into_iter()
                        .map(|lod| ("voxels", full.at_lod(&lod))),
                );
            for (index, (how, plant)) in drawn.enumerate() {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    if !floating.is_empty() {
                        failures.push(format!(
                            "{name}, {how} level {index}, wind {strength} at {time} s: \
                             {floating:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "broken limbs:\n{}",
        failures.join("\n")
    );
}

/// The ages the age tests grow every preset that ages at: `VERDANT_AGES=0,0.1,0.6`
/// widens them.
fn ages() -> Vec<f32> {
    match std::env::var("VERDANT_AGES") {
        Ok(list) => list
            .split(',')
            .map(|a| {
                a.trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("VERDANT_AGES: '{a}' is not a number"))
            })
            .collect(),
        Err(_) => vec![0.0, 0.2, 1.0],
    }
}

fn aged(kind: PlantKind, preset: usize, seed: u32, age: f32) -> PlantSpec {
    let mut spec = PlantSpec::preset(kind, preset, seed);
    spec.params.growth_mut().expect("this kind ages").age = age;
    spec
}

/// Every preset that changes with age, at the ages of [`ages`] and seed 1.
fn aged_plants() -> Vec<(String, Plant)> {
    let mut out = Vec::new();
    for kind in PlantKind::ALL {
        for (i, name) in kind.presets().iter().enumerate() {
            if PlantSpec::preset(kind, i, 1)
                .params
                .growth()
                .is_none_or(|g| g.ranges.is_empty())
            {
                continue;
            }
            for age in ages() {
                out.push((
                    format!("{} / {name} / age {age}", kind.label()),
                    generate(&aged(kind, i, 1, age)),
                ));
            }
        }
    }
    out
}

/// Prints what every tree, bush, conifer and palm preset's stems are held to, at the
/// ages of [`ages`]: `cargo test --release --test generate stature_report -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn stature_report() {
    println!(
        "| plant | age | height m | stems | trunk cm | leaf m² | wood per leaf 1e-4 | buckling | gale m/s |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for kind in [
        PlantKind::Tree,
        PlantKind::Bush,
        PlantKind::Conifer,
        PlantKind::Palm,
    ] {
        for (i, name) in kind.presets().iter().enumerate() {
            // `VERDANT_PRESETS=beech,oak` keeps the presets whose name holds one of them.
            if std::env::var("VERDANT_PRESETS").is_ok_and(|only| {
                !only
                    .split(',')
                    .any(|part| name.to_lowercase().contains(&part.trim().to_lowercase()))
            }) {
                continue;
            }
            for (age, seed) in ages()
                .into_iter()
                .flat_map(|age| seeds().into_iter().map(move |seed| (age, seed)))
            {
                let plant = generate(&aged(kind, i, seed, age));
                let (s, wood) = (plant.stature, plant.spec.params.wood().unwrap());
                println!(
                    "| {} / {name} / seed {seed} | {age} | {:.2} | {} | {:.1} | {:.1} | {:.2} | {:.1} | {:.0} |",
                    kind.label(),
                    plant.height,
                    s.stems,
                    s.radius * 200.0,
                    s.leaves,
                    s.pipe() * 1.0e4,
                    s.buckling(wood, plant.height),
                    s.gale(wood),
                );
            }
        }
    }
}

#[test]
fn every_age_holds_together() {
    let mut failures = Vec::new();
    let mut aging = 0;
    for (name, plant) in aged_plants() {
        aging += 1;
        assert!(
            plant
                .parts
                .iter()
                .all(|p| p.mesh.positions.iter().flatten().all(|v| v.is_finite())),
            "{name}"
        );
        assert!(plant.triangle_count() > 0, "{name}");
        for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
            let floating = floating_parts(&plant, strength, time);
            if !floating.is_empty() {
                failures.push(format!("{name}, wind {strength}: {floating:?}"));
            }
        }
        // A level of detail of an aged plant is the same aged plant with less.
        let low = plant.at_lod(&Lod::levels(3)[2]);
        if low.triangle_count() > plant.triangle_count() {
            failures.push(format!("{name}: its last level is heavier"));
        }
    }
    // Trees, bushes, conifers and palms.
    assert!(aging >= 28 * ages().len(), "{aging}");
    assert!(failures.is_empty(), "aged plants:\n{}", failures.join("\n"));
}

/// The middle height of the leaves, needles or fronds, as a share of the plant's height.
fn foliage_middle(plant: &Plant) -> f32 {
    let mut heights: Vec<f32> = plant
        .parts
        .iter()
        .filter(|p| p.material.thin)
        .flat_map(|p| p.mesh.positions.iter().map(|v| v[1] / plant.height))
        .collect();
    heights.sort_by(f32::total_cmp);
    heights[heights.len() / 2]
}

#[test]
fn a_sapling_is_not_a_small_old_tree() {
    // Broad-leaved trees spread with age; spruces and palms grow up out of a wide
    // young form; a pine's crown climbs its trunk and spreads into a broad top, so it
    // ends no narrower than its sapling. A conifer's crown climbs its trunk.
    #[derive(PartialEq)]
    enum Width {
        Spreads,
        Narrows,
        Holds,
    }
    for (kind, preset, width) in [
        (PlantKind::Tree, 0, Width::Spreads),
        (PlantKind::Tree, 1, Width::Spreads),
        (PlantKind::Tree, 2, Width::Spreads),
        (PlantKind::Conifer, 0, Width::Narrows),
        (PlantKind::Conifer, 4, Width::Holds),
        (PlantKind::Palm, 0, Width::Narrows),
    ] {
        let plants: Vec<Plant> = [0.0, 0.25, 0.5, 0.75, 1.0]
            .into_iter()
            .map(|age| generate(&aged(kind, preset, 7, age)))
            .collect();
        let name = kind.presets()[preset];
        // It grows: taller and heavier every step.
        for w in plants.windows(2) {
            assert!(w[1].height > w[0].height, "{name} grows taller");
            let mass = |p: &Plant| p.mass.wood + p.mass.leaves;
            assert!(mass(&w[1]) > mass(&w[0]), "{name} grows heavier");
        }
        let (sapling, old) = (&plants[0], &plants[4]);
        // Not the same shape at another scale.
        let wide = |plant: &Plant| plant.radius / plant.height;
        let (more, less, by) = match width {
            Width::Spreads => (wide(old), wide(sapling), 1.4),
            Width::Narrows => (wide(sapling), wide(old), 1.4),
            Width::Holds => (wide(old), wide(sapling), 1.0),
        };
        assert!(
            more > by * less,
            "{name}: {} against {}",
            wide(sapling),
            wide(old)
        );
        if kind == PlantKind::Conifer {
            assert!(
                foliage_middle(old) > foliage_middle(sapling) + 0.1,
                "{name}: needles around {} against {}",
                foliage_middle(sapling),
                foliage_middle(old)
            );
        }
        // A sapling is a whip, an old tree stout: the trunk thickens far more than the
        // tree grows taller. A pine stays the most slender, at about 1.7.
        let trunk = |plant: &Plant| match &plant.spec.params {
            PlantParams::Tree(p) | PlantParams::Bush(p) => p.trunk_radius,
            PlantParams::Conifer(p) => p.trunk_radius,
            PlantParams::Palm(p) => p.trunk_radius,
            _ => unreachable!(),
        };
        let slender = |plant: &Plant| plant.height / trunk(plant);
        if kind != PlantKind::Palm {
            assert!(
                slender(sapling) > 1.5 * slender(old),
                "{name}: {} against {}",
                slender(sapling),
                slender(old)
            );
        }
        // A young plant bears nothing.
        assert_eq!(sapling.mass.fruits, 0.0, "{name}");
        assert_eq!(sapling.mass.flowers, 0.0, "{name}");
    }
    // The apple bears once it is grown.
    assert!(generate(&aged(PlantKind::Tree, 2, 7, 0.75)).mass.fruits > 0.0);
}

#[test]
fn a_file_from_before_ages_loads_and_grows_as_it_did() {
    for kind in [PlantKind::Tree, PlantKind::Conifer, PlantKind::Palm] {
        let spec = PlantSpec::preset(kind, 0, 7);
        let mut file: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
        let own = file["params"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        own.as_object_mut().unwrap().remove("growth");
        own.as_object_mut().unwrap().remove("shoots");
        let old = PlantSpec::from_json(&file.to_string()).unwrap();
        assert!(old.params.growth().unwrap().ranges.is_empty());
        assert_eq!(
            generate(&old).parts[0].mesh.positions,
            generate(&spec).parts[0].mesh.positions,
            "{}",
            kind.label()
        );
    }
    // A range that names no parameter is refused with its name.
    let mut spec = PlantSpec::preset(PlantKind::Tree, 0, 7);
    spec.params.growth_mut().unwrap().ranges[0].path = "hieght".into();
    let error = PlantSpec::from_json(&spec.to_json())
        .unwrap_err()
        .to_string();
    assert!(error.contains("hieght"), "{error}");
}

/// Bristles on a stout trunk lean down into its flared foot; one that ends inside the
/// wood used to stick out of nothing.
#[test]
fn bristles_hold_on_a_thick_trunk() {
    let mut failures = Vec::new();
    for thicker in [1.8, 2.0] {
        for seed in 1..=30 {
            let mut spec = PlantSpec::preset(PlantKind::Tree, 9, seed);
            let PlantParams::Tree(p) = &mut spec.params else {
                panic!("preset 9 is a tree")
            };
            p.trunk_radius *= thicker;
            let plant = generate(&spec);
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                let floating = floating_parts(&plant, strength, time);
                if !floating.is_empty() {
                    failures.push(format!(
                        "trunk x{thicker}, seed {seed}, wind {strength}: {floating:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A very old tree has dead limbs and withered leaves, more of both towards the top of
/// its crown, where its failing roots reach least; a mature one has neither.
#[test]
fn a_very_old_tree_dies_back_from_the_top() {
    let has = |plant: &Plant, name: &str| plant.parts.iter().any(|p| p.name == name);
    for seed in [1, 7, 23] {
        let mature = generate(&aged(PlantKind::Tree, 0, seed, 0.7));
        assert!(
            !has(&mature, "dead wood")
                && !has(&mature, "dead leaves")
                && !has(&mature, "yellowing leaves")
        );
        let old = generate(&aged(PlantKind::Tree, 0, seed, 1.0));
        assert!(has(&old, "dead wood"), "seed {seed}: no dead limb");
        let (green, yellow, brown) = (
            part(&old, "leaves"),
            part(&old, "yellowing leaves"),
            part(&old, "dead leaves"),
        );
        let withered = yellow.area() + brown.area();
        let share = withered / (withered + green.area());
        assert!(
            (0.1..0.4).contains(&share),
            "seed {seed}: {share:.2} withered"
        );
        assert!(
            mean_height(brown) > mean_height(green),
            "seed {seed}: withered leaves sit lower than green ones"
        );
        // A leaf yellows before it browns.
        let (g, y) = (
            leaf_color(&old, "leaves"),
            leaf_color(&old, "yellowing leaves"),
        );
        assert!(
            y[0] > g[0] + 0.2 && y[1] > y[2] + 0.2,
            "seed {seed}: yellowing leaves are {y:?}"
        );
        // What dies keeps its wood and loses everything green on it.
        assert!(part(&old, "dead wood").volume > 0.0);
    }
    // Old files and the presets have neither.
    for (kind, i) in [(PlantKind::Tree, 0), (PlantKind::Bush, 0)] {
        let (PlantParams::Tree(p) | PlantParams::Bush(p)) = PlantSpec::preset(kind, i, 1).params
        else {
            panic!("woody")
        };
        assert_eq!((p.dead, p.withered), (0.0, 0.0));
    }
}

/// A very old conifer has grey dead branches with no needles, low in the crown where
/// those above shade them, and rusty withered sprigs, more of them high up. A very old
/// palm has more yellowing fronds than a mature one.
#[test]
fn an_old_conifer_dies_back_and_an_old_palm_yellows() {
    let has = |plant: &Plant, name: &str| plant.parts.iter().any(|p| p.name == name);
    for (preset, name) in [(0, "Spruce"), (4, "Scots pine")] {
        for seed in [1, 7, 23] {
            let mature = generate(&aged(PlantKind::Conifer, preset, seed, 0.7));
            assert!(!has(&mature, "dead wood") && !has(&mature, "dead needles"));
            let old = generate(&aged(PlantKind::Conifer, preset, seed, 1.0));
            assert!(has(&old, "dead wood"), "{name} seed {seed}: no dead branch");
            // The Scots pine's full level gives a withered shoot's single needles the
            // yellowing and dead shades; its tufts are on the next level.
            let old = if preset == 4 {
                generate_lods(&aged(PlantKind::Conifer, preset, seed, 1.0), 2)
                    .swap_remove(1)
                    .1
            } else {
                old
            };
            let (green, rust) = (part(&old, "needles"), part(&old, "dead needles"));
            let share = rust.area() / (rust.area() + green.area());
            assert!(
                (0.03..0.4).contains(&share),
                "{name} seed {seed}: {share:.2} withered"
            );
            assert!(
                mean_height(rust) > mean_height(green),
                "{name} seed {seed}: withered needles sit lower than green ones"
            );
            assert!(
                mean_height(part(&old, "dead wood")) < mean_height(green),
                "{name} seed {seed}: dead branches sit higher than the needles"
            );
            let c = leaf_color(&old, "dead needles");
            assert!(
                c[0] > c[1] && c[1] > c[2],
                "{name}: withered needles are {c:?}"
            );
        }
    }
    let yellowing = |age: f32| {
        let plant = generate(&aged(PlantKind::Palm, 1, 1, age));
        let (green, old) = (part(&plant, "fronds"), part(&plant, "old fronds"));
        old.area() / (old.area() + green.area())
    };
    let (mature, old) = (yellowing(0.7), yellowing(1.0));
    assert!(
        old > mature * 1.8,
        "date palm: {mature:.2} yellowing at 0.7, {old:.2} at 1"
    );
    // The presets have none of it.
    let PlantParams::Conifer(p) = PlantSpec::preset(PlantKind::Conifer, 0, 1).params else {
        panic!("a conifer")
    };
    assert_eq!((p.dead, p.withered), (0.0, 0.0));
    let PlantParams::Palm(p) = PlantSpec::preset(PlantKind::Palm, 1, 1).params else {
        panic!("a palm")
    };
    assert_eq!(p.withered, 0.0);
}

/// A fir: its foliage is in the outer shell of flat sprays and not along the branches,
/// its cones stand in the top of the crown and nowhere below, its thin upper trunk and
/// its branches wear their young skin, and an old one's top is flat where a young
/// one's is a point. Without the settings it is the plain conifer again.
#[test]
fn a_fir_has_flat_sprays_upright_cones_and_a_flat_top_when_old() {
    const FIR: usize = 6;
    let reach = |mesh: &verdant_plants::meshdata::MeshData| {
        mesh.positions
            .iter()
            .map(|p| p[0].hypot(p[2]))
            .fold(0.0, f32::max)
    };
    for seed in [1, 7, 23] {
        let spec = PlantSpec::preset(PlantKind::Conifer, FIR, seed);
        let fir = generate(&spec);
        let needles = part(&fir, "needles");
        // Needles near the trunk are a small share: the wood there is bare.
        let wide = reach(needles);
        let inner = needles
            .positions
            .iter()
            .filter(|p| p[1] < fir.height * 0.5 && p[0].hypot(p[2]) < wide * 0.25)
            .count();
        let low = needles
            .positions
            .iter()
            .filter(|p| p[1] < fir.height * 0.5)
            .count();
        assert!(
            (inner as f32) < low as f32 * 0.08,
            "seed {seed}: {inner} of {low} needle corners are by the trunk"
        );
        let lowest = part(&fir, "cones")
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!(
            lowest > fir.height * 0.75,
            "seed {seed}: a cone at {lowest:.1} m of {:.1}",
            fir.height
        );
        assert!(fir.parts.iter().any(|p| p.name == "young bark"));

        // Without flat sprays the needles sit along the branches, far fewer of them.
        let mut plain = spec.clone();
        let PlantParams::Conifer(p) = &mut plain.params else {
            panic!("a conifer")
        };
        (p.fan, p.lift, p.nest, p.young_bark) = (0.0, 0.0, 0.0, 0.0);
        let plain = generate(&plain);
        assert!(part(&plain, "needles").positions.len() * 2 < needles.positions.len());
        assert!(plain.parts.iter().all(|p| p.name != "young bark"));

        // How far the needles of the top twelfth of the tree reach, against the crown.
        let top = |age: f32| {
            let plant = generate(&aged(PlantKind::Conifer, FIR, seed, age));
            let needles = part(&plant, "needles");
            let high = needles
                .positions
                .iter()
                .filter(|p| p[1] > plant.height * (11.0 / 12.0))
                .map(|p| p[0].hypot(p[2]))
                .fold(0.0, f32::max);
            high / reach(needles)
        };
        let (young, old) = (top(0.3), top(1.0));
        assert!(
            young < 0.3 && old > 0.4,
            "seed {seed}: the top reaches {young:.2} of the crown young, {old:.2} old"
        );
    }
}

/// The top of a fir before it goes flat, as on a photograph of one: the trunk ends as
/// thin as a shoot, nothing but that shoot's needles stands at its tip, the crown under
/// it is a cone about half as far out as it is deep, and a bearing tree's cones stand
/// in rows of two and three.
#[test]
fn a_fir_top_is_a_leader_over_a_cone_of_young_branches() {
    const FIR: usize = 6;
    for seed in [1, 7, 23] {
        for age in [0.1, 0.3, 0.7] {
            let fir = generate(&aged(PlantKind::Conifer, FIR, seed, age));
            let wood: Vec<[f32; 3]> = fir
                .parts
                .iter()
                .filter(|p| p.name == "bark" || p.name == "young bark")
                .flat_map(|p| p.mesh.positions.iter().copied())
                .collect();
            let tip = wood
                .iter()
                .copied()
                .max_by(|a, b| a[1].total_cmp(&b[1]))
                .expect("a trunk");
            let off = |p: &[f32; 3]| (p[0] - tip[0]).hypot(p[2] - tip[2]);
            let thick = wood
                .iter()
                .filter(|p| p[1] > tip[1] - 0.01)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                thick < 0.015,
                "seed {seed}, age {age}: the trunk's tip is {:.1} cm across",
                thick * 100.0
            );
            let needles = part(&fir, "needles");
            let leader = needles
                .positions
                .iter()
                .filter(|p| p[1] > tip[1] - 0.05)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                leader > 0.005 && leader < 0.06,
                "seed {seed}, age {age}: needles {:.1} cm from the leader's tip",
                leader * 100.0
            );
            let top = needles.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
            let out = needles
                .positions
                .iter()
                .filter(|p| p[1] > top - 2.0)
                .map(off)
                .fold(0.0, f32::max)
                / 2.0;
            assert!(
                (0.35..0.75).contains(&out),
                "seed {seed}, age {age}: 2 m down the top reaches {out:.2} of its depth"
            );
        }
        // A cone is 25 corners; one of a row has another within its own length.
        let fir = generate(&PlantSpec::preset(PlantKind::Conifer, FIR, seed));
        let cones = part(&fir, "cones");
        assert_eq!(cones.positions.len() % 25, 0);
        let feet: Vec<[f32; 3]> = cones
            .positions
            .chunks(25)
            .map(|c| {
                let low = c.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                let foot: Vec<&[f32; 3]> = c.iter().filter(|p| p[1] < low + 0.01).collect();
                let n = foot.len() as f32;
                [0, 1, 2].map(|k| foot.iter().map(|p| p[k]).sum::<f32>() / n)
            })
            .collect();
        let rowed = feet
            .iter()
            .filter(|a| {
                feet.iter().any(|b| {
                    let d = (a[0] - b[0]).hypot(a[2] - b[2]).hypot(a[1] - b[1]);
                    d > 1e-4 && d < 0.1
                })
            })
            .count();
        assert!(
            rowed * 2 > feet.len(),
            "seed {seed}: {rowed} of {} cones stand beside another",
            feet.len()
        );
    }
}

/// A fir's shoot card against a shoot photographed beside a ruler, 55 cm long as on
/// the mature tree: every needle stands apart, the band of needles is as wide and as
/// full as on the photograph, and a twig shows between the two sides. The card is
/// pale below, and weighs as one layer of needles.
#[test]
fn a_fir_shoot_card_is_close_set_pale_below_and_light() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    const ASKED: u32 = 512;
    let card = TextureSpec::Leaf {
        shape: LeafShape::Comb,
        color: [0.05, 0.15, 0.05],
        accent: [0.22, 0.36, 0.14],
        spray: 1,
    };
    let texture = render_with(&card, &Paint::default(), ASKED);
    // Drawn twice as fine as asked: a needle 1.7 mm wide is over three texels.
    assert!(texture.size == 2 * ASKED && texture.levels.len() == 5);
    let size = texture.size as usize;
    let mm = 550.0 / size as f32;
    let opaque: Vec<bool> = texture.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    // `LeafShape::weight` counts a quarter of the card as needle.
    assert!(
        (0.22..0.3).contains(&share),
        "{share:.2} of the card is needle"
    );
    // Rows that cross the leading shoot and nothing else.
    let bands: Vec<(usize, usize, usize, usize)> = opaque
        .chunks(size)
        .enumerate()
        .filter_map(|(y, row)| {
            let first = row.iter().position(|&o| o)?;
            let last = row.iter().rposition(|&o| o)?;
            let runs = row.windows(2).filter(|w| w[0] != w[1]).count();
            (last - first < size / 6 && runs > 2)
                .then(|| (y, first, last, row.iter().filter(|&&o| o).count()))
        })
        .collect();
    assert!(
        bands.len() > size / 20,
        "{} rows of leading shoot",
        bands.len()
    );
    // The band of needles is 3.4 cm wide on the photographed shoot, 3.7 at its
    // widest, and narrower at the foot and the end of a year's growth. A line along
    // the shoot crosses needle for 0.73 of its length 5 mm from the twig, 0.45 at
    // 11 mm and 0.27 to 0.49 at 14 mm.
    let width = bands.iter().map(|b| b.2 - b.1 + 1).sum::<usize>();
    let filled = bands.iter().map(|b| b.3).sum::<usize>();
    let width_cm = width as f32 / bands.len() as f32 / size as f32 * 55.0 * 0.72;
    let closed = filled as f32 / width as f32;
    assert!(
        (2.8..4.0).contains(&width_cm) && (0.4..0.7).contains(&closed),
        "the band is {width_cm:.1} cm wide, {closed:.2} of it needle"
    );
    // A line along the photographed shoot 8 mm from its twig crosses a needle every
    // 2.2 to 2.8 mm in the middle of a year's growth, light between each two. The
    // card's lines take in the foot and the end of a year's growth, where needles are
    // short and fewer reach the line: every 3.3 mm. Needles run together would be
    // one crossing in centimetres.
    let mut middles: Vec<usize> = bands.iter().map(|b| (b.1 + b.2) / 2).collect();
    middles.sort_unstable();
    let across = 550.0 * 0.72 / size as f32;
    let aside = (8.0 / across).round() as usize;
    let (mut needles, mut rows) = (0, 0);
    for pair in bands.windows(2) {
        let (y, next) = (pair[0].0, pair[1].0);
        if next != y + 1 {
            continue;
        }
        rows += 1;
        for column in [
            middles[middles.len() / 2] - aside,
            middles[middles.len() / 2] + aside,
        ] {
            needles += usize::from(!opaque[y * size + column] && opaque[next * size + column]);
        }
    }
    let pitch = 2.0 * rows as f32 * mm / needles as f32;
    assert!(
        rows > size / 8 && (2.2..4.0).contains(&pitch),
        "a needle every {pitch:.1} mm, {needles} on two lines of {rows} rows"
    );
    // The twig shows between the two sides: yellow-brown ("pale yellow-grey or
    // grey-brown" in the accounts), where every needle is green.
    let twig = texture
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] > p[1])
        .count();
    assert!(twig > opaque.len() / 500, "{twig} texels of twig");

    for shape in [
        LeafShape::Comb,
        LeafShape::Needles,
        LeafShape::Shoot,
        LeafShape::Tuft,
        LeafShape::Ovate,
    ] {
        let fir = shape == LeafShape::Comb;
        assert_eq!(shape.pale_below() > 0.0, fir, "{shape:?}");
        assert_eq!(shape.weight() < 1.0, fir, "{shape:?}");
        assert_eq!(shape.fine(), fir, "{shape:?}");
    }
}

/// A larch: its needles hang in curtains under its branches, cards that stand on
/// edge where a plain conifer's sprigs lie; its small cones stand all along the
/// crown, and its thin wood wears its young skin. Until its top goes flat it is a
/// spire: the trunk ends as thin as a shoot, with nothing but that shoot's needles
/// at its tip, over a cone of whips a quarter to two thirds as far out as it is deep.
#[test]
fn a_larch_hangs_curtains_bears_cones_all_over_and_ends_in_a_spire() {
    const LARCH: usize = 7;
    // The share of a mesh's area that stands on edge, its normal nearer level than
    // upright.
    let hung = |mesh: &verdant_plants::meshdata::MeshData| {
        let (mut on_edge, mut all) = (0.0f32, 0.0f32);
        for t in mesh.indices.chunks(3) {
            let [a, b, c] =
                [0, 1, 2].map(|k| glam::Vec3::from_array(mesh.positions[t[k] as usize]));
            let n = (b - a).cross(c - a);
            all += n.length();
            if n.y.abs() < 0.5 * n.length() {
                on_edge += n.length();
            }
        }
        on_edge / all
    };
    for seed in [1, 7, 23] {
        let spec = PlantSpec::preset(PlantKind::Conifer, LARCH, seed);
        let larch = generate(&spec);
        let share = hung(part(&larch, "needles"));
        assert!(share > 0.85, "seed {seed}: {share:.2} of the needles hang");
        let cones = part(&larch, "cones");
        let (low, high) = cones
            .positions
            .iter()
            .fold((f32::MAX, 0.0f32), |(low, high), p| {
                (low.min(p[1]), high.max(p[1]))
            });
        assert!(
            low < larch.height * 0.3 && high > larch.height * 0.75,
            "seed {seed}: cones from {low:.1} to {high:.1} m of {:.1}",
            larch.height
        );
        assert!(larch.parts.iter().any(|p| p.name == "young bark"));

        // Without limp branchlets its sprigs lie along the branches.
        let mut plain = spec.clone();
        let PlantParams::Conifer(p) = &mut plain.params else {
            panic!("a conifer")
        };
        p.weep = 0.0;
        let share = hung(part(&generate(&plain), "needles"));
        assert!(share < 0.1, "seed {seed}: {share:.2} hang without `weep`");

        for age in [0.1, 0.3, 0.7] {
            let larch = generate(&aged(PlantKind::Conifer, LARCH, seed, age));
            let wood: Vec<[f32; 3]> = larch
                .parts
                .iter()
                .filter(|p| p.name == "bark" || p.name == "young bark")
                .flat_map(|p| p.mesh.positions.iter().copied())
                .collect();
            let tip = wood
                .iter()
                .copied()
                .max_by(|a, b| a[1].total_cmp(&b[1]))
                .expect("a trunk");
            let off = |p: &[f32; 3]| (p[0] - tip[0]).hypot(p[2] - tip[2]);
            let thick = wood
                .iter()
                .filter(|p| p[1] > tip[1] - 0.01)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                thick < 0.015,
                "seed {seed}, age {age}: the trunk's tip is {:.1} cm across",
                thick * 100.0
            );
            let needles = part(&larch, "needles");
            let leader = needles
                .positions
                .iter()
                .filter(|p| p[1] > tip[1] - 0.05)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                leader > 0.005 && leader < 0.04,
                "seed {seed}, age {age}: needles {:.1} cm from the leader's tip",
                leader * 100.0
            );
            let top = needles.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
            let out = needles
                .positions
                .iter()
                .filter(|p| p[1] > top - 2.0)
                .map(off)
                .fold(0.0, f32::max)
                / 2.0;
            assert!(
                (0.2..0.8).contains(&out),
                "seed {seed}, age {age}: 2 m down the top reaches {out:.2} of its depth"
            );
        }
    }
}

/// A larch's card, 50 cm long as on the mature tree: a quarter of it is needle, as
/// `LeafShape::weight` counts; a rosette is drawn needle by needle, with light
/// between; twigs show among the needles; and the strip a tree's whips are cut from
/// holds one branchlet from the card's foot to its end.
#[test]
fn a_larch_card_is_a_light_curtain_with_a_branchlet_for_whips() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    const ASKED: u32 = 512;
    let card = TextureSpec::Leaf {
        shape: LeafShape::Rosettes,
        color: [0.56, 0.66, 0.24],
        accent: [0.72, 0.8, 0.36],
        spray: 1,
    };
    let texture = render_with(&card, &Paint::default(), ASKED);
    // Drawn twice as fine as asked: a needle 1 mm wide is two texels.
    assert!(texture.size == 2 * ASKED && texture.levels.len() == 5);
    let size = texture.size as usize;
    let opaque: Vec<bool> = texture.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    assert!(
        (0.2..0.3).contains(&share),
        "{share:.2} of the card is needle"
    );
    // A row crosses six branchlets and their side twigs, each a row of rosettes: it
    // goes from clear to needle tens of times. Needles run together would be six.
    let runs: usize = opaque
        .chunks(size)
        .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
        .sum();
    let runs = runs as f32 / size as f32;
    assert!((25.0..90.0).contains(&runs), "{runs:.0} needles to a row");
    // Twigs: straw yellow or grey-brown where every needle is green.
    let twig = texture
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] > p[1])
        .count();
    assert!(twig > opaque.len() / 400, "{twig} texels of twig");
    // The whips' strip is the card's first 0.14: it is needled in every tenth of
    // the card's length, about the branchlet at 0.07 of the width.
    let strip = (0.14 * size as f32) as usize;
    for tenth in 0..10 {
        let rows = tenth * size / 10..(tenth + 1) * size / 10;
        let (mut count, mut sum) = (0usize, 0usize);
        for y in rows {
            for x in 0..strip {
                if opaque[y * size + x] {
                    count += 1;
                    sum += x;
                }
            }
        }
        let filled = count as f32 / (strip * size / 10) as f32;
        let middle = sum as f32 / count.max(1) as f32 / size as f32;
        assert!(
            filled > 0.08 && (0.05..0.09).contains(&middle),
            "tenth {tenth} of the strip: {filled:.2} needle, about {middle:.3}"
        );
    }
}

/// A larch grows at every step from sapling to old tree: taller, wider and heavier
/// with needles. Its curtains are few large cards, so an old tree is drawn with no
/// more than a third more triangles than a mature one.
#[test]
fn a_larch_grows_at_every_age_and_an_old_one_costs_little_more() {
    const LARCH: usize = 7;
    for seed in [1, 7, 23] {
        let mut last = (0.0f32, 0.0f32, 0.0f32);
        let mut triangles = Vec::new();
        for age in [0.0, 0.1, 0.3, 0.5, 0.7, 0.85, 1.0] {
            let larch = generate(&aged(PlantKind::Conifer, LARCH, seed, age));
            let now = (larch.height, larch.radius, larch.mass.leaves);
            assert!(
                now.0 > last.0 && now.1 > last.1 && now.2 > last.2,
                "seed {seed} at {age}: {now:?} after {last:?}"
            );
            last = now;
            triangles.push(larch.triangle_count());
        }
        let (mature, most) = (triangles[4], *triangles.iter().max().expect("ages"));
        assert!(
            most * 3 < mature * 4,
            "seed {seed}: {most} triangles at most, {mature} mature"
        );
    }
}

/// A Douglas fir: flat shelves as a fir's, whose sprigs turn down at the wrist, so
/// that most of its needle cards stand nearer on edge than level; without `hang`
/// they lie level, as a fir's do. Its side branches keep sprigs further back along
/// their wood than a fir's. Its cones hang in the upper crown, and its thin wood
/// wears its young skin. Until its top rounds off it ends in a leader as thin as a
/// shoot, over a broad cone of young branches.
#[test]
fn a_douglas_fir_is_fringed_shelves_with_cones_in_its_upper_crown() {
    const DOUGLAS: usize = 8;
    // The share of a mesh's area that stands on edge, its normal nearer level than
    // upright.
    let hung = |mesh: &verdant_plants::meshdata::MeshData| {
        let (mut on_edge, mut all) = (0.0f32, 0.0f32);
        for t in mesh.indices.chunks(3) {
            let [a, b, c] =
                [0, 1, 2].map(|k| glam::Vec3::from_array(mesh.positions[t[k] as usize]));
            let n = (b - a).cross(c - a);
            all += n.length();
            if n.y.abs() < 0.5 * n.length() {
                on_edge += n.length();
            }
        }
        on_edge / all
    };
    let span = |mesh: &verdant_plants::meshdata::MeshData| {
        mesh.positions
            .iter()
            .fold((f32::MAX, 0.0f32), |(low, high), p| {
                (low.min(p[1]), high.max(p[1]))
            })
    };
    for seed in [1, 7, 23] {
        let spec = PlantSpec::preset(PlantKind::Conifer, DOUGLAS, seed);
        let tree = generate(&spec);
        let needles = part(&tree, "needles");
        let share = hung(needles);
        assert!(
            (0.5..0.8).contains(&share),
            "seed {seed}: {share:.2} of the needles hang"
        );
        let (low, high) = span(part(&tree, "cones"));
        assert!(
            low > tree.height * 0.4 && high > tree.height * 0.8,
            "seed {seed}: cones from {low:.1} to {high:.1} m of {:.1}",
            tree.height
        );
        assert!(tree.parts.iter().any(|p| p.name == "young bark"));

        // Without hanging sprigs it is a fir's tree: plates that lie level, cones on
        // any ring, and sprigs on the last of each side branch only.
        let mut plain = spec.clone();
        let PlantParams::Conifer(p) = &mut plain.params else {
            panic!("a conifer")
        };
        p.hang = 0.0;
        let plain = generate(&plain);
        let level = part(&plain, "needles");
        let share = hung(level);
        assert!(share < 0.1, "seed {seed}: {share:.2} hang without `hang`");
        let (low, _) = span(part(&plain, "cones"));
        assert!(
            low < plain.height * 0.3,
            "seed {seed}: without `hang` the lowest cone is at {low:.1} m"
        );
        assert!(
            needles.indices.len() * 10 > level.indices.len() * 12,
            "seed {seed}: {} triangles of needles, {} without `hang`",
            needles.indices.len() / 3,
            level.indices.len() / 3
        );

        for age in [0.1, 0.3, 0.7] {
            let tree = generate(&aged(PlantKind::Conifer, DOUGLAS, seed, age));
            let wood: Vec<[f32; 3]> = tree
                .parts
                .iter()
                .filter(|p| p.name == "bark" || p.name == "young bark")
                .flat_map(|p| p.mesh.positions.iter().copied())
                .collect();
            let tip = wood
                .iter()
                .copied()
                .max_by(|a, b| a[1].total_cmp(&b[1]))
                .expect("a trunk");
            let off = |p: &[f32; 3]| (p[0] - tip[0]).hypot(p[2] - tip[2]);
            let thick = wood
                .iter()
                .filter(|p| p[1] > tip[1] - 0.01)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                thick < 0.015,
                "seed {seed}, age {age}: the trunk's tip is {:.1} cm across",
                thick * 100.0
            );
            let needles = part(&tree, "needles");
            let leader = needles
                .positions
                .iter()
                .filter(|p| p[1] > tip[1] - 0.05)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                leader > 0.005 && leader < 0.04,
                "seed {seed}, age {age}: needles {:.1} cm from the leader's tip",
                leader * 100.0
            );
            // A young Douglas fir's side shoots grow up to 50 cm a year beside a
            // leader of 54 to 74: its top is a broader cone than a fir's.
            let top = needles.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
            let out = needles
                .positions
                .iter()
                .filter(|p| p[1] > top - 2.0)
                .map(off)
                .fold(0.0, f32::max)
                / 2.0;
            assert!(
                (0.5..0.95).contains(&out),
                "seed {seed}, age {age}: 2 m down the top reaches {out:.2} of its depth"
            );
        }
    }
}

/// A Douglas fir's card, 60 cm long as on the mature tree: three tenths of it are
/// needle, as `LeafShape::weight` counts; its needles are drawn one by one, with
/// light between; twigs and buds show among them; and the last year of its leading
/// shoot stands alone in the middle of the card's end, where a tree's young shoots
/// are cut from it.
#[test]
fn a_douglas_fir_card_is_soft_shoots_with_a_leading_shoot_for_the_top() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    const ASKED: u32 = 512;
    let card = TextureSpec::Leaf {
        shape: LeafShape::Brush,
        color: [0.16, 0.32, 0.1],
        accent: [0.36, 0.5, 0.2],
        spray: 1,
    };
    let texture = render_with(&card, &Paint::default(), ASKED);
    // Drawn twice as fine as asked: a needle 1.4 mm wide is over two texels.
    assert!(texture.size == 2 * ASKED && texture.levels.len() == 5);
    let size = texture.size as usize;
    let opaque: Vec<bool> = texture.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    assert!(
        (0.27..0.36).contains(&share),
        "{share:.2} of the card is needle"
    );
    // A row crosses several shoots, each a brush of needles: it goes from clear to
    // needle tens of times. Needles run together would be a handful.
    let runs: usize = opaque
        .chunks(size)
        .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
        .sum();
    let runs = runs as f32 / size as f32;
    assert!((15.0..60.0).contains(&runs), "{runs:.0} needles to a row");
    // Twigs and buds: olive yellow, grey-brown or red-brown where every needle is
    // green.
    let twig = texture
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] > p[1])
        .count();
    assert!(twig > opaque.len() / 200, "{twig} texels of twig");
    // The young shoots' strip is the card's middle 0.14 at its end: nothing else
    // is drawn in the card's last tenth.
    let (mut first, mut last, mut sum, mut count) = (size, 0, 0, 0);
    for y in 0..size / 10 {
        for x in 0..size {
            if opaque[y * size + x] {
                first = first.min(x);
                last = last.max(x);
                sum += x;
                count += 1;
            }
        }
    }
    let at = |x: usize| x as f32 / size as f32;
    let middle = sum as f32 / count.max(1) as f32 / size as f32;
    assert!(
        count > size * size / 500
            && at(first) > 0.42
            && at(last) < 0.58
            && (0.47..0.53).contains(&middle),
        "the leading shoot: {count} texels from {:.3} to {:.3}, about {middle:.3}",
        at(first),
        at(last)
    );
    assert!(LeafShape::Brush.fine());
    assert!(LeafShape::Brush.pale_below() > 0.0);
    assert!(LeafShape::Brush.weight() < 1.0);
}

/// A Douglas fir's bark: broad ridges of cork with deep furrows between, the
/// furrow walls a warmer brown than the ridge tops. Its young skin is smooth and
/// grey.
#[test]
fn corky_bark_is_ridges_over_warm_furrows_and_a_grey_young_skin() {
    use verdant_plants::texture::{BarkStyle, Paint, TextureSpec, render_with};
    let render = |youth: f32| {
        let spec = TextureSpec::Bark {
            style: BarkStyle::Corky,
            color: [0.36, 0.31, 0.27],
            seed: 5,
            youth,
        };
        render_with(&spec, &Paint::default(), 256)
    };
    let luma = |p: &[u8]| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
    let spread = |rgba: &[u8]| {
        let lumas: Vec<f32> = rgba.chunks(4).map(luma).collect();
        let mean = lumas.iter().sum::<f32>() / lumas.len() as f32;
        (lumas.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / lumas.len() as f32).sqrt() / mean
    };
    let old = render(0.0);
    let size = old.size as usize;
    let mean = old.rgba.chunks(4).map(luma).sum::<f32>() / (size * size) as f32;
    // A row round the trunk crosses about twenty furrows, each a run of dark texels:
    // ridges a hand wide on a trunk a metre through.
    let furrows: usize = old
        .rgba
        .chunks_exact(4 * size)
        .map(|row| {
            let dark: Vec<bool> = row.chunks(4).map(|p| luma(p) < 0.6 * mean).collect();
            dark.windows(2).filter(|w| !w[0] && w[1]).count()
        })
        .sum();
    let furrows = furrows as f32 / size as f32;
    assert!(
        (12.0..32.0).contains(&furrows),
        "{furrows:.1} furrows to a row"
    );
    // Cork shows in the furrow walls: texels redder than any of the bark's own grey-brown.
    let warm = old
        .rgba
        .chunks(4)
        .filter(|p| p[0] as f32 > 1.6 * p[2] as f32 && p[0] > 60)
        .count() as f32
        / (size * size) as f32;
    assert!((0.03..0.4).contains(&warm), "{warm:.3} of the bark is cork");
    // The young skin: little relief, and no cork.
    let young = render(1.0);
    assert!(
        spread(&young.rgba) < 0.6 * spread(&old.rgba),
        "young skin varies {:.3}, old bark {:.3}",
        spread(&young.rgba),
        spread(&old.rgba)
    );
    let warm = young
        .rgba
        .chunks(4)
        .filter(|p| p[0] as f32 > 1.6 * p[2] as f32 && p[0] > 60)
        .count() as f32
        / (size * size) as f32;
    assert!(warm < 0.01, "{warm:.3} of the young skin is cork");
}

/// A Douglas fir grows at every step from sapling to old tree: taller and wider.
/// It has its full weight of needles by middle age and keeps it. An old one is drawn
/// with no more triangles than a mature one, and no age with over a fifth more.
#[test]
fn a_douglas_fir_grows_at_every_age_and_an_old_one_costs_no_more() {
    const DOUGLAS: usize = 8;
    for seed in [1, 7, 23] {
        let mut last = (0.0f32, 0.0f32);
        let mut needles = Vec::new();
        let mut triangles = Vec::new();
        for age in [0.0, 0.1, 0.3, 0.5, 0.7, 0.85, 1.0] {
            let tree = generate(&aged(PlantKind::Conifer, DOUGLAS, seed, age));
            let now = (tree.height, tree.radius);
            assert!(
                now.0 > last.0 && now.1 > last.1,
                "seed {seed} at {age}: {now:?} after {last:?}"
            );
            last = now;
            needles.push(tree.mass.leaves);
            triangles.push(tree.triangle_count());
        }
        assert!(
            needles[..4].windows(2).all(|w| w[1] > w[0]),
            "seed {seed}: needles {needles:?}"
        );
        let mature = needles[4];
        assert!(
            needles[3..]
                .iter()
                .all(|&kg| kg > mature * 0.8 && kg < mature * 1.25),
            "seed {seed}: needles {needles:?}"
        );
        let (mature, old) = (triangles[4], triangles[6]);
        let most = *triangles.iter().max().expect("ages");
        assert!(
            most * 5 < mature * 6 && old * 20 < mature * 21,
            "seed {seed}: triangles {triangles:?}"
        );
    }
}

/// A common juniper: a column of foliage from the ground to a pointed top, about a
/// third as wide as it is tall. Its sprigs stand upright, so most of its needle
/// cards are on edge. The stem ends as thin as a shoot, and the leader's sprig
/// stands on it higher than any other. It bears berries of two years, green beside
/// blue-black, each 5 to 10 mm across. Stems of its own (`stems`) add wood beside
/// the main stem.
#[test]
fn a_juniper_is_a_column_of_upright_sprigs_with_berries_of_two_years() {
    const JUNIPER: usize = 9;
    use glam::Vec3;
    for seed in [1, 7, 23] {
        let spec = PlantSpec::preset(PlantKind::Conifer, JUNIPER, seed);
        let plant = generate(&spec);
        let needles = part(&plant, "needles");
        let tall = plant.height;
        // How far the needles of a slice stand from the middle of the plant.
        let reach = |from: f32, to: f32| {
            let mut out: Vec<f32> = needles
                .positions
                .iter()
                .filter(|p| p[1] >= from && p[1] < to)
                .map(|p| p[0].hypot(p[2]))
                .collect();
            out.sort_by(f32::total_cmp);
            out.get(out.len() * 95 / 100).copied().unwrap_or(0.0)
        };
        let tenths: Vec<f32> = (0..10)
            .map(|k| reach(tall * k as f32 / 10.0, tall * (k + 1) as f32 / 10.0))
            .collect();
        let widest = tenths.iter().copied().fold(0.0, f32::max);
        let ratio = 2.0 * widest / tall;
        assert!(
            (0.22..0.45).contains(&ratio),
            "seed {seed}: the column is {ratio:.2} as wide as it is tall"
        );
        // Widest below the middle, and half as wide a tenth below the top.
        let at = tenths.iter().position(|&w| w == widest).expect("a tenth");
        assert!(
            at < 5 && tenths[9] < 0.55 * widest && tenths[9] > 0.2 * widest,
            "seed {seed}: reach by tenth {tenths:.2?}"
        );
        let lowest = needles
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!(
            lowest < 0.08 * tall,
            "seed {seed}: the lowest needles are {lowest:.2} m up"
        );
        // The cards stand: their faces are nearer upright than level.
        let (mut on_edge, mut all) = (0.0f32, 0.0f32);
        for t in needles.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(needles.positions[t[k] as usize]));
            let n = (b - a).cross(c - a);
            all += n.length();
            if n.y.abs() < 0.5 * n.length() {
                on_edge += n.length();
            }
        }
        let share = on_edge / all;
        assert!(share > 0.5, "seed {seed}: {share:.2} of the cards stand");

        // Berries: two-pointed balls of eight triangles, 5 to 10 mm from point to
        // point, a quarter to two thirds of them unripe.
        let (ripe, unripe) = (part(&plant, "cones"), part(&plant, "unripe cones"));
        for berries in [ripe, unripe] {
            assert!(berries.indices.len() % 24 == 0 && berries.positions.len() % 6 == 0);
            for berry in berries.positions.chunks(6) {
                // Its six corners in whatever order: the widest pair are two ends.
                let across = berry
                    .iter()
                    .flat_map(|a| berry.iter().map(move |b| (a, b)))
                    .map(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(*b)))
                    .fold(0.0, f32::max);
                assert!(
                    (0.005..0.010).contains(&across),
                    "seed {seed}: a berry {:.1} mm across",
                    across * 1000.0
                );
            }
        }
        let green =
            unripe.positions.len() as f32 / (ripe.positions.len() + unripe.positions.len()) as f32;
        assert!(
            (0.25..0.67).contains(&green),
            "seed {seed}: {green:.2} of the berries are unripe"
        );
        assert!(plant.mass.fruits > 0.0 && plant.mass.fruits < 0.1);
        assert!(plant.parts.iter().any(|p| p.name == "young bark"));

        // Stems of its own are wood beside the main stem.
        let wood = |stems: u32| {
            let mut spec = spec.clone();
            let PlantParams::Conifer(p) = &mut spec.params else {
                panic!("a conifer")
            };
            p.stems = stems;
            generate(&spec).mass.wood
        };
        let (single, several) = (wood(0), wood(3));
        assert!(
            several > single * 1.08,
            "seed {seed}: {several:.1} kg of wood with three stems of its own, {single:.1} with none"
        );

        // The top, young and grown: the stem ends a few millimetres thick, and the
        // highest needles are the leader's, on the stem's own line.
        for age in [0.1, 0.3, 0.7] {
            let plant = generate(&aged(PlantKind::Conifer, JUNIPER, seed, age));
            let stem = part(&plant, "bark");
            let tip = stem
                .positions
                .iter()
                .copied()
                .max_by(|a, b| a[1].total_cmp(&b[1]))
                .expect("a stem");
            let off = |p: &[f32; 3]| (p[0] - tip[0]).hypot(p[2] - tip[2]);
            let thick = stem
                .positions
                .iter()
                .filter(|p| p[1] > tip[1] - 0.01)
                .map(off)
                .fold(0.0, f32::max);
            assert!(
                thick < 0.005,
                "seed {seed}, age {age}: the stem's tip is {:.1} mm across",
                thick * 2000.0
            );
            let needles = part(&plant, "needles");
            let top = needles
                .positions
                .iter()
                .copied()
                .max_by(|a, b| a[1].total_cmp(&b[1]))
                .expect("needles");
            assert!(
                top[1] > tip[1] + 0.03 && off(&top) < 0.1,
                "seed {seed}, age {age}: the highest needles are {:.2} m from the stem's line, {:.2} m over its tip",
                off(&top),
                top[1] - tip[1]
            );
            assert!(
                (plant.height - top[1]).abs() < 0.02,
                "seed {seed}, age {age}: {:.2} m tall, needles to {:.2} m",
                plant.height,
                top[1]
            );
        }
    }
}

/// A juniper's card, 20 cm long as on the grown plant: a leading shoot with side
/// shoots, needles in whorls of three round each. Its needles are drawn one by one
/// with light between; brown twig shows between the whorls; a pale band of wax
/// runs along the needles that show their upper side; and the card ends in the
/// leading shoot alone, where a small plant's sprigs are cut from it.
#[test]
fn a_juniper_card_is_whorls_of_needles_on_a_shoot_that_leads() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    const ASKED: u32 = 512;
    let card = TextureSpec::Leaf {
        shape: LeafShape::Whorls,
        color: [0.27, 0.36, 0.14],
        accent: [0.53, 0.6, 0.36],
        spray: 1,
    };
    let texture = render_with(&card, &Paint::default(), ASKED);
    let size = texture.size as usize;
    let opaque: Vec<bool> = texture.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    assert!(
        (0.2..0.34).contains(&share),
        "{share:.2} of the card is needle"
    );
    let runs: usize = opaque
        .chunks(size)
        .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
        .sum();
    let runs = runs as f32 / size as f32;
    assert!((8.0..60.0).contains(&runs), "{runs:.0} needles to a row");
    let twig = texture
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] > p[1])
        .count();
    assert!(twig > opaque.len() / 400, "{twig} texels of twig");
    // The wax band: needle texels bluer than any green of a needle's back.
    let pale = texture
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[1] >= p[0] && p[2] as f32 > 0.7 * p[1] as f32)
        .count() as f32
        / opaque.iter().filter(|&&o| o).count() as f32;
    assert!(
        (0.03..0.3).contains(&pale),
        "{pale:.2} of the needles show wax"
    );
    // The card's last tenth holds the leading shoot's tip alone, in its middle.
    let (mut first, mut last, mut sum, mut count) = (size, 0, 0, 0);
    for y in 0..size / 10 {
        for x in 0..size {
            if opaque[y * size + x] {
                first = first.min(x);
                last = last.max(x);
                sum += x;
                count += 1;
            }
        }
    }
    let at = |x: usize| x as f32 / size as f32;
    let middle = sum as f32 / count.max(1) as f32 / size as f32;
    assert!(
        count > size * size / 1000
            && at(first) > 0.3
            && at(last) < 0.7
            && (0.44..0.56).contains(&middle),
        "the leading shoot: {count} texels from {:.3} to {:.3}, about {middle:.3}",
        at(first),
        at(last)
    );
    assert!(LeafShape::Whorls.fine());
    assert!(LeafShape::Whorls.weight() < 0.5);
}

/// A juniper's bark: thin strips that run up the stem, grey-brown outside, with
/// red-brown wood where a strip has lifted or come away. Its young skin is smooth
/// and shows no fresh wood.
#[test]
fn stringy_bark_is_strips_over_red_wood_and_a_smooth_young_skin() {
    use verdant_plants::texture::{BarkStyle, Paint, TextureSpec, render_with};
    let render = |youth: f32| {
        let spec = TextureSpec::Bark {
            style: BarkStyle::Stringy,
            color: [0.34, 0.25, 0.2],
            seed: 5,
            youth,
        };
        render_with(&spec, &Paint::default(), 256)
    };
    let luma = |p: &[u8]| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
    let spread = |rgba: &[u8]| {
        let lumas: Vec<f32> = rgba.chunks(4).map(luma).collect();
        let mean = lumas.iter().sum::<f32>() / lumas.len() as f32;
        (lumas.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / lumas.len() as f32).sqrt() / mean
    };
    // How much a texel differs from the next one round the stem, against the next
    // one up it: strips run up the stem, so the bark changes faster round it.
    let grain = |rgba: &[u8], size: usize| {
        let at = |x: usize, y: usize| luma(&rgba[4 * (y * size + x)..]);
        let (mut round, mut up) = (0.0f32, 0.0f32);
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                round += (at(x + 1, y) - at(x, y)).abs();
                up += (at(x, y + 1) - at(x, y)).abs();
            }
        }
        round / up
    };
    let red = |rgba: &[u8]| {
        rgba.chunks(4)
            .filter(|p| p[0] as f32 > 1.45 * p[2] as f32 && p[0] > 50)
            .count() as f32
            / (rgba.len() / 4) as f32
    };
    let old = render(0.0);
    let size = old.size as usize;
    let lines = grain(&old.rgba, size);
    assert!(
        lines > 1.5,
        "the bark changes {lines:.2} times faster round the stem than up it"
    );
    let fresh = red(&old.rgba);
    assert!(
        (0.05..0.6).contains(&fresh),
        "{fresh:.3} of the bark is red wood"
    );
    let young = render(1.0);
    assert!(
        spread(&young.rgba) < 0.6 * spread(&old.rgba),
        "young skin varies {:.3}, old bark {:.3}",
        spread(&young.rgba),
        spread(&old.rgba)
    );
}

/// A juniper grows at every step from seedling to old plant: taller and wider. A
/// seedling is a hand high, a plant a fifth of the way to old stands to the chest,
/// and the grown column is a little under four metres. It gains needles up to its
/// full size. An old one is drawn with no more triangles than a grown one.
#[test]
fn a_juniper_grows_at_every_age_and_an_old_one_costs_no_more() {
    const JUNIPER: usize = 9;
    for seed in [1, 7, 23] {
        let mut last = (0.0f32, 0.0f32);
        let mut heights = Vec::new();
        let mut needles = Vec::new();
        let mut triangles = Vec::new();
        for age in [0.0, 0.1, 0.2, 0.3, 0.5, 0.7, 0.85, 1.0] {
            let plant = generate(&aged(PlantKind::Conifer, JUNIPER, seed, age));
            let now = (plant.height, plant.radius);
            assert!(
                now.0 > last.0 && now.1 > last.1,
                "seed {seed} at {age}: {now:?} after {last:?}"
            );
            last = now;
            heights.push(plant.height);
            needles.push(plant.mass.leaves);
            triangles.push(plant.triangle_count());
        }
        assert!(
            heights[0] < 0.25
                && (1.0..1.7).contains(&heights[2])
                && (3.5..4.5).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert!(
            needles[..6].windows(2).all(|w| w[1] > w[0]),
            "seed {seed}: needles {needles:?}"
        );
        let (mature, old) = (triangles[5], triangles[7]);
        let most = *triangles.iter().max().expect("ages");
        assert!(
            most * 20 < mature * 21 && old < mature,
            "seed {seed}: triangles {triangles:?}"
        );
    }
}

/// A hawthorn in the open: a dome on a short trunk, wider than it is tall, about
/// 5.5 m at fifty years, its leaves down near the ground. It bears haws, and its
/// thorns stand on the young wood: none on a trunk or limb that has outgrown them.
#[test]
fn a_hawthorn_is_a_dome_on_a_short_trunk_with_haws_and_thorns() {
    const HAWTHORN: usize = 9;
    for seed in [1, 7, 23] {
        let spec = PlantSpec::preset(PlantKind::Bush, HAWTHORN, seed);
        let plant = generate(&spec);
        let leaves = part(&plant, "leaves");
        let tall = plant.height;
        let mut reach: Vec<f32> = leaves.positions.iter().map(|p| p[0].hypot(p[2])).collect();
        reach.sort_by(f32::total_cmp);
        let ratio = 2.0 * reach[reach.len() * 99 / 100] / tall;
        let lowest = leaves
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!((4.5..6.5).contains(&tall), "seed {seed}: {tall:.2} m tall");
        assert!(
            (1.0..1.7).contains(&ratio),
            "seed {seed}: the crown is {ratio:.2} as wide as it is tall"
        );
        assert!(
            lowest < 0.3 * tall,
            "seed {seed}: the lowest leaves are {lowest:.2} m up"
        );
        assert!(plant.mass.fruits > 0.0 && plant.mass.fruits < 2.0);
        assert!(plant.parts.iter().any(|p| p.name == "young bark"));
        // No thorn on the trunk: none at its foot, where wood that kept its thorns
        // carries them.
        let at_foot = |plant: &Plant| {
            part(plant, "thorns")
                .positions
                .iter()
                .filter(|p| p[1] < 0.5 && p[0].hypot(p[2]) < 0.25)
                .count()
        };
        let mut keeps = spec.clone();
        let PlantParams::Bush(p) = &mut keeps.params else {
            panic!("a bush")
        };
        p.organs.thorns.shed_at = 0.0;
        let kept = generate(&keeps);
        let (shed, all) = (
            part(&plant, "thorns").triangle_count(),
            part(&kept, "thorns").triangle_count(),
        );
        assert!(
            at_foot(&plant) == 0 && at_foot(&kept) > 0,
            "seed {seed}: {} thorn corners at the trunk's foot, {} on wood that kept them",
            at_foot(&plant),
            at_foot(&kept)
        );
        assert!(
            shed > 0 && shed < all,
            "seed {seed}: {shed} thorn triangles, {all} on wood that kept them all"
        );
    }
}

/// A hawthorn's card, 28 cm long: a shoot of two years. Last year's grey wood bears
/// tufts of leaves on spurs, this year's growth, red-brown and then green, single
/// leaves. Nothing runs off the card. A leaf is cut into lobes, so a line across the
/// card crosses leaf, light and leaf again many times. A single leaf is a wedge from its
/// stalk with lobes that spread wide and open notches between them.
#[test]
fn a_hawthorn_card_is_a_shoot_of_two_years_with_cleft_leaves() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    let render = |spray: u32| {
        let card = TextureSpec::Leaf {
            shape: LeafShape::Cleft,
            color: [0.1, 0.26, 0.07],
            accent: [0.3, 0.45, 0.12],
            spray,
        };
        render_with(&card, &Paint::default(), 512)
    };
    let card = render(22);
    let size = card.size as usize;
    let opaque: Vec<bool> = card.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    let runs: usize = opaque
        .chunks(size)
        .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
        .sum();
    let runs = runs as f32 / size as f32;
    // Wood: red-brown new growth and grey old wood.
    let red = card
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] as f32 > 1.4 * p[1] as f32)
        .count();
    let grey = card
        .rgba
        .chunks(4)
        .filter(|p| {
            p[3] > 127 && p[0] > 60 && (p[0] as i32 - p[1] as i32).abs() < 14 && p[0] > p[2]
        })
        .count();
    assert!(
        (0.18..0.4).contains(&share),
        "{share:.2} of the card is leaf"
    );
    assert!(
        (2.0..12.0).contains(&runs),
        "{runs:.1} leaves and lobes to a row"
    );
    assert!(red > opaque.len() / 1600, "{red} texels of new wood");
    let cut = (0..size)
        .filter(|&i| opaque[i] || opaque[i * size] || opaque[i * size + size - 1])
        .count();
    assert_eq!(
        cut, 0,
        "texels of the card's top and sides that a leaf runs over"
    );
    assert!(grey > opaque.len() / 800, "{grey} texels of old wood");
    // A single leaf: below the middle its blade is one wedge, above it lobes.
    let leaf = render(1);
    let size = leaf.size as usize;
    let row = |y: f32| {
        let y = ((1.0 - y) * size as f32) as usize;
        let row: Vec<bool> = leaf.rgba[4 * y * size..4 * (y + 1) * size]
            .chunks(4)
            .map(|p| p[3] > 127)
            .collect();
        row.windows(2).filter(|w| !w[0] && w[1]).count()
    };
    let (low, high) = (
        row(0.2),
        (0..10)
            .map(|k| row(0.45 + 0.04 * k as f32))
            .max()
            .unwrap_or(0),
    );
    assert!(
        low <= 2 && high >= 3,
        "a leaf's rows cross {low} and {high} runs"
    );
    // The notches are open: the leaf fills less than two thirds of the box it stands in.
    let filled = leaf.rgba.chunks(4).filter(|p| p[3] > 127).count() as f32;
    let filled = filled / (size * size) as f32;
    assert!((0.3..0.62).contains(&filled), "a leaf fills {filled:.2}");
}

/// A hawthorn's blossom is off until it is asked for, and then comes as heads on domed
/// cards of four triangles, 4 to 6 cm across, on the shoots in the light: most of
/// them in the upper, outer crown. A sapling bears none, and the leaves and the wood
/// stay where they were but for the weight of the blossom.
#[test]
fn a_hawthorn_blossoms_when_asked_to() {
    const HAWTHORN: usize = 9;
    let blossoming = |seed: u32, age: f32| {
        let mut spec = aged(PlantKind::Bush, HAWTHORN, seed, age);
        let PlantParams::Bush(p) = &mut spec.params else {
            panic!("a bush")
        };
        assert!(!p.flowers);
        p.flowers = true;
        p.fruits = false;
        spec
    };
    for seed in seeds() {
        let plain = generate(&PlantSpec::preset(PlantKind::Bush, HAWTHORN, seed));
        assert_eq!(plain.mass.flowers, 0.0);
        let plant = generate(&blossoming(seed, 0.7));
        let flowers = part(&plant, "flowers");
        let heads = flowers.triangle_count() / 4;
        assert_eq!(flowers.positions.len(), heads * 5);
        assert!(
            (8_000..22_000).contains(&heads),
            "seed {seed}: {heads} flower heads"
        );
        for head in flowers.positions.chunks(5) {
            // Corner to corner, whatever order the corners are in.
            let across = (0..25)
                .map(|k| sub(head[k / 5], head[k % 5]))
                .map(|d| dot(d, d).sqrt())
                .fold(0.0, f32::max);
            let wide = across / 2f32.sqrt();
            assert!((0.035..0.065).contains(&wide), "a head {wide:.3} m across");
        }
        // Blossom stands higher than leaf on the whole.
        let leaves = mean_height(part(&plant, "leaves"));
        assert!(
            mean_height(flowers) > leaves + 0.1,
            "seed {seed}: blossom at {:.2} m, leaves at {leaves:.2}",
            mean_height(flowers)
        );
        assert_eq!(
            part(&plant, "leaves").triangle_count(),
            part(&plain, "leaves").triangle_count(),
        );
        let sapling = generate(&blossoming(seed, 0.0));
        assert!(sapling.mass.flowers < 0.001, "{}", sapling.mass.flowers);
        // In still air and in a storm, near and far, every head stays on its shoot.
        let levels = Lod::levels(lod_count());
        for (level, lod) in levels.iter().enumerate() {
            let plant = plant.at_lod(lod);
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                let floating = floating_parts(&plant, strength, time);
                assert!(
                    floating.is_empty(),
                    "seed {seed}, level {level}, wind {strength} at {time} s: {floating:?}"
                );
            }
        }
    }
}

/// A hawthorn's bark: small scales taller than wide over sinews, grey-brown, with
/// orange-brown bark where a scale has fallen and in the cracks. Its young skin is
/// smooth.
#[test]
fn sinewy_bark_is_scales_over_orange_bark_and_a_smooth_young_skin() {
    use verdant_plants::texture::{BarkStyle, Paint, TextureSpec, render_with};
    let render = |youth: f32| {
        let spec = TextureSpec::Bark {
            style: BarkStyle::Sinewy,
            color: [0.5, 0.46, 0.4],
            seed: 5,
            youth,
        };
        render_with(&spec, &Paint::default(), 256)
    };
    let luma = |p: &[u8]| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11;
    let spread = |rgba: &[u8]| {
        let lumas: Vec<f32> = rgba.chunks(4).map(luma).collect();
        let mean = lumas.iter().sum::<f32>() / lumas.len() as f32;
        (lumas.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / lumas.len() as f32).sqrt() / mean
    };
    // Scales taller than wide: the bark changes faster round the stem than up it.
    let grain = |rgba: &[u8], size: usize| {
        let at = |x: usize, y: usize| luma(&rgba[4 * (y * size + x)..]);
        let (mut round, mut up) = (0.0f32, 0.0f32);
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                round += (at(x + 1, y) - at(x, y)).abs();
                up += (at(x, y + 1) - at(x, y)).abs();
            }
        }
        round / up
    };
    let orange = |rgba: &[u8]| {
        rgba.chunks(4)
            .filter(|p| p[0] as f32 > 1.6 * p[2] as f32 && p[0] > 60)
            .count() as f32
            / (rgba.len() / 4) as f32
    };
    let old = render(0.0);
    let size = old.size as usize;
    let lines = grain(&old.rgba, size);
    let fresh = orange(&old.rgba);
    let young = render(1.0);
    assert!(
        lines > 1.1,
        "the bark changes {lines:.2} times faster round the stem than up it"
    );
    assert!(
        (0.05..0.5).contains(&fresh),
        "{fresh:.3} of the bark is orange-brown"
    );
    assert!(
        spread(&young.rgba) < 0.6 * spread(&old.rgba),
        "young skin varies {:.3}, old bark {:.3}",
        spread(&young.rgba),
        spread(&old.rgba)
    );
}

/// A hawthorn grows at every step from sapling to old tree: taller and wider. A
/// sapling of three years is knee high, one of about ten years twice a person's
/// height, and the grown tree about 5.5 m. An old one is drawn with no more than a
/// tenth more triangles than a grown one.
#[test]
fn a_hawthorn_grows_at_every_age_and_an_old_one_costs_no_more() {
    const HAWTHORN: usize = 9;
    for seed in [1, 7, 23] {
        let mut last = (0.0f32, 0.0f32);
        let mut heights = Vec::new();
        let mut triangles = Vec::new();
        for age in [0.0, 0.1, 0.2, 0.3, 0.5, 0.7, 0.85, 1.0] {
            let plant = generate(&aged(PlantKind::Bush, HAWTHORN, seed, age));
            let now = (plant.height, plant.radius);
            assert!(
                now.0 > last.0 && now.1 > last.1,
                "seed {seed} at {age}: {now:?} after {last:?}"
            );
            last = now;
            heights.push(plant.height);
            triangles.push(plant.triangle_count());
        }
        assert!(
            (0.4..1.0).contains(&heights[0])
                && (2.0..3.2).contains(&heights[2])
                && (4.5..6.5).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        let mature = triangles[5];
        let most = *triangles[5..].iter().max().expect("ages");
        assert!(
            most * 10 < mature * 11,
            "seed {seed}: triangles {triangles:?}"
        );
    }
}

/// The dog rose among the bush presets.
const DOG_ROSE: usize = 11;

/// A dog rose as its preset stands, changed by `change`.
fn dog_rose(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, DOG_ROSE, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// A dog rose is a mound of canes that rise and then bend over: 2 to 3 m tall, wider
/// than it is tall, leafy to the ground (the empty corner of a card may dip into it).
/// Canes that do not arch stand much higher.
#[test]
fn a_dog_rose_is_a_mound_of_arching_canes() {
    for seed in [1, 7, 23] {
        let plant = dog_rose(seed, |_| ());
        let straight = dog_rose(seed, |p| p.arch = 0.0);
        let tall = plant.height;
        let leaves = &part(&plant, "leaves").positions;
        let mut reach: Vec<f32> = leaves.iter().map(|p| p[0].hypot(p[2])).collect();
        reach.sort_by(f32::total_cmp);
        let ratio = 2.0 * reach[reach.len() * 99 / 100] / tall;
        let lowest = leaves.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((2.0..3.2).contains(&tall), "seed {seed}: {tall:.2} m tall");
        assert!(
            (1.4..2.6).contains(&ratio),
            "seed {seed}: the mound is {ratio:.2} as wide as it is tall"
        );
        assert!(
            (-0.1..0.35).contains(&lowest),
            "seed {seed}: the lowest leaves are {lowest:.2} m up"
        );
        assert!(
            straight.height > 1.1 * tall,
            "seed {seed}: {:.2} m with straight canes, {tall:.2} m with arching ones",
            straight.height
        );
    }
}

/// A dog rose's card is a leafy shoot: pinnate leaves with leaflets that stand clear of
/// one another, so that a row crosses leaf and light many times. Nothing runs off its
/// top and sides, and red prickles stand on the shoot.
#[test]
fn a_dog_rose_card_is_a_shoot_of_pinnate_leaves() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    let card = TextureSpec::Leaf {
        shape: LeafShape::Pinnate,
        color: [0.13, 0.31, 0.08],
        accent: [0.32, 0.48, 0.14],
        spray: 7,
    };
    let card = render_with(&card, &Paint::default(), 512);
    let size = card.size as usize;
    let opaque: Vec<bool> = card.rgba.chunks(4).map(|p| p[3] > 127).collect();
    let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
    let most = opaque
        .chunks(size)
        .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
        .max()
        .unwrap_or(0);
    let red = card
        .rgba
        .chunks(4)
        .filter(|p| p[3] > 127 && p[0] as f32 > 1.5 * p[1] as f32)
        .count();
    let cut = (0..size)
        .filter(|&i| opaque[i] || opaque[i * size] || opaque[i * size + size - 1])
        .count();
    assert!(
        (0.12..0.35).contains(&share),
        "{share:.2} of the card is leaf"
    );
    assert!(most >= 5, "a row crosses {most} leaflets at most");
    assert!(red > 20, "{red} texels of prickle");
    assert_eq!(cut, 0, "texels of the card's edge that a leaf runs over");
}

/// A dog rose's blossoms are single cups on four triangles, 3.5 to 6 cm across, and
/// stay on their shoots in a storm, near and far. Their picture is five petals, notched
/// at the end, round a yellow heart.
#[test]
fn a_dog_rose_blossoms_with_five_notched_petals() {
    use verdant_plants::texture::{Paint, TextureSpec, render_with};
    for seed in seeds() {
        let plant = dog_rose(seed, |_| ());
        let flowers = part(&plant, "flowers");
        let blossoms = flowers.triangle_count() / 4;
        assert_eq!(flowers.positions.len(), blossoms * 5);
        assert!(
            (300..3_000).contains(&blossoms),
            "seed {seed}: {blossoms} blossoms"
        );
        for cup in flowers.positions.chunks(5) {
            let across = (0..25)
                .map(|k| sub(cup[k / 5], cup[k % 5]))
                .map(|d| dot(d, d).sqrt())
                .fold(0.0, f32::max);
            let wide = across / 2f32.sqrt();
            assert!((0.03..0.06).contains(&wide), "a blossom {wide:.3} m across");
        }
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            let plant = plant.at_lod(lod);
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7), (2.5, 4.3)] {
                let floating = floating_parts(&plant, strength, time);
                assert!(
                    floating.is_empty(),
                    "seed {seed}, level {level}, wind {strength} at {time} s: {floating:?}"
                );
            }
        }
    }
    let picture = |notch: f32| {
        let blossom = TextureSpec::Blossom {
            color: [0.95, 0.66, 0.76],
            centre: [0.85, 0.52, 0.08],
            petals: 5,
            florets: 1,
            notch,
            blush: 0.0,
        };
        render_with(&blossom, &Paint::default(), 512)
    };
    // How far out the petals reach, all round.
    let rim = |notch: f32| -> Vec<f32> {
        let card = picture(notch);
        let size = card.size as f32;
        (0..360)
            .map(|k| {
                let (sin, cos) = (k as f32).to_radians().sin_cos();
                (0..250)
                    .map(|r| r as f32 / 500.0)
                    .filter(|r| {
                        let at = |v: f32| ((0.5 + v * r) * size) as usize;
                        card.rgba[4 * (at(sin) * card.size as usize + at(cos)) + 3] > 127
                    })
                    .fold(0.0, f32::max)
            })
            .collect()
    };
    let (whole, notched) = (rim(0.01), rim(1.0));
    let deeper = |k: usize| whole[k] - notched[k] > 0.05;
    let notches = (0..360)
        .filter(|&k| deeper(k) && !deeper((k + 359) % 360))
        .count();
    assert_eq!(notches, 5, "notches round the blossom");
    let card = picture(0.6);
    let size = card.size as usize;
    let texel = |x: f32, y: f32| {
        let i = 4 * ((y * size as f32) as usize * size + (x * size as f32) as usize);
        [card.rgba[i], card.rgba[i + 1], card.rgba[i + 2]].map(f32::from)
    };
    let mean = |r: f32| {
        (0..90).fold([0.0; 3], |sum: [f32; 3], k| {
            let (sin, cos) = (k as f32 * 4.0).to_radians().sin_cos();
            let c = texel(0.5 + r * cos, 0.5 + r * sin);
            [0, 1, 2].map(|i| sum[i] + c[i] / 90.0)
        })
    };
    let (heart, petal) = (mean(0.07), mean(0.33));
    assert!(heart[2] < 0.8 * heart[1], "a yellow heart: {heart:?}");
    assert!(petal[1] < petal[2], "pink petals: {petal:?}");
}

/// With its fruits on, a dog rose bears hips longer than they are wide. Its prickles
/// hook back towards the foot of the cane, so they hang lower than straight ones, and
/// their feet are no wider on thick canes than on thin.
#[test]
fn a_dog_rose_has_long_hips_and_hooked_prickles() {
    for seed in [1, 7, 23] {
        let fruiting = |length: f32| {
            dog_rose(seed, |p| {
                (p.flowers, p.fruits, p.fruit_length) = (false, true, length);
            })
        };
        let (hips, round) = (fruiting(1.6), fruiting(0.8));
        assert_eq!(hips.mass.flowers, 0.0);
        for lod in Lod::levels(lod_count()) {
            let plant = hips.at_lod(&lod);
            for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                let floating = floating_parts(&plant, strength, time);
                assert!(floating.is_empty(), "seed {seed}: {floating:?}");
            }
        }
        let ratio = hips.mass.fruits / round.mass.fruits;
        assert!((1.9..2.1).contains(&ratio), "seed {seed}: {ratio:.2}");
        let plant = dog_rose(seed, |_| ());
        let straight = dog_rose(seed, |p| p.organs.thorns.hook = 0.01);
        // The lowest point of the prickles on the lower canes, which stand upright.
        let low = |plant: &Plant| {
            let heights = part(plant, "thorns").positions.iter().map(|p| p[1]);
            let (sum, n) = heights
                .filter(|&y| y < 0.8)
                .fold((0.0, 0), |(sum, n), y| (sum + y, n + 1));
            assert!(n > 0, "seed {seed}: no prickles low on the canes");
            sum / n as f32
        };
        assert!(low(&plant) < low(&straight), "seed {seed}");
        // Each prickle is one connected run of triangles, 15 mm across at most.
        let thorns = part(&plant, "thorns");
        for t in thorns.indices.chunks(3) {
            let at = |k: usize| thorns.positions[t[k] as usize];
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let d = sub(at(a), at(b));
                let long = dot(d, d).sqrt();
                assert!(long < 0.015, "seed {seed}: a prickle's edge of {long:.3} m");
            }
        }
    }
}

/// A dog rose grows at every step: a sapling is knee high, at 0.3 it is nearly as tall
/// as it gets, and from then on it mostly spreads. It flowers from its first years on.
#[test]
fn a_dog_rose_shoots_up_and_then_spreads() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.1, 0.2, 0.3, 0.5, 0.7, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, DOG_ROSE, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        let widths: Vec<f32> = grown.iter().map(|p| p.radius).collect();
        assert!(
            (0.4..1.0).contains(&heights[0]) && heights[3] > 0.7 * heights[5],
            "seed {seed}: heights {heights:.2?}"
        );
        assert!(
            widths.windows(2).all(|w| w[1] > 0.97 * w[0]) && widths[6] > 1.3 * widths[3],
            "seed {seed}: widths {widths:.2?}"
        );
        assert_eq!(
            grown[0].mass.flowers, 0.0,
            "seed {seed}: a sapling in flower"
        );
        assert!(grown[3].mass.flowers > 0.0, "seed {seed}: no flower at 0.3");
        let (mature, old) = (grown[5].triangle_count(), grown[6].triangle_count());
        assert!(
            old * 10 < mature * 13,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The box among the bush presets.
const BOX: usize = 14;

/// A box as its preset stands, changed by `change`.
fn box_shrub(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, BOX, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// A box is a dense dome of about 2 m, wider than it is tall, in leaf from the ground to
/// the top. Its shoots stand up: with `leaf_rise` the cards reach higher over their feet.
#[test]
fn a_box_is_a_dome_in_leaf_to_the_ground() {
    for seed in [1, 7, 23] {
        let plant = box_shrub(seed, |_| ());
        let tall = plant.height;
        let leaves = &part(&plant, "leaves").positions;
        let mut reach: Vec<f32> = leaves.iter().map(|p| p[0].hypot(p[2])).collect();
        reach.sort_by(f32::total_cmp);
        let ratio = 2.0 * reach[reach.len() * 95 / 100] / tall;
        assert!((1.8..2.6).contains(&tall), "seed {seed}: {tall:.2} m tall");
        assert!(
            (0.9..1.6).contains(&ratio),
            "seed {seed}: {ratio:.2} as wide as it is tall"
        );
        for k in 0..5 {
            let band = (k as f32 * 0.2 * tall, (k + 1) as f32 * 0.2 * tall);
            let n = leaves
                .iter()
                .filter(|p| (band.0..band.1).contains(&p[1]))
                .count();
            assert!(
                n * 50 > leaves.len(),
                "seed {seed}: {n} of {} leaf corners in fifth {k} of its height",
                leaves.len()
            );
        }
        // How far the blades face the sky, 1 for a card that lies flat.
        let flat = |plant: &Plant| {
            let normals = &part(plant, "leaves").normals;
            normals.iter().map(|n| n[1].abs()).sum::<f32>() / normals.len() as f32
        };
        let (stands, lies) = (flat(&plant), flat(&box_shrub(seed, |p| p.leaf_rise = 0.0)));
        assert!(
            stands < 0.8 * lies,
            "seed {seed}: {stands:.2} and {lies:.2}"
        );
    }
}

/// A box's card is the end of a branch with leaves in pairs: many small leaves, whole
/// at the edge of the card, the youngest at the tips paler than the rest. More leaves to
/// a card make them smaller on it.
#[test]
fn a_box_card_is_a_branch_of_paired_leaves() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    let shares = [10, 130].map(|spray| {
        let card = TextureSpec::Leaf {
            shape: LeafShape::Paired,
            color: [0.1, 0.22, 0.04],
            accent: [0.32, 0.46, 0.12],
            spray,
        };
        let card = render_with(&card, &Paint::default(), 512);
        let size = card.size as usize;
        let opaque: Vec<bool> = card.rgba.chunks(4).map(|p| p[3] > 127).collect();
        let cut = (0..size)
            .filter(|&i| opaque[i] || opaque[i * size] || opaque[i * size + size - 1])
            .count();
        assert_eq!(
            cut, 0,
            "{spray}: texels of the card's edge that a leaf runs over"
        );
        // The mean length of a run of leaf along a row.
        let (runs, on) = opaque.chunks(size).fold((0, 0), |(runs, on), row| {
            (
                runs + row.windows(2).filter(|w| !w[0] && w[1]).count(),
                on + row.iter().filter(|&&o| o).count(),
            )
        });
        assert!(runs > size, "{spray}: {runs} runs of leaf in {size} rows");
        on as f32 / opaque.len() as f32
    });
    assert!(
        shares.iter().all(|s| (0.15..0.6).contains(s)),
        "{shares:.2?} of the cards is leaf"
    );
    assert!(shares[1] > shares[0], "{shares:.2?}");
}

/// A box stands in summer with neither flower nor fruit. Switched on, its flower heads
/// are 5 to 15 mm across and its capsules stay on, near and far, in a storm.
#[test]
fn a_box_flowers_and_fruits_in_its_axils() {
    for seed in seeds() {
        let plain = box_shrub(seed, |_| ());
        assert_eq!((plain.mass.flowers, plain.mass.fruits), (0.0, 0.0));
        let bloom = box_shrub(seed, |p| p.flowers = true);
        let berry = box_shrub(seed, |p| p.fruits = true);
        assert!(bloom.mass.flowers > 0.0 && berry.mass.fruits > 0.0);
        let heads = part(&bloom, "flowers");
        for t in heads.indices.chunks(3) {
            let at = |k: usize| heads.positions[t[k] as usize];
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let d = sub(at(a), at(b));
                let long = dot(d, d).sqrt();
                assert!(
                    long < 0.022,
                    "seed {seed}: a flower head's edge of {long:.3} m"
                );
            }
        }
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [bloom.at_lod(lod), berry.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A box grows slowly and never stops: about 0.9 m at 10 years (0.2), 2.2 m at 25 (0.7)
/// and 3.7 m at 50 (1.0). An old one has few more triangles than a grown one.
#[test]
fn a_box_grows_slowly_for_fifty_years() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.2, 0.45, 0.7, 0.85, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, BOX, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > 1.1 * w[0]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert!(
            (0.15..0.4).contains(&heights[0])
                && (0.6..1.2).contains(&heights[1])
                && (3.0..4.4).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        let (mature, old) = (grown[3].triangle_count(), grown[5].triangle_count());
        assert!(
            old * 10 < mature * 14,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The holly among the bush presets.
const HOLLY: usize = 15;

/// A holly as its preset stands, changed by `change`.
fn holly(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, HOLLY, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// A holly in the open is a cone in leaf to the ground that runs out to a narrow leader:
/// its top tenth is less than a third as wide as its lower half. `crown_taper` over 1
/// makes the point.
#[test]
fn a_holly_is_a_cone_with_a_narrow_top() {
    for seed in [1, 7, 23] {
        // The leaves between two shares of the height: how far the widest of them reach.
        let reach = |plant: &Plant, from: f32, to: f32| {
            let leaves = &part(plant, "leaves").positions;
            let mut reach: Vec<f32> = leaves
                .iter()
                .filter(|p| (from..to).contains(&(p[1] / plant.height)))
                .map(|p| p[0].hypot(p[2]))
                .collect();
            assert!(
                reach.len() > 40,
                "seed {seed}: {} leaf corners from {from} to {to}",
                reach.len()
            );
            reach.sort_by(f32::total_cmp);
            reach[reach.len() * 9 / 10]
        };
        let plant = holly(seed, |_| ());
        assert!(
            (4.2..5.2).contains(&plant.height),
            "seed {seed}: {:.2} m tall",
            plant.height
        );
        let widths = [(0.0, 0.1), (0.1, 0.5), (0.5, 0.8), (0.92, 1.01)]
            .map(|(from, to)| reach(&plant, from, to));
        assert!(
            widths[0] > 0.6 * widths[1]
                && widths[2] < 0.85 * widths[1]
                && widths[3] < 0.33 * widths[1],
            "seed {seed}: {widths:.2?}"
        );
        let blunt = reach(&holly(seed, |p| p.crown_taper = 1.0), 0.92, 1.01);
        assert!(
            widths[3] < 0.85 * blunt,
            "seed {seed}: {:.2} and {blunt:.2}",
            widths[3]
        );
    }
}

/// A holly's card is a leafy branch that fills its card without a leaf cut off at the
/// edge, from a young shoot of two leaves to a branch of ninety.
#[test]
fn a_holly_card_is_a_branch_of_spiny_leaves() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    for spray in [2, 6, 18, 40, 90] {
        let card = TextureSpec::Leaf {
            shape: LeafShape::Spined,
            color: [0.13, 0.26, 0.03],
            accent: [0.28, 0.42, 0.11],
            spray,
        };
        let card = render_with(&card, &Paint::default(), 512);
        let size = card.size as usize;
        let opaque: Vec<bool> = card.rgba.chunks(4).map(|p| p[3] > 127).collect();
        let cut = (0..size)
            .filter(|&i| opaque[i] || opaque[i * size] || opaque[i * size + size - 1])
            .count();
        assert_eq!(
            cut, 0,
            "{spray}: texels of the card's edge that a leaf runs over"
        );
        let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
        assert!((0.12..0.75).contains(&share), "{spray}: {share:.2} is leaf");
    }
}

/// A holly stands in December with red berries in clusters of 2 to 5 cm along its shoots,
/// each cluster one card. Its white flowers come when they are switched on. Both stay on,
/// near and far, in a storm.
#[test]
fn a_holly_bears_berries_or_flowers() {
    for seed in seeds() {
        let berry = holly(seed, |_| ());
        assert!(berry.mass.fruits > 0.0 && berry.mass.flowers == 0.0);
        let bloom = holly(seed, |p| (p.flowers, p.fruits) = (true, false));
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.fruits == 0.0);
        let bare = holly(seed, |p| p.fruits = false);
        assert_eq!(
            part(&berry, "leaves").positions.len(),
            part(&bare, "leaves").positions.len(),
            "seed {seed}: berries changed the leaves"
        );
        for (plant, name, longest) in [(&berry, "fruits", 0.07), (&bloom, "flowers", 0.04)] {
            let mesh = part(plant, name);
            for t in mesh.indices.chunks(3) {
                let at = |k: usize| mesh.positions[t[k] as usize];
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let d = sub(at(a), at(b));
                    let long = dot(d, d).sqrt();
                    assert!(
                        long < longest,
                        "seed {seed}: an edge of {long:.3} m among the {name}"
                    );
                }
            }
        }
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [berry.at_lod(lod), bloom.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A holly is knee high as a young plant, some 5 m at 30 years (0.7) and 7 to 10 m when
/// old (1.0). Its first berries come after years without any, and an old one has at most
/// half as many triangles again as a grown one.
#[test]
fn a_holly_grows_from_a_seedling_to_a_tree() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.2, 0.45, 0.7, 0.85, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, HOLLY, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > 1.1 * w[0]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert!(
            (0.3..0.7).contains(&heights[0])
                && (1.4..2.4).contains(&heights[1])
                && (7.0..10.0).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert_eq!(
            grown[0].mass.fruits, 0.0,
            "seed {seed}: a seedling's berries"
        );
        assert!(grown[3].mass.fruits > 10.0 * grown[1].mass.fruits);
        let (mature, old) = (grown[3].triangle_count(), grown[5].triangle_count());
        assert!(
            old * 10 < mature * 15,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// A tree never stops growing: past maturity it is taller at every step, thicker in the
/// trunk and far heavier.
#[test]
fn an_old_tree_grows_on() {
    for seed in [1, 7, 23] {
        let mut last: Option<(f32, usize, f32)> = None;
        for age in [0.7, 0.8, 0.9, 1.0] {
            let spec = aged(PlantKind::Tree, 0, seed, age);
            let PlantParams::Tree(p) = spec.params.aged(seed).into_owned() else {
                panic!("a tree")
            };
            let plant = generate(&spec);
            let now = (plant.height, plant.triangle_count(), p.trunk_radius);
            if let Some(before) = last {
                assert!(
                    now.0 > before.0 && now.2 > before.2,
                    "seed {seed} at {age}: {now:?} after {before:?}"
                );
            }
            last = Some(now);
        }
        let (young, old) = (
            generate(&aged(PlantKind::Tree, 0, seed, 0.7)),
            generate(&aged(PlantKind::Tree, 0, seed, 1.0)),
        );
        assert!(old.height > young.height * 1.25, "seed {seed}");
        assert!(
            old.mass.total() > young.mass.total() * 4.0,
            "seed {seed}: {} kg after {}",
            old.mass.total(),
            young.mass.total()
        );
    }
}

/// A new order of branches comes out over a stretch of years, not in one step: its
/// shoots start one after another, and the branches they leave keep their leaves and
/// hand them over as the shoots lengthen. Before that the order appeared as a crowd of
/// stubs: between ages 0.44 and 0.45 a linden's leaves went from 85 kg to 131 kg and
/// its triangles from 74,000 to 180,000. A clipped hedge does the same, its shoots cut.
#[test]
fn a_new_order_of_branches_comes_out_gradually() {
    an_order_comes_out_gradually(&[
        (PlantKind::Tree, "beech", 0.4, 0.99, 1.5),
        (PlantKind::Tree, "linden", 0.4, 0.99, 1.5),
        (PlantKind::Bush, "hornbeam hedge", 0.28, 0.99, 1.5),
        // The oak from the first twigs of its last order to its own age: with a branch
        // fewer from 0.505 on it lost a third of its leaves there.
        (PlantKind::Tree, "oak", 0.4, 0.95, 1.5),
        (PlantKind::Tree, "oak", 0.5, 0.95, 1.5),
        (PlantKind::Tree, "oak", 0.6, 0.95, 1.5),
    ]);
}

/// The same for the trees with single leaves on stalks. They may lose a little leaf on
/// the way: a tree has fewer limbs as it ages, and the ash and the black locust lose
/// one just as the order begins. Before, the ash of seed 7 went from 54 kg to 36 and
/// then to 66 over ages 0.50 to 0.52.
#[test]
fn a_new_order_of_single_leaves_comes_out_gradually() {
    an_order_comes_out_gradually(&[
        (PlantKind::Tree, "ash", 0.45, 0.9, 1.5),
        (PlantKind::Tree, "rowan", 0.4, 0.9, 1.5),
        (PlantKind::Tree, "black locust", 0.45, 0.75, 1.8),
        (PlantKind::Tree, "horse chestnut", 0.4, 0.9, 1.5),
    ]);
}

/// Each case is a plant, the age to start from, and the least leaf and the most
/// triangles it may have after a step of 0.01, as shares of what it had.
fn an_order_comes_out_gradually(cases: &[(PlantKind, &str, f32, f32, f32)]) {
    for &(kind, word, from, least, most) in cases {
        let preset = kind
            .presets()
            .iter()
            .position(|name| name.to_lowercase().contains(word))
            .unwrap_or_else(|| panic!("no {word} among the {} presets", kind.label()));
        for seed in [1, 7] {
            let mut last: Option<(f32, usize)> = None;
            for step in 0..=12 {
                let age = from + 0.01 * step as f32;
                let plant = generate(&aged(kind, preset, seed, age));
                let now = (plant.mass.leaves, plant.triangle_count());
                if let Some(before) = last {
                    assert!(
                        now.0 > before.0 * least && now.0 < before.0 * 1.3,
                        "{word}, seed {seed} at {age}: {} kg of leaf after {} kg",
                        now.0,
                        before.0
                    );
                    assert!(
                        (now.1 as f32) < before.1 as f32 * most,
                        "{word}, seed {seed} at {age}: {} triangles after {}",
                        now.1,
                        before.1
                    );
                }
                last = Some(now);
            }
        }
    }
}

/// The plants the remains tests cut down: an oak, a weeping willow, a tree with organs,
/// a bush, a spruce, a Scots pine, a palm and a recipe plant.
fn remains_cases() -> Vec<(PlantKind, usize)> {
    let named = |kind: PlantKind, word: &str| {
        let i = kind
            .presets()
            .iter()
            .position(|name| name.to_lowercase().contains(word))
            .unwrap_or_else(|| panic!("no {word} among the {} presets", kind.label()));
        (kind, i)
    };
    vec![
        named(PlantKind::Tree, "oak"),
        named(PlantKind::Tree, "willow"),
        named(PlantKind::Tree, "lantern"),
        named(PlantKind::Bush, "berry"),
        named(PlantKind::Conifer, "spruce"),
        named(PlantKind::Conifer, "scots"),
        named(PlantKind::Palm, "coconut"),
        (PlantKind::Recipe, 0),
    ]
}

fn cut_down(kind: PlantKind, preset: usize, seed: u32, remains: Remains) -> PlantSpec {
    weathered(kind, preset, seed, remains, Face::Sawn, 0.0)
}

/// The remains of a preset, parted as `face` says, `years` ago.
fn weathered(
    kind: PlantKind,
    preset: usize,
    seed: u32,
    remains: Remains,
    face: Face,
    years: f32,
) -> PlantSpec {
    let mut spec = PlantSpec::preset(kind, preset, seed);
    let wood = match &mut spec.params {
        PlantParams::Tree(p) | PlantParams::Bush(p) => &mut p.wood,
        PlantParams::Conifer(p) => &mut p.wood,
        PlantParams::Palm(p) => &mut p.wood,
        PlantParams::Recipe(p) => &mut p.wood,
        _ => panic!("{} has no wood", kind.label()),
    };
    wood.remains = remains;
    wood.face = face;
    wood.years = years;
    spec
}

fn bounds(plant: &Plant) -> (V3, V3) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for part in &plant.parts {
        for p in &part.mesh.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    (lo, hi)
}

/// A stump, a felled tree and a fallen trunk hold together and stand or lie still on
/// the ground at every level, and every level lies where the full plant does.
#[test]
fn remains_hold_together_at_every_level() {
    let mut failures = Vec::new();
    let count = lod_count().clamp(2, 6);
    for (kind, preset) in remains_cases() {
        for seed in seeds() {
            let standing = generate(&PlantSpec::preset(kind, preset, seed));
            let (slo, _) = bounds(&standing);
            for (remains, face, years) in [Remains::Stump, Remains::Felled, Remains::Fallen]
                .into_iter()
                .flat_map(|r| {
                    [
                        (r, Face::Sawn, 0.0),
                        (r, Face::Broken, 0.5),
                        (r, Face::Broken, 3.0),
                        (r, Face::Sawn, 12.0),
                    ]
                })
            {
                let spec = weathered(kind, preset, seed, remains, face, years);
                let name = format!(
                    "{} / {} / seed {seed} / {} / {} / {years} years",
                    kind.label(),
                    kind.presets()[preset],
                    remains.label(),
                    face.label()
                );
                let lods = generate_lods(&spec, count);
                let full = &lods[0].1;
                let (lo, hi) = bounds(full);
                let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
                if full.triangle_count() == 0 {
                    failures.push(format!("{name}: nothing is left"));
                    continue;
                }
                if full.wind.bend != 0.0 || full.wind.sway != 0.0 || full.wind.flutter != 0.0 {
                    failures.push(format!("{name}: moves in the wind: {:?}", full.wind));
                }
                // What lies is lower than what stood, unless it was wider than tall (a
                // limb that reached out sideways can stand up once it lies) or the
                // stump beside it is most of its height.
                if remains != Remains::Stump
                    && full.height > standing.height * 0.75
                    && full.height > standing.radius * 1.2
                    && full.height > 0.4 * 1.5
                {
                    failures.push(format!(
                        "{name}: {} m high, standing it was {} m",
                        full.height, standing.height
                    ));
                }
                // Nothing goes deeper into the ground than the roots of the plant that
                // stood, or the trunk's sunk foot, and what has lain for years sinks
                // into it.
                let roots = slo[1].min(0.0);
                let sunk = if years > 1.0 {
                    standing.height * 0.05
                } else {
                    0.0
                };
                if lo[1] < roots - 0.031 - sunk {
                    failures.push(format!("{name}: reaches {} m into the ground", -lo[1]));
                }
                let mut counts = Vec::new();
                for (index, (_, plant)) in lods.iter().enumerate() {
                    counts.push(plant.triangle_count());
                    for part in &plant.parts {
                        if part.mesh.wind.iter().any(|w| w[1] != 0.0 || w[2] != 0.0) {
                            failures.push(format!("{name}, level {index}: {} sways", part.name));
                        }
                    }
                    let floating = floating_parts(plant, 0.0, 0.0);
                    if !floating.is_empty() {
                        failures.push(format!("{name}, level {index}: {floating:?} float"));
                    }
                    // Every level lies where the full plant lies.
                    let (l, h) = bounds(plant);
                    // Leaves of lower levels grow to stand in for those left out, as on a
                    // standing plant, and reach out by up to a leaf; a level that lay
                    // elsewhere would be metres off.
                    let leaf = plant
                        .parts
                        .iter()
                        .filter(|p| p.material.thin)
                        .flat_map(|p| {
                            p.mesh.indices.chunks(3).map(|t| {
                                (0..3)
                                    .map(|k| {
                                        let c = t.iter().map(|&i| p.mesh.positions[i as usize][k]);
                                        c.clone().fold(f32::MIN, f32::max)
                                            - c.fold(f32::MAX, f32::min)
                                    })
                                    .fold(0.0, f32::max)
                            })
                        })
                        .fold(0.0, f32::max);
                    let margin = leaf + size * 0.05;
                    if (0..3).any(|k| l[k] < lo[k] - margin || h[k] > hi[k] + margin) {
                        failures.push(format!(
                            "{name}, level {index}: {l:?}–{h:?} outside the full plant's {lo:?}–{hi:?}"
                        ));
                    }
                }
                if counts.windows(2).any(|w| w[1] > w[0]) {
                    failures.push(format!(
                        "{name}: a level is heavier than the one before: {counts:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "remains:\n{}", failures.join("\n"));
}

/// The stump of a felled tree is the stump on its own, cut flat; the cut is through the
/// trunk of the tree that stood; a fallen trunk is bare wood.
#[test]
fn remains_are_cut_from_the_plant_that_stood() {
    use std::collections::HashSet;
    let key = |p: &[f32; 3]| p.map(|v| (v * 1e4).round() as i64);
    for (kind, preset) in remains_cases() {
        let name = format!("{} / {}", kind.label(), kind.presets()[preset]);
        let standing = generate(&PlantSpec::preset(kind, preset, 1));
        let stump = generate(&cut_down(kind, preset, 1, Remains::Stump));
        let felled = generate(&cut_down(kind, preset, 1, Remains::Felled));
        let fallen = generate(&cut_down(kind, preset, 1, Remains::Fallen));

        let on_felled: HashSet<[i64; 3]> = felled
            .parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter().map(key))
            .collect();
        let missing = stump
            .parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter())
            .filter(|p| !on_felled.contains(&key(p)))
            .count();
        assert_eq!(
            missing, 0,
            "{name}: the felled tree's stump is not the stump"
        );
        // Still so once the thin wood of what lies has gone.
        let old_stump = generate(&weathered(kind, preset, 1, Remains::Stump, Face::Sawn, 3.0));
        let old_felled = generate(&weathered(
            kind,
            preset,
            1,
            Remains::Felled,
            Face::Sawn,
            3.0,
        ));
        let on_old_felled: HashSet<[i64; 3]> = old_felled
            .parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter().map(key))
            .collect();
        let missing = old_stump
            .parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter())
            .filter(|p| !on_old_felled.contains(&key(p)))
            .count();
        assert_eq!(
            missing, 0,
            "{name}: three years on, the felled tree's stump is not the stump"
        );

        // Flat on top, at the height of the cut.
        let cut = Wood::default().cut;
        let (_, hi) = bounds(&stump);
        assert!(
            (hi[1] - cut).abs() < 1e-3,
            "{name}: the stump ends at {} m",
            hi[1]
        );
        let face = stump
            .parts
            .iter()
            .find(|p| p.name == "cut")
            .expect("a cut face");
        assert!(
            face.mesh.normals.iter().all(|n| n[1] > 0.999),
            "{name}: the cut is not flat"
        );

        // Every stump vertex was on the standing plant, or on its cut.
        let on_standing: HashSet<[i64; 3]> = standing
            .parts
            .iter()
            .flat_map(|p| p.mesh.positions.iter().map(key))
            .collect();
        let new = stump
            .parts
            .iter()
            .filter(|p| p.name != "cut")
            .flat_map(|p| p.mesh.positions.iter())
            .filter(|p| !on_standing.contains(&key(p)) && (p[1] - cut).abs() > 1e-4)
            .count();
        assert_eq!(
            new, 0,
            "{name}: the stump has wood the standing plant had not"
        );

        // A stump weighs less than the plant (much less, but for a mushroom's stalk); a
        // felled one about all of it.
        assert!(stump.mass.total() < standing.mass.total(), "{name}");
        let felled_share = felled.mass.total() / standing.mass.total();
        assert!(
            (0.8..=1.01).contains(&felled_share),
            "{name}: felled weighs {felled_share}"
        );

        assert!(
            fallen
                .parts
                .iter()
                .all(|p| matches!(p.name, "bark" | "young bark" | "stems" | "twigs" | "cut")),
            "{name}: a fallen trunk keeps {:?}",
            fallen.parts.iter().map(|p| p.name).collect::<Vec<_>>()
        );
        assert!(
            fallen.mass.leaves == 0.0 && fallen.mass.fruits == 0.0,
            "{name}"
        );
    }
}

/// The short shoots an oak's leaves sit on are thinner than anything a fallen trunk keeps,
/// so none lies on the ground around it.
#[test]
fn a_fallen_oak_leaves_no_short_shoots_behind() {
    for seed in seeds() {
        let fallen = generate(&cut_down(PlantKind::Tree, 0, seed, Remains::Fallen));
        // Seed 1 had 12 294 with them, and other fallen trees have 1 200 to 3 200.
        let count = fallen.triangle_count();
        assert!(count < 6000, "seed {seed}: {count} triangles");
    }
}

/// Standing is what a plant always was, whatever its cut; the remains survive a
/// parameter file, and a file from before them grows a standing plant.
#[test]
fn standing_plants_ignore_the_cut() {
    let (kind, preset) = remains_cases()[0];
    let plain = generate(&PlantSpec::preset(kind, preset, 7));
    let mut spec = cut_down(kind, preset, 7, Remains::Standing);
    if let PlantParams::Tree(p) = &mut spec.params {
        p.wood.cut = 2.0;
        p.wood.thinnest = 0.9;
        p.wood.face = Face::Broken;
        p.wood.years = 6.0;
    }
    assert!(same(&plain, &generate(&spec)));

    let felled = cut_down(kind, preset, 7, Remains::Felled);
    let text = felled.to_json();
    assert!(text.contains("\"remains\": \"felled\""), "{text}");
    assert_eq!(PlantSpec::from_json(&text).unwrap(), felled);
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    let wood = old["params"]["Tree"]["wood"].as_object_mut().unwrap();
    for name in ["remains", "cut", "thinnest", "face", "years"] {
        wood.remove(name);
    }
    let loaded = PlantSpec::from_json(&old.to_string()).unwrap();
    assert_eq!(loaded.params.remains(), Remains::Standing);
}

/// A broken stump is splintered, higher than the cut; the years grey the wood, take
/// the leaves within the first, then the thin wood, and sink what lies.
#[test]
fn remains_weather_with_the_years() {
    use verdant_plants::texture::TextureSpec;
    for (kind, preset) in [remains_cases()[0], remains_cases()[4]] {
        let name = format!("{} / {}", kind.label(), kind.presets()[preset]);
        let make =
            |remains, face, years| generate(&weathered(kind, preset, 3, remains, face, years));
        let cut = 0.4;
        let top = |plant: &Plant| bounds(plant).1[1];
        let sawn = make(Remains::Stump, Face::Sawn, 0.0);
        let broken = make(Remains::Stump, Face::Broken, 0.0);
        assert!((top(&sawn) - cut).abs() < 1e-3, "{name}: {}", top(&sawn));
        assert!(
            top(&broken) > cut + 0.02,
            "{name}: broken stump {} m",
            top(&broken)
        );

        let textures = |plant: &Plant| -> Vec<&'static str> {
            plant
                .parts
                .iter()
                .map(|p| p.material.texture.name())
                .collect()
        };
        assert!(!textures(&sawn).contains(&"deadwood"), "{name}");
        let old = make(Remains::Stump, Face::Sawn, 6.0);
        assert!(
            textures(&old).contains(&"deadwood"),
            "{name}: {:?}",
            textures(&old)
        );
        // The heart of an old stump has rotted into a hollow.
        let face = old.parts.iter().find(|p| p.name == "cut").unwrap();
        let low = face
            .mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!(low < cut - 0.01, "{name}: old stump's face {low} m");
        for part in &old.parts {
            if let TextureSpec::EndGrain { years, .. } = part.material.texture {
                assert_eq!(years, 6.0);
            }
        }

        let fresh = make(Remains::Felled, Face::Sawn, 0.0);
        let withering = make(Remains::Felled, Face::Sawn, 0.5);
        let bare = make(Remains::Felled, Face::Sawn, 1.5);
        assert!(fresh.mass.leaves > 0.0, "{name}");
        assert!(withering.mass.leaves > 0.0, "{name}");
        assert_eq!(bare.mass.leaves, 0.0, "{name}");
        let leaf = |plant: &Plant| {
            plant.parts.iter().find_map(|p| match p.material.texture {
                TextureSpec::Leaf { color, .. } => Some(color),
                _ => None,
            })
        };
        assert_ne!(
            leaf(&fresh),
            leaf(&withering),
            "{name}: the leaves don't wither"
        );

        let fallen = make(Remains::Fallen, Face::Sawn, 0.0);
        let rotten = make(Remains::Fallen, Face::Sawn, 10.0);
        assert!(
            rotten.mass.wood < fallen.mass.wood,
            "{name}: {} kg of wood after ten years, {} kg fresh",
            rotten.mass.wood,
            fallen.mass.wood
        );
        assert!(
            bounds(&rotten).0[1] < bounds(&fallen).0[1],
            "{name}: it doesn't sink"
        );
    }
}

/// The redcurrant among the bush presets.
const REDCURRANT: usize = 16;

/// A redcurrant as its preset stands, changed by `change`.
fn redcurrant(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, REDCURRANT, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// A redcurrant in full crop is about 1.3 m tall and as wide as that, in leaf nearly to
/// the ground, and carries 0.7 to 4 kg of berries.
#[test]
fn a_redcurrant_is_a_round_bush() {
    for seed in seeds() {
        let plant = redcurrant(seed, |_| ());
        let leaves = &part(&plant, "leaves").positions;
        let mut reach: Vec<f32> = leaves.iter().map(|p| p[0].hypot(p[2])).collect();
        reach.sort_by(f32::total_cmp);
        let width = 2.0 * reach[reach.len() * 95 / 100];
        let low = leaves.iter().filter(|p| p[1] < 0.2 * plant.height).count();
        assert!(
            (1.1..1.6).contains(&plant.height) && (0.65..1.2).contains(&(width / plant.height)),
            "seed {seed}: {:.2} m tall, {width:.2} m wide",
            plant.height
        );
        assert!(
            low * 50 > leaves.len(),
            "seed {seed}: {low} of {} leaf corners are in the lowest fifth",
            leaves.len()
        );
        assert!(
            (0.7..4.0).contains(&plant.mass.fruits),
            "seed {seed}: {:.1} kg of berries",
            plant.mass.fruits
        );
    }
}

/// The blades of a plant whose leaves each have a card of their own: where the middle of
/// each is, which way it faces, its length and its width.
fn blades(plant: &Plant) -> Vec<(V3, V3, f32, f32)> {
    use std::collections::HashMap;
    let mesh = part(plant, "leaves");
    // The two halves of a blade meet along its midrib.
    let key = |i: u32| mesh.positions[i as usize].map(|x| (x * 1e5).round() as i64);
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    // A stalk is one texel of the picture wide; a blade spans half of it.
    let wide = |t: &[u32]| {
        let u = |k: usize| mesh.uvs[t[k] as usize][0];
        (u(0) - u(1)).abs().max((u(1) - u(2)).abs()) > 0.2
    };
    let faces: Vec<&[u32]> = mesh.indices.chunks(3).filter(|t| wide(t)).collect();
    for t in &faces {
        let own = [0, 1, 2].map(|k| {
            let next = ids.len();
            let id = *ids.entry(key(t[k])).or_insert(next);
            if id == parent.len() {
                parent.push(id);
            }
            id
        });
        for k in 1..3 {
            let (a, b) = (root(&mut parent, own[0]), root(&mut parent, own[k]));
            parent[a] = b;
        }
    }
    let mut grouped: HashMap<usize, Vec<&[u32]>> = HashMap::new();
    for t in &faces {
        let id = root(&mut parent, ids[&key(t[0])]);
        grouped.entry(id).or_default().push(t);
    }
    grouped
        .values()
        .map(|faces| {
            let (mut sum, mut normal, mut area) = ([0.0; 3], [0.0; 3], 0.0);
            for t in faces {
                let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[t[k] as usize]);
                let n = cross(sub(b, a), sub(c, a));
                let n = if n[1] < 0.0 { mul(n, -1.0) } else { n };
                let own = dot(n, n).sqrt();
                sum = add(sum, mul(add(add(a, b), c), own / 3.0));
                normal = add(normal, n);
                area += own;
            }
            let long = (area * 0.5 / verdant_plants::texture::LeafShape::Palmate.aspect()).sqrt();
            let normal = mul(normal, 1.0 / dot(normal, normal).sqrt());
            (mul(sum, 1.0 / area), normal, long, area * 0.5)
        })
        .collect()
}

/// Each leaf of a redcurrant has a card of its own and lies in the light: flat or nearly
/// so, beside its neighbours and not over them, and larger where it is darker.
#[test]
fn a_redcurrant_lays_its_leaves_side_by_side() {
    for seed in seeds() {
        let plant = redcurrant(seed, |_| ());
        let blades = blades(&plant);
        assert!(
            (700..1500).contains(&blades.len()),
            "seed {seed}: {} leaves",
            blades.len()
        );
        let mut tilts: Vec<f32> = blades
            .iter()
            .map(|b| b.1[1].clamp(0.0, 1.0).acos().to_degrees())
            .collect();
        tilts.sort_by(f32::total_cmp);
        let (middle, steepest) = (tilts[tilts.len() / 2], tilts[tilts.len() - 1]);
        assert!(
            middle < 32.0 && steepest < 60.0,
            "seed {seed}: half of the blades lean over {middle:.0} degrees, one {steepest:.0}"
        );
        // Blades of one layer, seen along the way they face.
        let mut over = 0;
        for (i, a) in blades.iter().enumerate() {
            let covered = blades.iter().enumerate().any(|(j, b)| {
                let between = sub(b.0, a.0);
                let up = dot(between, a.1);
                let aside = (dot(between, between) - up * up).max(0.0).sqrt();
                i != j && up.abs() < 0.04 && aside < 0.3 * (a.2 + b.2)
            });
            over += usize::from(covered);
        }
        assert!(
            over * 50 < blades.len(),
            "seed {seed}: {over} of {} leaves lie on a neighbour",
            blades.len()
        );
        // The last leaves of a shoot are small; grown ones are compared.
        let mean = |low: f32, high: f32| {
            let own: Vec<f32> = blades
                .iter()
                .filter(|b| (low..high).contains(&(b.0[1] / plant.height)))
                .map(|b| b.3)
                .collect();
            own.iter().sum::<f32>() / own.len() as f32
        };
        let (shade, sun) = (mean(0.2, 0.5), mean(0.8, 1.0));
        assert!(
            shade > 1.1 * sun,
            "seed {seed}: a leaf has {:.1} cm2 in the shade and {:.1} at the top",
            shade * 1e4,
            sun * 1e4
        );
    }
}

/// One triangle of a mesh: its corners and where they are on the picture.
type Patch = ([V3; 3], [[f32; 2]; 3]);

fn faces(mesh: &verdant_plants::meshdata::MeshData) -> Vec<Patch> {
    mesh.indices
        .chunks(3)
        .map(|t| {
            let at = |k: usize| t[k] as usize;
            (
                [0, 1, 2].map(|k| mesh.positions[at(k)]),
                [0, 1, 2].map(|k| mesh.uvs[at(k)]),
            )
        })
        .collect()
}

/// Where the edges of `a` go through `b`.
fn pierced(a: &[V3; 3], b: &[V3; 3]) -> Vec<V3> {
    let (e1, e2) = (sub(b[1], b[0]), sub(b[2], b[0]));
    (0..3)
        .filter_map(|k| {
            let (from, along) = (a[k], sub(a[(k + 1) % 3], a[k]));
            let h = cross(along, e2);
            let det = dot(e1, h);
            if det.abs() < 1e-16 {
                return None;
            }
            let s = sub(from, b[0]);
            let q = cross(s, e1);
            let (u, v, t) = (dot(s, h) / det, dot(along, q) / det, dot(e2, q) / det);
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t))
                .then(|| add(from, mul(along, t)))
        })
        .collect()
}

/// Whether `p` on a triangle of a leaf's card is on the leaf: the rest is see-through.
fn on_leaf((at, uv): &Patch, p: V3) -> bool {
    let (a, b, c) = (sub(at[1], at[0]), sub(at[2], at[0]), sub(p, at[0]));
    let (aa, ab, bb, ca, cb) = (dot(a, a), dot(a, b), dot(b, b), dot(c, a), dot(c, b));
    let det = aa * bb - ab * ab;
    let (v, w) = ((bb * ca - ab * cb) / det, (aa * cb - ab * ca) / det);
    let on = |k: usize| uv[0][k] * (1.0 - v - w) + uv[1][k] * v + uv[2][k] * w;
    let (side, up) = ((on(0) * 2.0 - 1.0).abs(), 1.0 - on(1));
    let outline = verdant_plants::texture::LeafShape::Palmate.outline();
    outline.windows(2).any(|pair| {
        let ((low, from), (high, to)) = (pair[0], pair[1]);
        (low..=high).contains(&up) && side < 0.95 * (from + (to - from) * (up - low) / (high - low))
    })
}

/// The places where one of `a` goes through one of `b` that `counts` accepts.
fn cuts(a: &[Patch], b: &[Patch], counts: impl Fn(usize, usize, V3) -> bool) -> Vec<V3> {
    let spans = |faces: &[Patch]| -> Vec<(V3, V3, usize)> {
        let ends = |f: &Patch, pick: fn(f32, f32) -> f32| {
            [0, 1, 2].map(|k| pick(pick(f.0[0][k], f.0[1][k]), f.0[2][k]))
        };
        let mut spans: Vec<_> = faces
            .iter()
            .enumerate()
            .map(|(i, f)| (ends(f, f32::min), ends(f, f32::max), i))
            .collect();
        spans.sort_by(|x, y| x.0[0].total_cmp(&y.0[0]));
        spans
    };
    let (left, right) = (spans(a), spans(b));
    let longest = right.iter().map(|s| s.1[0] - s.0[0]).fold(0.0, f32::max);
    let mut found = Vec::new();
    for (low, high, i) in &left {
        let first = right.partition_point(|s| s.0[0] < low[0] - longest);
        for (from, to, j) in right[first..].iter().take_while(|s| s.0[0] <= high[0]) {
            if (0..3).any(|k| from[k] > high[k] || to[k] < low[k]) {
                continue;
            }
            let mut ends = pierced(&a[*i].0, &b[*j].0);
            ends.extend(pierced(&b[*j].0, &a[*i].0));
            let Some(&start) = ends.first() else { continue };
            let far = |p: &V3| dot(sub(*p, start), sub(*p, start));
            let end = *ends
                .iter()
                .max_by(|p, q| far(p).total_cmp(&far(q)))
                .expect("it has a first");
            let along = (1..8).map(|k| add(start, mul(sub(end, start), k as f32 / 8.0)));
            found.extend(along.into_iter().find(|&p| counts(*i, *j, p)));
        }
    }
    found
}

/// No leaf of a redcurrant is flat. Its blade is folded along the main veins, which meet
/// where the stalk ends, and no two leaves are folded alike. In the distance, where a leaf
/// is a few pixels long, it is one card.
#[test]
fn a_redcurrants_leaves_are_folded_along_their_veins() {
    use std::collections::HashMap;
    let joint = 1.0 - verdant_plants::texture::LeafShape::Palmate.joint();
    for seed in seeds() {
        let plant = redcurrant(seed, |_| ());
        // The faces around the end of each stalk, by where it is.
        let mut fans: HashMap<[i64; 3], Vec<V3>> = HashMap::new();
        for (at, uv) in faces(part(&plant, "leaves")) {
            if uv.iter().all(|at| (at[0] - 0.5).abs() < 0.1) {
                continue;
            }
            let n = cross(sub(at[1], at[0]), sub(at[2], at[0]));
            let n = mul(n, 1.0 / dot(n, n).sqrt());
            for k in 0..3 {
                if (uv[k][0] - 0.5).abs() < 0.01 && (uv[k][1] - joint).abs() < 0.01 {
                    let key = at[k].map(|x| (x * 1e5).round() as i64);
                    fans.entry(key).or_default().push(n);
                }
            }
        }
        // The sharpest angle between two faces of each blade, degrees.
        let mut folds: Vec<f32> = fans
            .values()
            .map(|fan| {
                let pairs = fan.iter().flat_map(|a| fan.iter().map(|b| dot(*a, *b)));
                pairs.fold(1.0, f32::min).acos().to_degrees()
            })
            .collect();
        folds.sort_by(f32::total_cmp);
        let at = |share: f32| folds[(share * (folds.len() - 1) as f32) as usize];
        assert!(
            folds.len() > 400 && at(0.01) > 15.0 && at(0.5) > 30.0 && at(0.9) - at(0.1) > 12.0,
            "seed {seed}: {} leaves fold by {:.0} degrees at least, {:.0} to {:.0} to {:.0}",
            folds.len(),
            at(0.01),
            at(0.1),
            at(0.5),
            at(0.9)
        );
    }
}

/// The viewer draws a face from behind as the underside of a leaf. A redcurrant's stalks
/// turn their faces outwards and its blades turn theirs to the sky, so that only what is an
/// underside looks like one.
#[test]
fn a_redcurrants_leaves_show_their_undersides_from_below() {
    for seed in seeds() {
        let plant = redcurrant(seed, |_| ());
        let outwards = |at: &[V3; 3]| cross(sub(at[1], at[0]), sub(at[2], at[0]));
        let middle = |points: &[V3]| {
            let sum = points.iter().fold([0.0; 3], |sum, p| add(sum, *p));
            mul(sum, 1.0 / points.len() as f32)
        };
        let (stalks, blades): (Vec<Patch>, Vec<Patch>) = faces(part(&plant, "leaves"))
            .into_iter()
            .partition(|(_, uv)| uv.iter().all(|at| (at[0] - 0.5).abs() < 1e-4));
        assert!(stalks.len() > 2400 && stalks.len() % 6 == 0);
        for stalk in stalks.chunks(6) {
            let points: Vec<V3> = stalk.iter().flat_map(|(at, _)| *at).collect();
            let axis = middle(&points);
            for (at, _) in stalk {
                assert!(
                    dot(outwards(at), sub(middle(at), axis)) > 0.0,
                    "seed {seed}: a stalk is inside out at {axis:?}"
                );
            }
        }
        let up = blades.iter().filter(|(at, _)| outwards(at)[1] > 0.0);
        let share = up.count() as f32 / blades.len() as f32;
        assert!(
            share > 0.95,
            "seed {seed}: {share:.2} of the blades face up"
        );
    }
}

/// No leaf of a redcurrant goes through a branch, a twig, another leaf or a stalk, at any
/// age. This looks at the finished mesh and knows nothing of how the leaves were placed.
#[test]
fn a_redcurrants_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.1, 0.35, 0.7, 1.0] {
            let plant = redcurrant(seed, |p| p.growth.age = age);
            let wood: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let leaves: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| p.name.ends_with("leaves"))
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (blades, stalks): (Vec<Patch>, Vec<Patch>) = leaves
                .into_iter()
                .partition(|(_, uv)| uv.iter().any(|at| (at[0] - 0.5).abs() > 0.2));
            let place = format!("seed {seed}, age {age}");
            let hits = cuts(&blades, &wood, |i, _, p| on_leaf(&blades[i], p));
            assert!(hits.is_empty(), "{place}: wood in a leaf at {:?}", hits[0]);
            // The faces of a blade meet along its veins and ridges.
            let touch = |i: usize, j: usize| {
                let (a, b) = (&blades[i].0, &blades[j].0);
                a.iter()
                    .any(|p| b.iter().any(|q| dot(sub(*p, *q), sub(*p, *q)) < 1e-10))
            };
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && !touch(i, j) && on_leaf(&blades[i], p) && on_leaf(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: two leaves cross at {:?}",
                hits[0]
            );
            // A stalk ends in its own blade, where the veins start.
            let joint = 1.0 - verdant_plants::texture::LeafShape::Palmate.joint();
            let hits = cuts(&blades, &stalks, |i, _, p| {
                let ends = |k: &usize| {
                    let [u, v] = blades[i].1[*k];
                    (u - 0.5).abs() < 0.01 && (v - joint).abs() < 0.01
                };
                let near = (0..3)
                    .filter(ends)
                    .map(|k| sub(blades[i].0[k], p))
                    .any(|d| dot(d, d) < 0.005f32.powi(2));
                !near && on_leaf(&blades[i], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: a stalk in a leaf at {:?}",
                hits[0]
            );
        }
    }
}

/// A redcurrant bears on its older wood: the strings hang under the top of the bush.
#[test]
fn a_redcurrant_has_no_berries_at_its_top() {
    for seed in seeds() {
        let plant = redcurrant(seed, |_| ());
        let berries = &part(&plant, "fruits").positions;
        let high = |share: f32| {
            let above = berries.iter().filter(|p| p[1] > share * plant.height);
            above.count() as f32 / berries.len() as f32
        };
        assert!(
            high(0.85) == 0.0 && high(0.7) < 0.08,
            "seed {seed}: {:.2} of the berries hang above 0.7 of the height, {:.2} above 0.85",
            high(0.7),
            high(0.85)
        );
    }
}

/// A redcurrant's card holds all of its lobed leaves, from a single one to a branch
/// of forty: none is cut off at the edge.
#[test]
fn a_redcurrant_card_is_a_shoot_of_lobed_leaves() {
    use verdant_plants::texture::{LeafShape, Paint, TextureSpec, render_with};
    for spray in [1, 2, 4, 8, 14, 25, 40] {
        let card = TextureSpec::Leaf {
            shape: LeafShape::Palmate,
            color: [0.2, 0.36, 0.09],
            accent: [0.36, 0.5, 0.14],
            spray,
        };
        let card = render_with(&card, &Paint::default(), 512);
        let size = card.size as usize;
        let opaque: Vec<bool> = card.rgba.chunks(4).map(|p| p[3] > 127).collect();
        let cut = (0..size)
            .filter(|&i| opaque[i] || opaque[i * size] || opaque[i * size + size - 1])
            .count();
        assert_eq!(
            cut, 0,
            "{spray}: texels of the card's edge that a leaf runs over"
        );
        let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
        assert!((0.12..0.75).contains(&share), "{spray}: {share:.2} is leaf");
    }
}

/// A redcurrant's berries hang straight down in strings, and so do its flowers when they
/// are switched on. Both stay on, near and far, in a storm.
#[test]
fn a_redcurrant_hangs_its_berries_in_strings() {
    for seed in seeds() {
        let berry = redcurrant(seed, |_| ());
        assert!(berry.mass.fruits > 0.0 && berry.mass.flowers == 0.0);
        let bloom = redcurrant(seed, |p| (p.flowers, p.fruits) = (true, false));
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.fruits == 0.0);
        for (plant, name, longest) in [(&berry, "fruits", 0.14), (&bloom, "flowers", 0.11)] {
            let mesh = part(plant, name);
            let (mut fall, mut aside) = (0.0, 0.0);
            for t in mesh.indices.chunks(3) {
                let at = |k: usize| mesh.positions[t[k] as usize];
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let d = sub(at(a), at(b));
                    let long = dot(d, d).sqrt();
                    assert!(
                        long < longest,
                        "seed {seed}: an edge of {long:.3} m among the {name}"
                    );
                    fall += d[1].abs();
                    aside += d[0].hypot(d[2]);
                }
            }
            assert!(
                fall > 1.5 * aside,
                "seed {seed}: the {name} reach {fall:.1} m down and {aside:.1} m aside"
            );
            let lowest = mesh.positions.iter().map(|p| p[1]).fold(1.0, f32::min);
            assert!(
                lowest > 0.0,
                "seed {seed}: the {name} hang down to {lowest:.2} m"
            );
        }
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [berry.at_lod(lod), bloom.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A redcurrant is planted a foot high, stands 1.3 m tall in full crop (0.7) and 1.5 to
/// 2 m when old (1.0). A fresh plant has no berries, and an old bush has at most three
/// quarters as many triangles again as a grown one.
#[test]
fn a_redcurrant_grows_from_a_cutting_to_a_bush() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.2, 0.45, 0.7, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, REDCURRANT, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > 1.1 * w[0])
                && (0.2..0.45).contains(&heights[0])
                && (1.5..2.0).contains(&heights[4]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert_eq!(
            grown[0].mass.fruits, 0.0,
            "seed {seed}: a cutting's berries"
        );
        let young = part(&grown[1], "fruits");
        let lowest = young.positions.iter().map(|p| p[1]).fold(1.0, f32::min);
        assert!(
            lowest > 0.0,
            "seed {seed}: berries hang down to {lowest:.2} m"
        );
        assert!(grown[3].mass.fruits > 5.0 * grown[1].mass.fruits);
        let (mature, old) = (grown[3].triangle_count(), grown[4].triangle_count());
        assert!(
            old * 4 < mature * 7,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The bramble among the bush presets.
const BRAMBLE: usize = 17;

/// A bramble as its preset stands, changed by `change`.
fn bramble(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, BRAMBLE, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// The stalks and the blades of a plant whose leaves each have a stalk of their own. All of
/// a stalk takes its colour from the midline of the picture.
fn stalks_and_blades(plant: &Plant) -> (Vec<Patch>, Vec<Patch>) {
    plant
        .parts
        .iter()
        .filter(|p| p.name.ends_with("leaves"))
        .flat_map(|p| faces(&p.mesh))
        .partition(|(_, uv)| uv.iter().all(|at| (at[0] - 0.5).abs() < 1e-4))
}

/// Where in its picture the place `p` on a face of a leaf is, 0 to 1, from the top.
fn on_picture((at, uv): &Patch, p: V3) -> [f32; 2] {
    let (a, b, c) = (sub(at[1], at[0]), sub(at[2], at[0]), sub(p, at[0]));
    let (aa, ab, bb) = (dot(a, a), dot(a, b), dot(b, b));
    let (ca, cb, det) = (dot(c, a), dot(c, b), aa * bb - ab * ab);
    let (v, w) = ((bb * ca - ab * cb) / det, (aa * cb - ab * ca) / det);
    [0, 1].map(|k| uv[0][k] * (1.0 - v - w) + uv[1][k] * v + uv[2][k] * w)
}

/// Whether the place `p` on a face of a leaf shows leaf: the rest of its picture is clear.
fn painted(picture: &verdant_plants::texture::TextureData, face: &Patch, p: V3) -> bool {
    let [x, y] =
        on_picture(face, p).map(|at| ((at * picture.size as f32) as u32).min(picture.size - 1));
    picture.rgba[((y * picture.size + x) * 4 + 3) as usize] > 127
}

/// A bramble is a mound of canes that arch over and come down again: wider than it is high,
/// with leaves down to the ground all round it. Every cane starts in the ground.
#[test]
fn a_bramble_is_a_mound_of_arching_canes() {
    for seed in seeds() {
        let plant = bramble(seed, |_| ());
        let leaves = &part(&plant, "leaves").positions;
        let mut reach: Vec<f32> = leaves.iter().map(|p| p[0].hypot(p[2])).collect();
        reach.sort_by(f32::total_cmp);
        let width = 2.0 * reach[reach.len() * 95 / 100];
        // Leaf corners below a quarter of its height, by the quarter of the circle.
        let mut skirt = [0; 4];
        for p in leaves.iter().filter(|p| p[1] < 0.25 * plant.height) {
            let turn = (p[2].atan2(p[0]) / std::f32::consts::TAU).rem_euclid(1.0);
            skirt[(turn * 4.0) as usize % 4] += 1;
        }
        assert!(
            (1.3..2.1).contains(&plant.height) && (1.5..2.6).contains(&(width / plant.height)),
            "seed {seed}: {:.2} m tall, {width:.2} m wide",
            plant.height
        );
        assert!(
            skirt.iter().all(|n| n * 200 > leaves.len()),
            "seed {seed}: {skirt:?} of {} leaf corners are in the lowest quarter",
            leaves.len()
        );
        assert!(
            (0.4..3.0).contains(&plant.mass.fruits),
            "seed {seed}: {:.1} kg of berries",
            plant.mass.fruits
        );
    }
}

/// The leaves on this year's canes have five leaflets, those on the side shoots of last
/// year's have three. Their blades turn their upper faces to the sky.
#[test]
fn a_brambles_leaves_have_five_leaflets_or_three() {
    for seed in seeds() {
        let plant = bramble(seed, |_| ());
        let (stalks, blades) = stalks_and_blades(&plant);
        let leaves = stalks.len() / 6;
        // A leaf of three is built of 20 triangles, one of five of 32.
        assert!(stalks.len() % 6 == 0 && (blades.len() - 20 * leaves) % 12 == 0);
        let five = (blades.len() - 20 * leaves) / 12;
        assert!(
            leaves > 1000 && five > 150 && five < leaves / 2,
            "seed {seed}: {five} of {leaves} leaves have five leaflets"
        );
        let up = blades
            .iter()
            .filter(|(at, _)| cross(sub(at[1], at[0]), sub(at[2], at[0]))[1] > 0.0);
        let share = up.count() as f32 / blades.len() as f32;
        assert!(
            share > 0.95,
            "seed {seed}: {share:.2} of the blades face up"
        );
    }
}

/// No leaflet of a bramble goes through a cane, a shoot, a berry, another leaf or a stalk, at
/// any age. What is a leaflet is read off the picture: its card is empty between them.
#[test]
fn a_brambles_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.1, 0.35, 0.7, 1.0] {
            let plant = bramble(seed, |p| p.growth.age = age);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let on_leaflet = |patch: &Patch, p: V3| painted(&picture, patch, p);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let place = format!("seed {seed}, age {age}");
            let hits = cuts(&blades, &others, |i, _, p| on_leaflet(&blades[i], p));
            assert!(
                hits.is_empty(),
                "{place}: {} through leaves, {:?}",
                hits.len(),
                hits[0]
            );
            let touch = |i: usize, j: usize| {
                let (a, b) = (&blades[i].0, &blades[j].0);
                a.iter()
                    .any(|p| b.iter().any(|q| dot(sub(*p, *q), sub(*p, *q)) < 1e-10))
            };
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && !touch(i, j) && on_leaflet(&blades[i], p) && on_leaflet(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} leaves cross, {:?}",
                hits.len(),
                hits[0]
            );
            // A stalk ends where the leaflets' own short ones meet, within a centimetre.
            let joint = 1.0 - verdant_plants::texture::LeafShape::Digitate.joint();
            let hits = cuts(&blades, &stalks, |i, _, p| {
                let near = (0..3)
                    .filter(|&k| {
                        let [u, v] = blades[i].1[k];
                        (u - 0.5).abs() < 0.01 && (v - joint).abs() < 0.01
                    })
                    .map(|k| sub(blades[i].0[k], p))
                    .any(|d| dot(d, d) < 0.01f32.powi(2));
                !near && on_leaflet(&blades[i], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} stalks in leaves, {:?}",
                hits.len(),
                hits[0]
            );
        }
    }
}

/// A bramble's berries stand in panicles at the ends of its side shoots, and so do its
/// flowers when they are switched on. Both stay on, near and far, in a storm. A plant with
/// both bears them on different shoots.
#[test]
fn a_bramble_bears_panicles() {
    for seed in seeds() {
        let berry = bramble(seed, |_| ());
        assert!(berry.mass.fruits > 0.0 && berry.mass.flowers == 0.0);
        let bloom = bramble(seed, |p| (p.flowers, p.fruits) = (true, false));
        // Its buds are as small as berries that have just set, and built the same way.
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.fruits < 0.2 * berry.mass.fruits);
        let both = bramble(seed, |p| p.flowers = true);
        assert!(both.mass.flowers > 0.0 && both.mass.fruits > 0.0);
        let lowest = |p: &Plant, name: &str| {
            let at = part(p, name).positions.iter().map(|p| p[1]);
            at.fold(1.0, f32::min)
        };
        let low = (lowest(&berry, "fruits"), lowest(&bloom, "flowers"));
        assert!(
            low.0 > 0.0 && low.1 > 0.0,
            "seed {seed}: berries and flowers hang down to {low:.2?} m"
        );
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [berry.at_lod(lod), bloom.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A bramble starts as two short canes without berries, bears from its third year or so and
/// closes into a mound.
#[test]
fn a_bramble_grows_from_two_canes_to_a_thicket() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.2, 0.45, 0.7, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, BRAMBLE, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > w[0])
                && (0.3..0.7).contains(&heights[0])
                && (1.6..2.4).contains(&heights[4]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert_eq!(
            grown[0].mass.fruits, 0.0,
            "seed {seed}: a seedling's berries"
        );
        assert!(grown[3].mass.fruits > 3.0 * grown[1].mass.fruits);
        let (mature, old) = (grown[3].triangle_count(), grown[4].triangle_count());
        assert!(
            old * 4 < mature * 7,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The spindle among the bush presets.
const SPINDLE: usize = 20;

/// A spindle as its preset stands, changed by `change`.
fn spindle(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Bush, SPINDLE, seed);
    let PlantParams::Bush(p) = &mut spec.params else {
        panic!("a bush")
    };
    change(p);
    generate(&spec)
}

/// Which leaf each of `faces` belongs to: those of one leaf share their corners.
fn leaf_of(faces: &[&Patch]) -> Vec<usize> {
    use std::collections::HashMap;
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..faces.len()).collect();
    let mut seen: HashMap<[u32; 3], usize> = HashMap::new();
    for (i, (at, _)) in faces.iter().enumerate() {
        for p in at {
            let first = *seen.entry(p.map(f32::to_bits)).or_insert(i);
            let (a, b) = (root(&mut of, first), root(&mut of, i));
            of[a] = b;
        }
    }
    (0..faces.len()).map(|i| root(&mut of, i)).collect()
}

/// As [`leaf_of`], where the leaves of a pair start from the very same place: what they share
/// there does not make them one.
fn leaf_of_a_pair(faces: &[&Patch]) -> Vec<usize> {
    let mut faces: Vec<Patch> = faces.iter().map(|&&face| face).collect();
    for (i, (at, uv)) in faces.iter_mut().enumerate() {
        for (at, uv) in at.iter_mut().zip(uv) {
            if uv[1] > 0.999 {
                *at = [f32::MAX, i as f32, 0.0];
            }
        }
    }
    leaf_of(&faces.iter().collect::<Vec<_>>())
}

/// A spindle's leaves leave the twig two by two, one on each side. Each has a blade of six
/// triangles on a stalk of its own and turns its upper face to the sky.
#[test]
fn a_spindles_leaves_sit_in_pairs() {
    use std::collections::HashMap;
    for seed in seeds() {
        let plant = spindle(seed, |_| ());
        assert!(
            (2.2..3.4).contains(&plant.height),
            "seed {seed}: {:.2} m tall",
            plant.height
        );
        let (stalks, blades) = stalks_and_blades(&plant);
        let leaves = stalks.len() / 3;
        assert!(
            leaves > 4000 && stalks.len() == 3 * leaves && blades.len() == 6 * leaves,
            "seed {seed}: {} triangles of stalks, {} of blades",
            stalks.len(),
            blades.len()
        );
        let all: Vec<&Patch> = stalks.iter().chain(&blades).collect();
        let of = leaf_of(&all);
        // Where each stalk starts and which way it goes: its faces share the far end, which
        // is the one further down the picture of the stalk.
        let mut each: HashMap<usize, (V3, V3, V3)> = HashMap::new();
        for ((at, uv), leaf) in all.iter().zip(&of) {
            let (from, to, normal) = each.entry(*leaf).or_default();
            if uv.iter().all(|at| (at[0] - 0.5).abs() < 1e-4) {
                let end = (0..3)
                    .max_by(|&a, &b| uv[a][1].total_cmp(&uv[b][1]))
                    .expect("three corners");
                *to = at[end];
                for k in (0..3).filter(|&k| k != end) {
                    *from = add(*from, mul(at[k], 1.0 / 6.0));
                }
            } else {
                *normal = add(*normal, cross(sub(at[1], at[0]), sub(at[2], at[0])));
            }
        }
        assert_eq!(each.len(), leaves, "seed {seed}");
        let stalk: Vec<(V3, V3)> = each.values().map(|l| (l.0, sub(l.1, l.0))).collect();
        let paired = stalk
            .iter()
            .enumerate()
            .filter(|&(i, &(foot, way))| {
                stalk.iter().enumerate().any(|(j, &(other, its))| {
                    let apart = sub(foot, other);
                    i != j
                        && dot(apart, apart) < 0.012f32.powi(2)
                        && dot(way, its) < 0.6 * dot(way, way).sqrt() * dot(its, its).sqrt()
                })
            })
            .count();
        let share = paired as f32 / leaves as f32;
        assert!(
            share > 0.7,
            "seed {seed}: {share:.2} of the leaves are paired"
        );
        let tilts = each.values().map(|l| l.2[1] / dot(l.2, l.2).sqrt());
        let steep = tilts.filter(|&up| up < 0.5).count();
        assert!(
            steep * 50 < leaves,
            "seed {seed}: {steep} of {leaves} leaves stand at more than 60 degrees"
        );
    }
}

/// No leaf of a spindle goes through a twig, a capsule, another leaf or a stalk, at any age.
#[test]
fn a_spindles_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.1, 0.35, 0.7, 1.0] {
            let plant = spindle(seed, |p| p.growth.age = age);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let on_leaf = |patch: &Patch, p: V3| painted(&picture, patch, p);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let all: Vec<&Patch> = blades.iter().chain(&stalks).collect();
            let of = leaf_of(&all);
            let place = format!("seed {seed}, age {age}");
            let hits = cuts(&blades, &others, |i, _, p| on_leaf(&blades[i], p));
            assert!(
                hits.is_empty(),
                "{place}: {} through leaves, {:?}",
                hits.len(),
                hits[0]
            );
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && of[i] != of[j] && on_leaf(&blades[i], p) && on_leaf(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} leaves cross, {:?}",
                hits.len(),
                hits[0]
            );
            let hits = cuts(&blades, &stalks, |i, j, p| {
                of[i] != of[blades.len() + j] && on_leaf(&blades[i], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} stalks in leaves, {:?}",
                hits.len(),
                hits[0]
            );
        }
    }
}

/// A spindle's capsules hang from forked stalks in its leaf axils, and its flowers stand on
/// the same stalks when they are switched on. Both stay on, near and far, in a storm.
#[test]
fn a_spindle_bears_cymes() {
    for seed in seeds() {
        let fruit = spindle(seed, |_| ());
        assert!(fruit.mass.fruits > 0.5 && fruit.mass.flowers == 0.0);
        let bloom = spindle(seed, |p| (p.flowers, p.fruits) = (true, false));
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.fruits == 0.0);
        let both = spindle(seed, |p| p.flowers = true);
        assert!(both.mass.flowers > 0.0 && both.mass.fruits > 0.0);
        let bare = spindle(seed, |p| p.cyme = 0.0);
        assert!(bare.mass.fruits > 0.0, "seed {seed}: strings, not cymes");
        // Every skin of the picture is in use, from the closed capsule to the bare seed.
        let many = verdant_plants::texture::CAPSULES;
        let mut used = vec![0; many as usize];
        for uv in &part(&fruit, "fruits").uvs {
            used[((uv[0] * many as f32) as usize).min(many as usize - 1)] += 1;
        }
        assert!(used.iter().all(|&n| n > 200), "seed {seed}: {used:?}");
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [fruit.at_lod(lod), bloom.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A spindle starts as a seedling of a few leaves without fruit and grows into a tall bush.
#[test]
fn a_spindle_grows_from_a_seedling_to_a_tall_bush() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.2, 0.45, 0.7, 1.0]
            .map(|age| generate(&aged(PlantKind::Bush, SPINDLE, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > w[0])
                && (0.2..0.5).contains(&heights[0])
                && (3.4..5.5).contains(&heights[4]),
            "seed {seed}: heights {heights:.2?}"
        );
        assert_eq!(
            grown[0].mass.fruits, 0.0,
            "seed {seed}: a seedling's capsules"
        );
        assert!(grown[3].mass.fruits > 3.0 * grown[1].mass.fruits);
        let (mature, old) = (grown[3].triangle_count(), grown[4].triangle_count());
        assert!(
            old < mature * 2,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The rowan among the tree presets.
const ROWAN: usize = 18;

/// A rowan as its preset stands, changed by `change`.
fn rowan(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, ROWAN, seed);
    let PlantParams::Tree(p) = &mut spec.params else {
        panic!("a tree")
    };
    change(p);
    generate(&spec)
}

/// A rowan's berries hang in heads at the ends of its twigs in the light, and its flowers
/// stand there when they are switched on. Both stay on, near and far, in a storm.
#[test]
fn a_rowan_bears_heads_at_its_twig_ends() {
    for seed in seeds() {
        let fruit = rowan(seed, |_| ());
        assert!(fruit.mass.fruits > 5.0 && fruit.mass.flowers == 0.0);
        let bloom = rowan(seed, |p| (p.flowers, p.fruits) = (true, false));
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.fruits == 0.0);
        let both = rowan(seed, |p| p.flowers = true);
        assert!(both.mass.flowers > 0.0 && both.mass.fruits > 0.0);
        let strung = rowan(seed, |p| p.corymb = 0.0);
        assert!(strung.mass.fruits > 0.0, "seed {seed}: strings, not heads");
        // The heads are out in the light: further from the stem than the leaves are.
        let out = |name: &str| {
            let at = &part(&fruit, name).positions;
            at.iter().map(|p| p[0].hypot(p[2])).sum::<f32>() / at.len() as f32
        };
        assert!(
            out("fruits") > out("leaves"),
            "seed {seed}: heads {:.2} m out, leaves {:.2} m",
            out("fruits"),
            out("leaves")
        );
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [fruit.at_lod(lod), bloom.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// No leaf of a rowan goes through another leaf, and next to none through a branch, a twig
/// or the stalk of a head of berries: one leaf in five thousand may touch wood, most often
/// its own twig with its lowest leaflets, where it lies back along the twig.
#[test]
fn a_rowans_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.25, 0.7] {
            let plant = rowan(seed, |p| p.growth.age = age);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let on_leaf = |patch: &Patch, p: V3| painted(&picture, patch, p);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let all: Vec<&Patch> = blades.iter().chain(&stalks).collect();
            let of = leaf_of(&all);
            let place = format!("seed {seed}, age {age}");
            // Eight triangles to a blade.
            let leaves = blades.len() / 8;
            let touched = std::cell::RefCell::new(std::collections::HashSet::new());
            let hits = cuts(&blades, &others, |i, _, p| {
                let on = on_leaf(&blades[i], p);
                if on {
                    touched.borrow_mut().insert(of[i]);
                }
                on
            });
            let touched = touched.into_inner().len();
            assert!(
                touched * 5000 <= leaves,
                "{place}: wood through {touched} of {leaves} leaves, {:?}",
                hits[0]
            );
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && of[i] != of[j] && on_leaf(&blades[i], p) && on_leaf(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} leaves cross, {:?}",
                hits.len(),
                hits[0]
            );
        }
    }
}

const APPLE: usize = 2;
const CHERRY: usize = 3;
const MAPLE: usize = 4;

/// The leaves of an apple tree keep clear of each other, of its wood and of its fruit: one
/// blade in fifty may cross another. A young tree has its buds closer together, and more do.
#[test]
fn an_apples_leaves_keep_clear_of_each_other_and_of_its_wood() {
    leaves_keep_clear(APPLE, 0.72, [(0.1, 12), (0.35, 30), (0.7, 50)]);
}

/// So do a maple's.
#[test]
fn a_maples_leaves_keep_clear_of_each_other_and_of_its_wood() {
    leaves_keep_clear(MAPLE, 0.72, [(0.1, 12), (0.35, 30), (0.7, 50)]);
}

/// So do a cherry's, once its blossom is over.
#[test]
fn a_cherrys_leaves_keep_clear_of_each_other_and_of_its_wood() {
    leaves_keep_clear(CHERRY, 0.8, [(0.1, 12), (0.35, 30), (0.7, 50)]);
}

/// Checks that one leaf in so many at most goes through another or through wood, at each age.
/// The blade ends at the height `foot` of its picture.
fn leaves_keep_clear(preset: usize, foot: f32, ages: [(f32, usize); 3]) {
    for seed in seeds() {
        for (age, most) in ages {
            let mut spec = aged(PlantKind::Tree, preset, seed, age);
            if let PlantParams::Tree(p) = &mut spec.params {
                p.flowers = false;
            }
            let plant = generate(&spec);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let all: Vec<&Patch> = blades.iter().chain(&stalks).collect();
            let of = leaf_of_a_pair(&all);
            let leaves = of[..blades.len()]
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len();
            // The stalks of a spur meet at its bud: what counts is the blade above them.
            let on_blade =
                |face: &Patch, p: V3| on_picture(face, p)[1] < foot && painted(&picture, face, p);
            let crossed = |others: &[Patch], own: bool| {
                let touched = std::cell::RefCell::new(std::collections::HashSet::new());
                cuts(&blades, others, |i, j, p| {
                    let on = on_blade(&blades[i], p)
                        && (!own || of[i] != of[j] && on_blade(&others[j], p));
                    if on {
                        touched.borrow_mut().insert(of[i]);
                    }
                    false
                });
                touched.into_inner().len()
            };
            for (what, hit) in [
                ("wood or fruit", crossed(&others, false)),
                ("leaves", crossed(&blades, true)),
            ] {
                assert!(
                    hit * most <= leaves,
                    "seed {seed}, age {age}: {what} through {hit} of {leaves} leaves"
                );
            }
        }
    }
}

/// A maple's leaves leave the shoot two by two, one on each side.
#[test]
fn a_maples_leaves_sit_in_pairs() {
    use std::collections::HashMap;
    for seed in seeds() {
        let plant = generate(&aged(PlantKind::Tree, MAPLE, seed, 0.35));
        let (_, blades) = stalks_and_blades(&plant);
        let all: Vec<&Patch> = blades.iter().collect();
        // The middle of the picture's lower edge is where the stalk leaves the shoot, and that
        // of its upper edge is the tip. A leaf in the shade is one flat card.
        let mut ends: HashMap<usize, [Vec<V3>; 2]> = HashMap::new();
        for ((at, uv), leaf) in all.iter().zip(leaf_of_a_pair(&all)) {
            for (at, uv) in at.iter().zip(uv) {
                for (end, y) in [0.0, 1.0].into_iter().enumerate() {
                    let corners = &mut ends.entry(leaf).or_default()[end];
                    if (uv[1] - y).abs() < 1e-3 && !corners.contains(at) {
                        corners.push(*at);
                    }
                }
            }
        }
        let leaves: Vec<(V3, V3)> = ends
            .values()
            .map(|ends| {
                let [tip, foot] = [0, 1].map(|end| {
                    let sum = ends[end].iter().fold([0.0; 3], |sum, &at| add(sum, at));
                    sum.map(|x| x / ends[end].len() as f32)
                });
                (foot, sub(tip, foot))
            })
            .collect();
        let paired = leaves
            .iter()
            .enumerate()
            .filter(|&(i, &(foot, way))| {
                leaves.iter().enumerate().any(|(j, &(other, its))| {
                    let apart = sub(foot, other);
                    i != j
                        && dot(apart, apart) < 0.015f32.powi(2)
                        && dot(way, its) < 0.6 * dot(way, way).sqrt() * dot(its, its).sqrt()
                })
            })
            .count();
        let share = paired as f32 / leaves.len() as f32;
        assert!(
            leaves.len() > 2000 && share > 0.7,
            "seed {seed}: {share:.2} of {} leaves are paired",
            leaves.len()
        );
    }
}

/// The leaves inside a maple and low on it are yellow yet when those in the sun are red.
#[test]
fn a_maple_turns_from_the_outside_in() {
    for seed in seeds() {
        let plant = generate(&aged(PlantKind::Tree, MAPLE, seed, 0.7));
        let middle = |name: &str| {
            let at = &part(&plant, name).positions;
            let n = at.len() as f32;
            let high = at.iter().map(|p| p[1]).sum::<f32>() / n;
            let out = at.iter().map(|p| p[0].hypot(p[2])).sum::<f32>() / n;
            (n, high, out)
        };
        let (sunny, shaded) = (middle("leaves"), middle("shaded leaves"));
        let share = shaded.0 / (sunny.0 + shaded.0);
        assert!(
            (0.1..0.5).contains(&share),
            "seed {seed}: {share:.2} of the leaves are late"
        );
        assert!(
            shaded.1 < sunny.1 - 0.05 * plant.height,
            "seed {seed}: late leaves at {:.1} m, the others at {:.1} m",
            shaded.1,
            sunny.1
        );
    }
}

/// An apple tree bears once it is grown, inside its crown and not on the shoots at its top.
#[test]
fn an_apple_bears_inside_its_crown() {
    for seed in seeds() {
        assert_eq!(
            generate(&aged(PlantKind::Tree, APPLE, seed, 0.1))
                .mass
                .fruits,
            0.0,
            "seed {seed}: a sapling's apples"
        );
        let plant = generate(&aged(PlantKind::Tree, APPLE, seed, 0.7));
        assert!((20.0..90.0).contains(&plant.mass.fruits), "seed {seed}");
        let fruits = &part(&plant, "fruits").positions;
        let high = fruits.iter().filter(|p| p[1] > 0.95 * plant.height).count();
        assert_eq!(high, 0, "seed {seed}: fruit on the topmost shoots");
    }
}

/// A cherry stands in blossom without a leaf, has leaves when the blossom is over, and turns
/// them in autumn.
#[test]
fn a_cherry_blooms_before_its_leaves() {
    use verdant_plants::plant::Season;
    let has = |plant: &Plant, name: &str| plant.parts.iter().any(|p| p.name == name);
    for seed in seeds() {
        let mut spec = PlantSpec::preset(PlantKind::Tree, CHERRY, seed);
        let bloom = generate(&spec);
        assert!(has(&bloom, "flowers") && !has(&bloom, "leaves"));
        assert!(bloom.mass.flowers > 0.0 && bloom.mass.leaves == 0.0);
        spec.params.seasons_mut().season = Season::Autumn;
        let autumn = generate(&spec);
        assert!(has(&autumn, "leaves") && !has(&autumn, "flowers"));
        spec.params.seasons_mut().season = Season::Summer;
        let PlantParams::Tree(p) = &mut spec.params else {
            panic!("a tree")
        };
        p.flowers = false;
        let green = generate(&spec);
        assert!(has(&green, "leaves") && !has(&green, "flowers"));
        assert!(green.mass.leaves > 0.0);
    }
}

/// The bunches of a cherry sit on its thin wood: none on the stem.
#[test]
fn a_cherrys_stem_bears_no_blossom() {
    for seed in seeds() {
        for age in [0.0, 0.35, 0.7, 1.0] {
            let plant = generate(&aged(PlantKind::Tree, CHERRY, seed, age));
            let low = 0.1 * plant.height;
            let on_stem = part(&plant, "flowers")
                .positions
                .iter()
                .filter(|p| p[1] < low && p[0].hypot(p[2]) < 0.05 * plant.height)
                .count();
            assert_eq!(on_stem, 0, "seed {seed}, age {age}");
        }
    }
}

/// A cherry grows broader than it is high.
#[test]
fn a_cherry_grows_broader_than_high() {
    for seed in seeds() {
        for age in [0.7, 1.0] {
            let plant = generate(&aged(PlantKind::Tree, CHERRY, seed, age));
            let at = &part(&plant, "flowers").positions;
            let width = |axis: usize| {
                let ends = at.iter().map(|p| p[axis]);
                ends.clone().fold(f32::MIN, f32::max) - ends.fold(f32::MAX, f32::min)
            };
            let across = 0.5 * (width(0) + width(2));
            assert!(
                (1.1..1.9).contains(&(across / plant.height)),
                "seed {seed}, age {age}: {across:.1} m across, {:.1} m high",
                plant.height
            );
        }
    }
}

/// A rowan starts as a whip without fruit and grows into a round crown on a short stem.
#[test]
fn a_rowan_grows_from_a_whip_to_a_round_crown() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.25, 0.45, 0.7, 1.0]
            .map(|age| generate(&aged(PlantKind::Tree, ROWAN, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > w[0])
                && (0.8..1.6).contains(&heights[0])
                && (9.0..12.0).contains(&heights[4]),
            "seed {seed}: heights {heights:.2?}"
        );
        let leaves: Vec<f32> = grown.iter().map(|p| p.mass.leaves).collect();
        assert!(
            leaves.windows(2).all(|w| w[1] > w[0]),
            "seed {seed}: leaves {leaves:.2?}"
        );
        assert_eq!(grown[0].mass.fruits, 0.0, "seed {seed}: a whip's berries");
        assert!(grown[3].mass.fruits > 20.0 * grown[1].mass.fruits);
        let (mature, old) = (grown[3].triangle_count(), grown[4].triangle_count());
        assert!(
            old < mature * 2,
            "seed {seed}: {old} triangles when old, {mature} when grown"
        );
    }
}

/// The black locust among the tree presets.
const LOCUST: usize = 19;

/// A black locust as its preset stands, changed by `change`.
fn locust(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, LOCUST, seed);
    let PlantParams::Tree(p) = &mut spec.params else {
        panic!("a tree")
    };
    change(p);
    generate(&spec)
}

/// A black locust hangs racemes of flowers from its twigs all over the crown, and
/// bunches of pods in their place when those are switched on. Both are pictures with
/// gaps in them, and both stay on, near and far, in a storm.
#[test]
fn a_black_locust_hangs_racemes_and_pods() {
    for seed in seeds() {
        let bloom = locust(seed, |_| ());
        assert!(bloom.mass.flowers > 0.5 && bloom.mass.fruits == 0.0);
        let pods = locust(seed, |p| (p.flowers, p.fruits) = (false, true));
        assert!(pods.mass.fruits > 0.5 && pods.mass.flowers == 0.0);
        let none = locust(seed, |p| p.raceme = 0.0);
        assert_eq!(
            none.mass.flowers, 0.0,
            "seed {seed}: flowers without racemes"
        );
        // A currant's strings hang from the old wood low in the bush. These hang as
        // high as the leaves do.
        let high = |plant: &Plant, name: &str| {
            let at = &part(plant, name).positions;
            at.iter().map(|p| p[1]).sum::<f32>() / at.len() as f32
        };
        for (plant, name) in [(&bloom, "flowers"), (&pods, "fruits")] {
            let (hung, leaves) = (high(plant, name), high(plant, "leaves"));
            assert!(
                hung > 0.9 * leaves,
                "seed {seed}: {name} at {hung:.2} m, leaves at {leaves:.2} m"
            );
            let spec = &plant
                .parts
                .iter()
                .find(|p| p.name == name)
                .unwrap()
                .material;
            let picture = verdant_plants::texture::render(&spec.texture, 128);
            let covered = picture.rgba.chunks(4).filter(|p| p[3] > 127).count();
            let share = covered as f32 / (128.0 * 128.0);
            assert!(
                picture.masked && (0.1..0.7).contains(&share),
                "seed {seed}: the picture of the {name} covers {share:.2} of its card"
            );
        }
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [bloom.at_lod(lod), pods.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// A black locust's spines stand in pairs at the foot of a leaf, three triangles each.
/// A young tree is armed at most of its leaves, a grown one at few, and only the
/// nearest level of detail draws them.
#[test]
fn a_black_locust_is_armed_when_young() {
    for seed in seeds() {
        let armed = |plant: &Plant| {
            let spines = part(plant, "thorns").triangle_count();
            assert_eq!(spines % 6, 0, "seed {seed}: pairs of three-sided spines");
            // Eight triangles to a blade.
            let blades = stalks_and_blades(plant).1.len() / 8;
            (spines / 6) as f32 / blades as f32
        };
        let young = armed(&locust(seed, |p| p.growth.age = 0.25));
        let grown = locust(seed, |_| ());
        let old = armed(&grown);
        assert!(
            young > 0.5 && old < 0.15 && old > 0.0,
            "seed {seed}: pairs to a leaf, young {young:.2}, grown {old:.2}"
        );
        let far = grown.at_lod(&Lod::levels(lod_count().max(2))[1]);
        assert!(
            far.parts.iter().all(|p| p.name != "thorns"),
            "seed {seed}: spines at the second level of detail"
        );
        let bare = locust(seed, |p| p.organs.thorns.at_leaves = 0.0);
        assert!(bare.parts.iter().all(|p| p.name != "thorns"));
    }
}

/// No leaf of a black locust goes through another leaf, and next to none through a
/// branch or a twig: one leaf in 1 500 may touch wood, or one on a tree with fewer.
#[test]
fn a_black_locusts_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.25, 0.7] {
            let plant = locust(seed, |p| p.growth.age = age);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let on_leaf = |patch: &Patch, p: V3| painted(&picture, patch, p);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin && p.name != "thorns")
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let all: Vec<&Patch> = blades.iter().chain(&stalks).collect();
            let of = leaf_of(&all);
            let place = format!("seed {seed}, age {age}");
            // Eight triangles to a blade.
            let leaves = blades.len() / 8;
            let touched = std::cell::RefCell::new(std::collections::HashSet::new());
            let hits = cuts(&blades, &others, |i, _, p| {
                let on = on_leaf(&blades[i], p);
                if on {
                    touched.borrow_mut().insert(of[i]);
                }
                on
            });
            let touched = touched.into_inner().len();
            assert!(
                touched * 1500 <= leaves.max(1500),
                "{place}: wood through {touched} of {leaves} leaves, {:?}",
                hits[0]
            );
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && of[i] != of[j] && on_leaf(&blades[i], p) && on_leaf(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} leaves cross, {:?}",
                hits.len(),
                hits[0]
            );
        }
    }
}

/// A black locust's racemes hang plumb under the twigs, as they do on the tree: no card
/// leans more than a few degrees. Its limbs turn at every fork (`zigzag`), and the
/// tree is another one without that.
#[test]
fn a_black_locusts_racemes_hang_plumb() {
    for seed in seeds() {
        let plant = locust(seed, |_| ());
        // Four triangles to a raceme.
        let triangles = faces(part(&plant, "flowers"));
        let cards: Vec<&[Patch]> = triangles.chunks(4).collect();
        // The way from the end of a card's picture to its start, by the corners there.
        let plumb = |card: &&[Patch]| {
            let corners = || card.iter().flat_map(|(p, uv)| p.iter().zip(uv));
            let (low, high) = corners().fold((f32::MAX, f32::MIN), |(low, high), (_, uv)| {
                (low.min(uv[1]), high.max(uv[1]))
            });
            let middle = |v: f32| {
                let at: Vec<V3> = corners()
                    .filter(|(_, uv)| (uv[1] - v).abs() < 1e-4)
                    .map(|(p, _)| *p)
                    .collect();
                mul(
                    at.iter().fold([0.0; 3], |sum, p| add(sum, *p)),
                    1.0 / at.len() as f32,
                )
            };
            let along = sub(middle(high), middle(low));
            along[1].abs() / dot(along, along).sqrt().max(1e-12)
        };
        // Within six degrees, but for the few that a twig carried along as it bent
        // under its load: those within twelve.
        let leaning = cards.iter().filter(|c| plumb(c) < 0.9945).count();
        let most = cards.iter().map(plumb).fold(1.0, f32::min);
        assert!(
            cards.len() > 1000 && leaning * 10 <= cards.len() && most > 0.978,
            "seed {seed}: {leaning} of {} racemes lean, the most by {:.1} degrees",
            cards.len(),
            most.acos().to_degrees()
        );
        let straight = locust(seed, |p| p.zigzag = 0.0);
        assert_ne!(
            straight.triangle_count(),
            plant.triangle_count(),
            "seed {seed}: zigzag changes nothing"
        );
    }
}

/// A black locust starts as a whip of two metres without flowers and grows into a
/// loose crown on crooked limbs, over twenty metres tall in old age. It never shrinks.
#[test]
fn a_black_locust_grows_from_a_whip_to_an_open_crown() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.25, 0.45, 0.7, 0.85, 1.0]
            .map(|age| generate(&aged(PlantKind::Tree, LOCUST, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > w[0])
                && (1.5..2.5).contains(&heights[0])
                && (14.0..19.0).contains(&heights[3])
                && (19.0..26.0).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        let leaves: Vec<f32> = grown.iter().map(|p| p.mass.leaves).collect();
        assert!(
            leaves.windows(2).all(|w| w[1] > w[0]),
            "seed {seed}: leaves {leaves:.2?}"
        );
        let triangles: Vec<usize> = grown.iter().map(|p| p.triangle_count()).collect();
        assert!(
            triangles.windows(2).all(|w| w[1] > w[0]) && triangles[5] < triangles[3] * 2,
            "seed {seed}: triangles {triangles:?}"
        );
        assert_eq!(grown[0].mass.flowers, 0.0, "seed {seed}: a whip's flowers");
        assert!(grown[3].mass.flowers > 20.0 * grown[1].mass.flowers);
    }
}

const CHESTNUT: usize = 20;

/// A horse chestnut as its preset stands, changed by `change`.
fn chestnut(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, CHESTNUT, seed);
    let PlantParams::Tree(p) = &mut spec.params else {
        panic!("a tree")
    };
    change(p);
    generate(&spec)
}

/// A horse chestnut stands its panicles upright on the ends of the twigs in the light,
/// above the leaves, and hangs conkers there when those are switched on. Both stay on,
/// near and far, in a storm.
#[test]
fn a_horse_chestnut_stands_candles_on_its_twig_ends() {
    for seed in seeds() {
        let bloom = chestnut(seed, |_| ());
        assert!(bloom.mass.flowers > 0.5 && bloom.mass.fruits == 0.0);
        let conkers = chestnut(seed, |p| (p.flowers, p.fruits) = (false, true));
        assert!(conkers.mass.fruits > 0.5 && conkers.mass.flowers == 0.0);
        // Four triangles to a candle.
        let triangles = faces(part(&bloom, "flowers"));
        let cards: Vec<&[Patch]> = triangles.chunks(4).collect();
        // How steeply a card's picture rises from its start to its end.
        let rise = |card: &&[Patch]| {
            let corners = || card.iter().flat_map(|(p, uv)| p.iter().zip(uv));
            let (low, high) = corners().fold((f32::MAX, f32::MIN), |(low, high), (_, uv)| {
                (low.min(uv[1]), high.max(uv[1]))
            });
            let middle = |v: f32| {
                let at: Vec<V3> = corners()
                    .filter(|(_, uv)| (uv[1] - v).abs() < 1e-4)
                    .map(|(p, _)| *p)
                    .collect();
                mul(
                    at.iter().fold([0.0; 3], |sum, p| add(sum, *p)),
                    1.0 / at.len() as f32,
                )
            };
            let along = sub(middle(high), middle(low));
            along[1] / dot(along, along).sqrt().max(1e-12)
        };
        // Within thirty degrees of plumb, but for the few that a twig carried along as
        // it bent: none of them below forty-five.
        let leaning = cards.iter().filter(|c| rise(c) < 0.866).count();
        let least = cards.iter().map(rise).fold(1.0, f32::min);
        assert!(
            cards.len() > 400 && leaning * 20 <= cards.len() && least > 0.7,
            "seed {seed}: {leaning} of {} candles lean, the most by {:.1} degrees",
            cards.len(),
            least.acos().to_degrees()
        );
        let high = |plant: &Plant, name: &str| {
            let at = &part(plant, name).positions;
            at.iter().map(|p| p[1]).sum::<f32>() / at.len() as f32
        };
        let (candles, leaves) = (high(&bloom, "flowers"), high(&bloom, "leaves"));
        assert!(
            candles > leaves,
            "seed {seed}: candles at {candles:.2} m, leaves at {leaves:.2} m"
        );
        let picture = verdant_plants::texture::render(
            &bloom
                .parts
                .iter()
                .find(|p| p.name == "flowers")
                .unwrap()
                .material
                .texture,
            128,
        );
        let covered = picture.rgba.chunks(4).filter(|p| p[3] > 127).count();
        let share = covered as f32 / (128.0 * 128.0);
        assert!(
            picture.masked && (0.1..0.7).contains(&share),
            "seed {seed}: the picture of a candle covers {share:.2} of its card"
        );
        for (level, lod) in Lod::levels(lod_count()).iter().enumerate() {
            for plant in [bloom.at_lod(lod), conkers.at_lod(lod)] {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(&plant, strength, time);
                    assert!(
                        floating.is_empty(),
                        "seed {seed}, level {level}, wind {strength}: {floating:?}"
                    );
                }
            }
        }
    }
}

/// No leaf of a horse chestnut goes through another leaf, and few through a branch or
/// a twig: one leaf in 300 may touch wood, or one on a tree with fewer.
#[test]
fn a_horse_chestnuts_leaves_cut_through_nothing() {
    for seed in seeds() {
        for age in [0.25, 0.7] {
            let plant = chestnut(seed, |p| p.growth.age = age);
            let leaf = plant.parts.iter().find(|p| p.name == "leaves");
            let picture =
                verdant_plants::texture::render(&leaf.expect("leaves").material.texture, 512);
            let on_leaf = |patch: &Patch, p: V3| painted(&picture, patch, p);
            let others: Vec<Patch> = plant
                .parts
                .iter()
                .filter(|p| !p.material.thin)
                .flat_map(|p| faces(&p.mesh))
                .collect();
            let (stalks, blades) = stalks_and_blades(&plant);
            let all: Vec<&Patch> = blades.iter().chain(&stalks).collect();
            let of = leaf_of(&all);
            let place = format!("seed {seed}, age {age}");
            // Eight triangles to a blade.
            let leaves = blades.len() / 8;
            let touched = std::cell::RefCell::new(std::collections::HashSet::new());
            let hits = cuts(&blades, &others, |i, _, p| {
                let on = on_leaf(&blades[i], p);
                if on {
                    touched.borrow_mut().insert(of[i]);
                }
                on
            });
            let touched = touched.into_inner().len();
            assert!(
                touched * 300 <= leaves.max(300),
                "{place}: wood through {touched} of {leaves} leaves, {:?}",
                hits[0]
            );
            let hits = cuts(&blades, &blades, |i, j, p| {
                i < j && of[i] != of[j] && on_leaf(&blades[i], p) && on_leaf(&blades[j], p)
            });
            assert!(
                hits.is_empty(),
                "{place}: {} leaves cross, {:?}",
                hits.len(),
                hits[0]
            );
        }
    }
}

/// A horse chestnut starts as a whip of two metres without flowers, taller than wide
/// while young, and grows into a dome as wide as it is tall, some twenty metres high in
/// old age. It never shrinks, and its leaves are largest on the young tree.
#[test]
fn a_horse_chestnut_grows_from_a_whip_to_a_dome() {
    for seed in [1, 7, 23] {
        let grown: Vec<Plant> = [0.0, 0.25, 0.45, 0.7, 0.85, 1.0]
            .map(|age| generate(&aged(PlantKind::Tree, CHESTNUT, seed, age)))
            .into();
        let heights: Vec<f32> = grown.iter().map(|p| p.height).collect();
        assert!(
            heights.windows(2).all(|w| w[1] > w[0])
                && (1.5..3.0).contains(&heights[0])
                && (11.5..16.5).contains(&heights[3])
                && (17.0..24.0).contains(&heights[5]),
            "seed {seed}: heights {heights:.2?}"
        );
        let leaves: Vec<f32> = grown.iter().map(|p| p.mass.leaves).collect();
        assert!(
            leaves.windows(2).all(|w| w[1] > w[0]),
            "seed {seed}: leaves {leaves:.2?}"
        );
        let triangles: Vec<usize> = grown.iter().map(|p| p.triangle_count()).collect();
        assert!(
            triangles.windows(2).all(|w| w[1] > w[0]) && triangles[5] < triangles[3] * 2,
            "seed {seed}: triangles {triangles:?}"
        );
        // The crown's width, the mean of its two spans.
        let wide = |plant: &Plant| {
            let at = &part(plant, "leaves").positions;
            let span = |k: usize| {
                let (low, high) = at.iter().fold((f32::MAX, f32::MIN), |(low, high), p| {
                    (low.min(p[k]), high.max(p[k]))
                });
                high - low
            };
            (span(0) + span(2)) / 2.0
        };
        let widths: Vec<f32> = grown.iter().map(wide).collect();
        assert!(
            widths.windows(2).all(|w| w[1] > w[0])
                && widths[1] < 0.95 * heights[1]
                && widths[3] > 0.85 * heights[3]
                && widths[5] > 0.8 * heights[5],
            "seed {seed}: widths {widths:.2?}, heights {heights:.2?}"
        );
        assert_eq!(grown[0].mass.flowers, 0.0, "seed {seed}: a whip's flowers");
        assert!(grown[3].mass.flowers > 20.0 * grown[1].mass.flowers);
        // A blade is eight triangles, so leaf mass to a blade tells its size.
        let blade =
            |plant: &Plant| plant.mass.leaves / (stalks_and_blades(plant).1.len() / 8) as f32;
        assert!(
            blade(&grown[1]) > blade(&grown[3]) && blade(&grown[3]) > blade(&grown[5]),
            "seed {seed}: leaves do not shrink with age"
        );
    }
}

/// The ends of a horse chestnut's outer branches turn up (`upturn`), so its leaves
/// stand higher with that than without, and its last twigs are stout (`twig_radius`).
#[test]
fn a_horse_chestnuts_branch_ends_turn_up() {
    for seed in seeds() {
        let high = |plant: &Plant| {
            let at = &part(plant, "leaves").positions;
            at.iter().map(|p| p[1]).sum::<f32>() / at.len() as f32
        };
        let (turned, level) = (
            high(&chestnut(seed, |_| ())),
            high(&chestnut(seed, |p| p.upturn = 0.0)),
        );
        assert!(
            turned > level + 0.04,
            "seed {seed}: leaves at {turned:.2} m, {level:.2} m without the turn"
        );
        let wood = |plant: &Plant| plant.mass.wood;
        assert!(
            wood(&chestnut(seed, |_| ())) > wood(&chestnut(seed, |p| p.twig_radius = 0.0)),
            "seed {seed}: thin twigs weigh as much"
        );
    }
}

const BIRCH: usize = 1;

/// A birch as its preset stands, changed by `change`.
fn birch(seed: u32, change: impl Fn(&mut verdant_plants::plant::WoodyParams)) -> Plant {
    let mut spec = PlantSpec::preset(PlantKind::Tree, BIRCH, seed);
    let PlantParams::Tree(p) = &mut spec.params else {
        panic!("a tree")
    };
    change(p);
    generate(&spec)
}

/// A birch rules its limbs (`apical`): at every age the wood in the top twentieth of the
/// tree is the leader and its own short shoots, close about the stem's axis.
#[test]
fn a_birchs_leader_stands_above_its_limbs() {
    for seed in seeds() {
        for age in [0.2, 0.45, 0.7, 1.0] {
            let birch = generate(&aged(PlantKind::Tree, BIRCH, seed, age));
            let wood = birch.parts.iter().filter(|p| p.name.ends_with("bark"));
            let wood: Vec<_> = wood.flat_map(|p| &p.mesh.positions).collect();
            let top = wood.iter().map(|p| p[1]).fold(0.0f32, f32::max);
            let reach = |from: f32| {
                let above = wood.iter().filter(|p| p[1] > from * top);
                above.map(|p| p[0].hypot(p[2])).fold(0.0f32, f32::max)
            };
            assert!(
                reach(0.95) < 0.35 * reach(0.0),
                "seed {seed}, age {age}: the top is {:.2} m wide, the crown {:.2} m",
                reach(0.95),
                reach(0.0)
            );
        }
    }
}

/// The last shoots of a birch hang (`hang`): half the length of its twigs is plumb, a
/// quarter without that.
#[test]
fn a_birchs_last_shoots_hang() {
    for seed in seeds() {
        // The long edges of a twig's triangles run along it.
        let plumb = |plant: &Plant| {
            let twigs = part(plant, "twigs");
            let (mut plumb, mut all) = (0.0f32, 0.0f32);
            for t in twigs.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|k| glam::Vec3::from_array(twigs.positions[t[k] as usize]));
                let edges = [b - a, c - b, a - c].into_iter();
                let long = edges
                    .max_by(|x, y| x.length().total_cmp(&y.length()))
                    .unwrap();
                all += long.length();
                if long.y.abs() > 0.9 * long.length() {
                    plumb += long.length();
                }
            }
            plumb / all
        };
        let (hung, stood) = (
            plumb(&birch(seed, |_| ())),
            plumb(&birch(seed, |p| p.hang = 0.0)),
        );
        assert!(
            hung > 0.5 && stood < 0.35,
            "seed {seed}: {hung:.2} of the twigs hang, {stood:.2} without"
        );
    }
}

const WILLOW: usize = 5;

/// A weeping willow's shoots hang as a curtain (`curtain`) from limbs that arch: at every
/// age most of the length of its twigs is plumb, and no twig or leaf goes into the ground.
/// From half its size on, the curtain comes down to within a quarter of the tree's height.
#[test]
fn a_willows_curtain_hangs_to_just_above_the_ground() {
    for seed in seeds() {
        for age in [0.2, 0.38, 0.45, 0.7, 1.0] {
            let willow = generate(&aged(PlantKind::Tree, WILLOW, seed, age));
            let twigs = part(&willow, "twigs");
            let (mut plumb, mut all) = (0.0f32, 0.0f32);
            for t in twigs.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|k| glam::Vec3::from_array(twigs.positions[t[k] as usize]));
                let edges = [b - a, c - b, a - c].into_iter();
                let long = edges
                    .max_by(|x, y| x.length().total_cmp(&y.length()))
                    .unwrap();
                all += long.length();
                if long.y.abs() > 0.9 * long.length() {
                    plumb += long.length();
                }
            }
            let least = if age < 0.4 { 0.4 } else { 0.6 };
            assert!(
                plumb > least * all,
                "seed {seed}, age {age}: {:.2} of the twigs hang",
                plumb / all
            );
            let foot = |name: &str| {
                let at = part(&willow, name).positions.iter().map(|p| p[1]);
                at.fold(f32::MAX, f32::min)
            };
            let (twig, leaf) = (foot("twigs"), foot("leaves"));
            assert!(
                twig > 0.0 && leaf > -0.05,
                "seed {seed}, age {age}: a twig at {twig:.2} m, a leaf at {leaf:.2} m"
            );
            assert!(
                age < 0.3 || leaf < 0.25 * willow.height,
                "seed {seed}, age {age}: the curtain ends {leaf:.2} m up"
            );
        }
    }
}

/// The middle of a willow's crown stands above its limbs: the highest wood is near the
/// middle, and what reaches into the top twentieth of the tree is narrow against the crown.
#[test]
fn a_willows_leader_stands_above_its_limbs() {
    for seed in seeds() {
        for age in [0.2, 0.35, 0.45, 0.7, 1.0] {
            let willow = generate(&aged(PlantKind::Tree, WILLOW, seed, age));
            let wood = willow.parts.iter().filter(|p| p.name.ends_with("bark"));
            let wood: Vec<_> = wood.flat_map(|p| &p.mesh.positions).collect();
            let top = wood.iter().map(|p| p[1]).fold(0.0f32, f32::max);
            // The stem may lean, so not from the foot of the tree.
            let width = |from: f32| {
                let above = wood.iter().filter(|p| p[1] > from * top);
                let (low, high) = above.fold(([f32::MAX; 2], [f32::MIN; 2]), |(low, high), p| {
                    (
                        [low[0].min(p[0]), low[1].min(p[2])],
                        [high[0].max(p[0]), high[1].max(p[2])],
                    )
                });
                (high[0] - low[0]).max(high[1] - low[1])
            };
            assert!(
                width(0.95) < 0.6 * width(0.0),
                "seed {seed}, age {age}: the top is {:.2} m wide, the crown {:.2} m",
                width(0.95),
                width(0.0)
            );
            let middle = |axis: usize| {
                let low = wood.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
                let high = wood.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
                0.5 * (low + high)
            };
            let highest = wood.iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
            let off = (highest[0] - middle(0)).hypot(highest[2] - middle(2));
            assert!(
                off < 0.3 * width(0.0),
                "seed {seed}, age {age}: the top stands {off:.2} m from the middle"
            );
        }
    }
}

/// A grown willow's trunk parts low into a few heavy limbs that spread (`parted`), a young
/// one keeps one leader: at half the height the thick wood stands within a small circle on
/// the young tree and well apart on the grown one.
#[test]
fn a_grown_willows_trunk_parts_into_its_limbs() {
    for seed in seeds() {
        let spread = |age: f32| {
            let willow = generate(&aged(PlantKind::Tree, WILLOW, seed, age));
            let near = 0.45 * willow.height..0.55 * willow.height;
            let bark = &part(&willow, "bark").positions;
            let at: Vec<_> = bark.iter().filter(|p| near.contains(&p[1])).collect();
            let width = |axis: usize| {
                let low = at.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
                let high = at.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
                (high - low).max(0.0)
            };
            width(0).max(width(2)) / willow.height
        };
        let (young, grown) = (spread(0.3), spread(0.7));
        assert!(
            young < 0.1 && grown > 0.25,
            "seed {seed}: the thick wood spreads {young:.2} of the height at 0.3, {grown:.2} grown"
        );
    }
}

/// The skins of a birch's stem: brown but for its foot on a sapling, white up to its top
/// when grown, and cork at the foot when old. The bands overlap, so the stem has no gap.
#[test]
fn a_birch_turns_white_and_then_dark_at_its_foot() {
    for seed in seeds() {
        // From where to where each skin goes on the stem and the limbs beside it.
        let skins = |age: f32| {
            let birch = generate(&aged(PlantKind::Tree, BIRCH, seed, age));
            ["old bark", "bark", "young bark"].map(|name| {
                let part = birch.parts.iter().find(|p| p.name == name)?;
                let at = part.mesh.positions.iter();
                let near = at.filter(|p| p[0].hypot(p[2]) < 0.6).map(|p| p[1]);
                Some(near.fold((f32::MAX, 0.0f32), |(low, high), y| {
                    (low.min(y), high.max(y))
                }))
            })
        };
        let [cork, white, brown] = skins(0.0);
        let (white, brown) = (white.unwrap(), brown.unwrap());
        assert!(cork.is_none(), "seed {seed}: cork on a sapling");
        assert!(
            brown.0 < white.1 && white.1 < 0.25 * brown.1,
            "seed {seed}: a sapling is white from {white:?}, brown {brown:?}"
        );
        let [cork, white, _] = skins(1.0);
        let (cork, white) = (cork.unwrap(), white.unwrap());
        assert!(
            cork.0 <= 0.0 && white.0 < cork.1 && cork.1 < 0.2 * white.1,
            "seed {seed}: an old birch has cork {cork:?} and white bark {white:?}"
        );
    }
}

/// A twig end bears one kind of head, and the part they are drawn in has one picture:
/// a rowan that is given candles as well is the rowan it was.
#[test]
fn a_twig_end_bears_one_kind_of_head() {
    for seed in seeds() {
        let plain = rowan(seed, |_| ());
        let both = rowan(seed, |p| p.candle = 0.2);
        assert_eq!(
            (both.triangle_count(), both.mass.fruits),
            (plain.triangle_count(), plain.mass.fruits),
            "seed {seed}: candles on a rowan's heads"
        );
    }
}

/// The heads and candles at the twig ends stay where they are when the plant is drawn
/// without its leaves, as the panicles of a bramble do: on the twigs that had the light
/// to keep a leaf.
#[test]
fn heads_stay_on_a_plant_drawn_without_its_leaves() {
    for seed in seeds() {
        let bloom = chestnut(seed, |_| ());
        let bare = chestnut(seed, |p| p.leaves = false);
        assert!(
            bare.mass.leaves == 0.0 && bare.mass.flowers > 0.5 * bloom.mass.flowers,
            "seed {seed}: {:.2} kg of candles without leaves, {:.2} kg with",
            bare.mass.flowers,
            bloom.mass.flowers
        );
        let conkers = chestnut(seed, |p| {
            (p.leaves, p.flowers, p.fruits) = (false, false, true)
        });
        assert!(
            conkers.mass.fruits > 0.5,
            "seed {seed}: {:.2} kg of conkers without leaves",
            conkers.mass.fruits
        );
        // A rowan that keeps its shaded twigs, and so has no other use for its leaves'
        // places.
        let berries = rowan(seed, |p| (p.leaves, p.shed) = (false, 0.05));
        assert!(
            berries.mass.leaves == 0.0 && berries.mass.fruits > 5.0,
            "seed {seed}: {:.2} kg of berries without leaves",
            berries.mass.fruits
        );
        for plant in [&bare, &conkers, &berries] {
            let floating = floating_parts(plant, 2.5, 1.7);
            assert!(floating.is_empty(), "seed {seed}: {floating:?}");
        }
    }
}

/// Every preset of every kind in `season`, at every level of `levels` (summer first).
fn in_season(
    kind: PlantKind,
    preset: usize,
    seed: u32,
    season: verdant_plants::plant::Season,
    levels: &[Lod],
) -> Vec<Plant> {
    let mut spec = PlantSpec::preset(kind, preset, seed);
    spec.params.seasons_mut().season = season;
    let full = generate(&spec);
    levels.iter().map(|lod| full.at_lod(lod)).collect()
}

#[test]
fn seasons_change_colours_and_take_parts_off_never_the_shape() {
    use verdant_plants::plant::{LeafHabit, Season};
    let mut failures = Vec::new();
    for kind in PlantKind::ALL {
        // Voxels for the kinds that have them, on their last level; cards before it.
        let levels = Lod::levels_for(4, true, kind.has_cards());
        for (i, name) in kind.presets().iter().enumerate() {
            let summer = in_season(kind, i, 7, Season::Summer, &levels);
            let params = PlantSpec::preset(kind, i, 7).params;
            let habit = params.seasons().habit.of(kind);
            // In blossom before its leaves: summer shows none, and autumn brings them.
            let late = |name: &str| params.blooms_bare() && name == "leaves";
            for season in [Season::Autumn, Season::Winter] {
                let other = in_season(kind, i, 7, season, &levels);
                for (level, (s, o)) in summer.iter().zip(&other).enumerate() {
                    let what = format!("{} / {name} / {season:?} / level {level}", kind.label());
                    // Every part that stays is the summer one's, in the same order.
                    let mut next = 0;
                    for part in o.parts.iter().filter(|p| !late(p.name)) {
                        match (next..s.parts.len()).find(|&j| {
                            s.parts[j].name == part.name
                                && s.parts[j].mesh.same_vertices(&part.mesh)
                        }) {
                            Some(j) => next = j + 1,
                            None => failures.push(format!("{what}: '{}' moved", part.name)),
                        }
                    }
                    let names = |p: &Plant| p.parts.iter().map(|p| p.name).collect::<Vec<_>>();
                    // Autumn takes only the blossoms off, and the stalks of single
                    // ones with them; an evergreen nothing.
                    let kept = |p: &Plant| {
                        p.parts
                            .iter()
                            .map(|p| p.name)
                            .filter(|n| {
                                !late(n)
                                    && (habit == LeafHabit::Evergreen
                                        || !matches!(
                                            *n,
                                            "flowers"
                                                | "umbels"
                                                | "petals"
                                                | "centres"
                                                | "flower stalks"
                                        ))
                            })
                            .collect::<Vec<_>>()
                    };
                    let autumn_or_evergreen =
                        season == Season::Autumn || habit == LeafHabit::Evergreen;
                    if autumn_or_evergreen && kept(o) != kept(s) {
                        failures.push(format!(
                            "{what}: parts {:?} became {:?}",
                            names(s),
                            names(o)
                        ));
                    }
                    if habit == LeafHabit::Evergreen
                        && s.parts
                            .iter()
                            .zip(&o.parts)
                            .any(|(a, b)| a.material.texture != b.material.texture)
                    {
                        failures.push(format!("{what}: an evergreen changed colour"));
                    }
                    let blossoms = ["flowers", "umbels", "petals", "centres"];
                    if habit != LeafHabit::Evergreen
                        && let Some(left) = names(o).into_iter().find(|n| blossoms.contains(n))
                    {
                        failures.push(format!("{what}: blossoms over, but '{left}' is left"));
                    }
                    // Voxels stand for the small branches too: they stay in every season.
                    if names(s).contains(&"voxels") && !names(o).contains(&"voxels") {
                        failures.push(format!("{what}: the voxels went"));
                    }
                    if season == Season::Winter && habit == LeafHabit::Deciduous {
                        let fallen = [
                            "leaves",
                            "shaded leaves",
                            "yellowing leaves",
                            "dead leaves",
                            "needles",
                            "dead needles",
                        ];
                        let left: Vec<_> = names(o)
                            .into_iter()
                            .filter(|n| fallen.contains(n))
                            .collect();
                        if !left.is_empty() {
                            failures.push(format!("{what}: bare, but still has {left:?}"));
                        }
                        let stays = PlantSpec::preset(kind, i, 7).params.seasons().fruit_stays;
                        let had = names(s).contains(&"fruits");
                        if had && names(o).contains(&"fruits") != stays {
                            failures.push(format!(
                                "{what}: fruit should {}",
                                if stays { "stay" } else { "fall" }
                            ));
                        }
                    }
                    // Herbs stand on dry in winter: what stays of their leaves is
                    // another colour.
                    if season == Season::Winter && habit == LeafHabit::Withering {
                        for part in &o.parts {
                            let dries =
                                matches!(part.name, "leaves" | "blades" | "fronds" | "stems");
                            let summer = s.parts.iter().find(|p| p.name == part.name);
                            if dries
                                && summer
                                    .is_some_and(|p| p.material.texture == part.material.texture)
                            {
                                failures.push(format!("{what}: '{}' did not dry", part.name));
                            }
                        }
                    }
                }
                // Autumn turns the leaves of every plant that is not evergreen.
                if season == Season::Autumn
                    && habit != LeafHabit::Evergreen
                    && let Some(green) = summer[0]
                        .parts
                        .iter()
                        .find(|p| matches!(p.name, "leaves" | "needles" | "blades" | "fronds"))
                    && other[0]
                        .parts
                        .iter()
                        .find(|p| p.name == green.name)
                        .is_none_or(|turned| turned.material.texture == green.material.texture)
                {
                    failures.push(format!(
                        "{} / {name}: autumn left the leaves green",
                        kind.label()
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn bare_plants_hold_together() {
    use verdant_plants::plant::Season;
    // Cards on the levels before the last, voxels on the last.
    let levels = Lod::levels_for(4, true, true);
    let mut failures = Vec::new();
    for kind in [PlantKind::Tree, PlantKind::Bush, PlantKind::Conifer] {
        for i in 0..kind.presets().len() {
            for (level, plant) in in_season(kind, i, 7, Season::Winter, &levels)
                .iter()
                .enumerate()
            {
                for (strength, time) in [(0.0, 0.0), (2.5, 1.7)] {
                    let floating = floating_parts(plant, strength, time);
                    if !floating.is_empty() {
                        failures.push(format!(
                            "{} / {} / level {level}, wind {strength}: {floating:?}",
                            kind.label(),
                            kind.presets()[i]
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn seasons_share_one_buffer() {
    // The cherry shows its leaves from autumn on: in summer it stands in blossom.
    for (preset, name, in_leaf) in [
        (0, "oak", ["summer", "autumn"].as_slice()),
        (CHERRY, "cherry", &["autumn"]),
    ] {
        seasons_share(preset, name, in_leaf);
    }
}

/// Checks the season export of a tree preset, which has leaves in the seasons `in_leaf`.
fn seasons_share(preset: usize, name: &str, in_leaf: &[&str]) {
    let dir = scratch(&format!("seasons_{name}"));
    let spec = PlantSpec::preset(PlantKind::Tree, preset, 1);
    let options = ExportOptions {
        lods: 3,
        cards: true,
        texture_size: 64,
        ..ExportOptions::default()
    };
    let written = verdant_plants::export::write_seasons(&spec, &dir, name, &options).unwrap();
    let buffer = format!("{name}.bin");
    let bin = std::fs::read(dir.join(&buffer)).unwrap();
    let mut accessors = None;
    for season in ["summer", "autumn", "winter"] {
        let path = dir.join(format!("{name}_{season}.gltf"));
        assert!(written.contains(&path));
        let root: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(root["buffers"][0]["uri"], buffer.as_str());
        assert_eq!(root["buffers"][0]["byteLength"], bin.len());
        // One set of accessors into one buffer for every season.
        match &accessors {
            None => accessors = Some(root["accessors"].clone()),
            Some(a) => assert_eq!(*a, root["accessors"], "{season}"),
        }
        for image in root["images"].as_array().unwrap() {
            assert!(dir.join(image["uri"].as_str().unwrap()).exists());
        }
        let leaves = root["meshes"][0]["primitives"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| {
                root["materials"][p["material"].as_u64().unwrap() as usize]["name"] == "leaves"
            })
            .count();
        assert_eq!(
            leaves,
            usize::from(in_leaf.contains(&season)),
            "{name}, {season}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The hedge presets: index and name.
fn hedges() -> Vec<(usize, &'static str)> {
    PlantKind::Bush
        .presets()
        .iter()
        .enumerate()
        .filter(
            |(i, _)| match PlantSpec::preset(PlantKind::Bush, *i, 1).params {
                PlantParams::Bush(p) => p.clip.on(),
                _ => false,
            },
        )
        .map(|(i, name)| (i, *name))
        .collect()
}

#[test]
fn a_hedge_is_clipped_to_one_body() {
    let found = hedges();
    assert!(found.len() >= 2, "{found:?}");
    for (i, name) in found {
        for seed in seeds() {
            let spec = PlantSpec::preset(PlantKind::Bush, i, seed);
            let PlantParams::Bush(p) = &spec.params else {
                unreachable!()
            };
            let (length, height, clip) = (p.clip.length, p.height, p.clip);
            // Half the width across the row at height `y`, as the body narrows.
            let across =
                |y: f32| clip.width * 0.5 * (1.0 - clip.batter * (y / height).clamp(0.0, 1.0));
            let plant = generate(&spec);
            // The wood stays inside the body; the leaves on the cut shoots reach out
            // over it by no more than a leaf.
            for part in &plant.parts {
                let reach = if part.name.contains("leaves") {
                    p.leaf_size * 1.2
                } else {
                    0.02
                };
                for v in &part.mesh.positions {
                    assert!(
                        v[0].abs() <= length * 0.5 + reach
                            && v[2].abs() <= across(v[1]) + reach
                            && v[1] <= height + reach,
                        "{name} seed {seed}: {} at {v:?} is outside the hedge",
                        part.name
                    );
                    // Leaves stand upright on the sides and lie flat at the foot.
                    assert!(
                        v[1] > -0.05,
                        "{name} seed {seed}: {} at {v:?} is under the ground",
                        part.name
                    );
                }
            }
            // A lower level grows its leaves to cover for the rest, never far out of
            // the body.
            for (_, level) in generate_lods(&spec, 4).iter().skip(1) {
                for part in level.parts.iter().filter(|p| p.name.contains("leaves")) {
                    let reach = p.leaf_size * 2.0;
                    for v in &part.mesh.positions {
                        assert!(
                            v[0].abs() <= length * 0.5 + reach
                                && v[2].abs() <= across(v[1]) + reach
                                && v[1] <= height + reach,
                            "{name} seed {seed}: a lower level's leaf at {v:?} is outside"
                        );
                    }
                }
            }
            // It is one body, not a row of bushes: leaves cover both sides and the top
            // in cells of 20 cm, near the surface.
            let leaves = part(&plant, "leaves");
            let cell = 0.2;
            let (nx, ny, nz) = (
                ((length - 0.5) / cell) as usize,
                ((height * 0.75) / cell) as usize,
                ((across(height) * 2.0 - 0.2) / cell).max(1.0) as usize,
            );
            let mut sides = [vec![false; nx * ny], vec![false; nx * ny]];
            let mut top = vec![false; nx * nz];
            for v in &leaves.positions {
                let x = ((v[0] + length * 0.5 - 0.25) / cell).floor();
                if x < 0.0 || x >= nx as f32 {
                    continue;
                }
                let y = ((v[1] - height * 0.2) / cell).floor();
                if y >= 0.0 && y < ny as f32 && v[2].abs() > across(v[1]) - 0.25 {
                    let side = usize::from(v[2] > 0.0);
                    sides[side][y as usize * nx + x as usize] = true;
                }
                // The band along the top is centred on the row.
                let z = ((v[2] + nz as f32 * cell * 0.5) / cell).floor();
                if z >= 0.0 && z < nz as f32 && v[1] > height - 0.25 {
                    top[z as usize * nx + x as usize] = true;
                }
            }
            let share = |cells: &[bool]| {
                cells.iter().filter(|&&c| c).count() as f32 / cells.len().max(1) as f32
            };
            for (what, cells) in [
                ("one side", &sides[0]),
                ("the other side", &sides[1]),
                ("the top", &top),
            ] {
                assert!(
                    share(cells) > 0.9,
                    "{name} seed {seed}: {what} is covered in {:.0}% of its cells",
                    share(cells) * 100.0
                );
            }
        }
    }
}

#[test]
fn a_young_hedge_is_lower_and_narrower() {
    for (i, name) in hedges() {
        let young = generate(&aged(PlantKind::Bush, i, 7, 0.1));
        let grown = generate(&PlantSpec::preset(PlantKind::Bush, i, 7));
        let width = |plant: &Plant| {
            plant
                .parts
                .iter()
                .flat_map(|p| &p.mesh.positions)
                .map(|v| v[2].abs())
                .fold(0.0f32, f32::max)
        };
        assert!(young.height < grown.height * 0.75, "{name}");
        assert!(width(&young) < width(&grown), "{name}");
        // The row is planted all at once: as long young as grown.
        let long = |plant: &Plant| {
            plant
                .parts
                .iter()
                .filter(|p| p.name == "bark")
                .flat_map(|p| &p.mesh.positions)
                .map(|v| v[0].abs())
                .fold(0.0f32, f32::max)
        };
        assert!(long(&young) > long(&grown) * 0.8, "{name}");
    }
}

#[test]
fn files_from_before_hedges_grow_what_they_did() {
    let spec = PlantSpec::preset(PlantKind::Bush, 1, 7);
    let mut json: serde_json::Value = serde_json::from_str(&spec.to_json()).unwrap();
    let params = json["params"]["Bush"].as_object_mut().unwrap();
    assert!(params.remove("clip").is_some());
    let old = PlantSpec::from_json(&json.to_string()).unwrap();
    assert_eq!(old, spec);
    assert!(same(&generate(&old), &generate(&spec)));
    // Part of the clip is enough: the rest is as by default.
    json["params"]["Bush"]["clip"] = serde_json::json!({ "shape": "hedge", "width": 1.5 });
    let PlantParams::Bush(p) = PlantSpec::from_json(&json.to_string()).unwrap().params else {
        panic!("a bush")
    };
    assert!(p.clip.on());
    assert_eq!(p.clip.width, 1.5);
    assert_eq!(p.clip.length, verdant_plants::plant::Clip::default().length);
}

/// The preset of `kind` whose name has `word` in it, grown from `seed`.
fn preset_named(kind: PlantKind, word: &str, seed: u32) -> Plant {
    let index = kind
        .presets()
        .iter()
        .position(|name| name.to_lowercase().contains(word))
        .unwrap_or_else(|| panic!("no {word} among the presets of {}", kind.label()));
    generate(&PlantSpec::preset(kind, index, seed))
}

/// Plants of every build the wind tells apart: with limbs and without, tall and small.
fn wind_plants() -> Vec<(&'static str, Plant)> {
    vec![
        ("willow", preset_named(PlantKind::Tree, "willow", 7)),
        ("hazel", preset_named(PlantKind::Bush, "hazel", 7)),
        ("spruce", preset_named(PlantKind::Conifer, "spruce", 7)),
        ("coconut palm", preset_named(PlantKind::Palm, "coconut", 7)),
        (
            "meadow grass",
            preset_named(PlantKind::Grass, "meadow grass", 7),
        ),
        ("tulip", preset_named(PlantKind::Flower, "tulip", 7)),
    ]
}

fn vec3(v: V3) -> glam::Vec3 {
    glam::Vec3::from_array(v)
}

#[test]
fn the_library_wind_is_the_wind_of_these_tests() {
    use verdant_plants::wind::{self, Wind};
    // The wind `wind_offset` above blows: along +X over a plant at the origin.
    let blows = |strength: f32| Wind {
        direction: 0.0,
        strength,
        gust: 0.5,
        gust_scale: 0.35,
        gust_speed: 1.2,
    };
    for (name, plant) in wind_plants() {
        let near = 1e-5 + plant.height * 2e-6;
        for (strength, time) in [(0.0, 0.3), (1.0, 0.0), (1.0, 2.9), (2.5, 1.7), (2.5, 4.3)] {
            for part in &plant.parts {
                let m = &part.mesh;
                for i in (0..m.positions.len()).step_by(7) {
                    let here = wind_offset(
                        &plant,
                        m.positions[i],
                        m.normals[i],
                        m.wind[i],
                        m.limb[i],
                        strength,
                        time,
                    );
                    let there = wind::offset(
                        &blows(strength),
                        &plant.wind,
                        plant.height,
                        glam::Vec3::ZERO,
                        vec3(m.positions[i]),
                        vec3(m.normals[i]),
                        m.wind[i],
                        m.limb[i],
                        time,
                    );
                    assert!(
                        (there - vec3(here)).length() <= near,
                        "{name}, {} vertex {i}, wind {strength} at {time} s: {there} and {here:?}",
                        part.name
                    );
                }
            }
        }
    }
}

#[test]
fn packed_wind_values_move_a_vertex_as_its_weights_do() {
    use verdant_plants::wind::{self, Moment, Wind};
    let origin = glam::Vec3::new(12.5, 0.0, -31.0);
    for (name, plant) in wind_plants() {
        let near = 2e-5 + plant.height * 4e-6;
        for (strength, time) in [(0.0, 0.3), (0.6, 1.1), (1.0, 2.9), (3.0, 4.3)] {
            let moment = Moment::new(
                &Wind {
                    strength,
                    ..Wind::default()
                },
                origin,
                time,
            );
            for part in &plant.parts {
                let m = &part.mesh;
                for i in (0..m.positions.len()).step_by(5) {
                    let (position, normal) = (vec3(m.positions[i]), vec3(m.normals[i]));
                    let whole = moment.offset(
                        &plant.wind,
                        plant.height,
                        position,
                        normal,
                        m.wind[i],
                        m.limb[i],
                    );
                    let packed = wind::pack(&plant.wind, plant.height, m.wind[i], m.limb[i]);
                    let from_packed = moment.offset_packed(position, normal, &packed);
                    assert!(
                        (whole - from_packed).length() <= near,
                        "{name}, {} vertex {i}, wind {strength} at {time} s: {whole} and {from_packed}",
                        part.name
                    );
                }
            }
        }
    }
}

/// The first node's `extras.verdant` of a file.
fn verdant_extras(doc: &gltf::Document) -> serde_json::Value {
    let extras = doc.nodes().next().unwrap().extras().as_ref().unwrap().get();
    serde_json::from_str::<serde_json::Value>(extras).unwrap()["verdant"].clone()
}

#[test]
fn glb_carries_the_wind_in_texture_coordinates_when_asked_to() {
    use verdant_plants::wind;
    for (name, plant) in wind_plants() {
        for wind_as_color in [false, true] {
            let options = ExportOptions {
                texture_size: 32,
                lods: 2,
                wind_uvs: true,
                wind_as_color,
                ..ExportOptions::default()
            };
            let bytes = glb(&plant, &options).unwrap();
            let (doc, buffers, _) =
                gltf::import_slice(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mesh = doc.meshes().next().unwrap();
            for (primitive, part) in mesh.primitives().zip(&plant.parts) {
                // The attributes an engine drops are not there to be dropped.
                let own: Vec<String> = primitive
                    .attributes()
                    .filter_map(|(semantic, _)| match semantic {
                        gltf::Semantic::Extras(n) => Some(n),
                        _ => None,
                    })
                    .collect();
                assert!(
                    !own.iter().any(|n| n == "WIND" || n.starts_with("LIMB")),
                    "{name}: {own:?}"
                );
                assert_eq!(
                    primitive.get(&gltf::Semantic::Colors(0)).is_some(),
                    wind_as_color,
                    "{name}"
                );
                let reader = primitive.reader(|b| Some(&buffers[b.index()]));
                let m = &part.mesh;
                for set in 0..wind::UV_SETS {
                    let read: Vec<[f32; 2]> = reader
                        .read_tex_coords(set as u32 + 1)
                        .unwrap_or_else(|| panic!("{name}: no TEXCOORD_{}", set + 1))
                        .into_f32()
                        .collect();
                    assert_eq!(read.len(), m.positions.len(), "{name}");
                    for i in (0..read.len()).step_by(11) {
                        let packed = wind::pack(&plant.wind, plant.height, m.wind[i], m.limb[i]);
                        assert_eq!(read[i], packed[set], "{name}, {} vertex {i}", part.name);
                    }
                }
                assert!(reader.read_tex_coords(7).is_none(), "{name}");
            }
            // The file says what the sets hold.
            let extras = verdant_extras(&doc);
            let sets = extras["wind_uvs"]["sets"].as_array().expect("wind_uvs");
            assert_eq!(sets.len(), wind::UV_SETS);
            assert_eq!(sets[0]["attribute"], "TEXCOORD_1");
            assert_eq!(sets[0]["values"], serde_json::json!(["height", "lean"]));
            assert_eq!(sets[5]["values"], serde_json::json!(["limb_xz", "limb_yz"]));
            assert!(extras.get("limb_attributes").is_none());
            assert_eq!(extras.get("wind_attribute").is_some(), wind_as_color);
        }
    }
}

/// The wind baked into a file, read back: the times and weights of its animation, and
/// for each level the rest positions and the targets of every vertex, part after part.
struct BakedFile {
    times: Vec<f32>,
    /// `weights[keyframe][target]`
    weights: Vec<Vec<f32>>,
    /// `levels[level] = (positions, targets[target][vertex])`
    levels: Vec<(Vec<V3>, Vec<Vec<V3>>)>,
    extras: serde_json::Value,
}

impl BakedFile {
    fn read(name: &str, bytes: &[u8]) -> Self {
        let (doc, buffers, _) = gltf::import_slice(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let extras = verdant_extras(&doc);
        let count = extras["wind_bake"]["targets"].as_u64().unwrap() as usize;
        let mut levels = Vec::new();
        for mesh in doc.meshes() {
            assert_eq!(mesh.weights().map(<[f32]>::len), Some(count), "{name}");
            let mut positions = Vec::new();
            let mut targets = vec![Vec::new(); count];
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|b| Some(&buffers[b.index()]));
                positions.extend(reader.read_positions().unwrap());
                let mut read = reader.read_morph_targets();
                assert_eq!(read.len(), count, "{name}");
                for target in targets.iter_mut() {
                    let (moved, normals, tangents) = read.next().unwrap();
                    assert!(normals.is_none() && tangents.is_none(), "{name}");
                    target.extend(moved.unwrap());
                }
            }
            assert!(targets.iter().all(|t| t.len() == positions.len()), "{name}");
            levels.push((positions, targets));
        }
        let animations: Vec<_> = doc.animations().collect();
        assert_eq!(animations.len(), 1, "{name}");
        assert_eq!(animations[0].name(), Some("wind"), "{name}");
        // Every level plays, and all of them the same weights.
        let channels: Vec<_> = animations[0].channels().collect();
        assert_eq!(channels.len(), levels.len(), "{name}");
        let mut played = Vec::new();
        for (node, channel) in channels.iter().enumerate() {
            assert_eq!(channel.target().node().index(), node, "{name}");
            assert_eq!(
                channel.target().property(),
                gltf::animation::Property::MorphTargetWeights,
                "{name}"
            );
            assert_eq!(
                channel.sampler().interpolation(),
                gltf::animation::Interpolation::Linear,
                "{name}"
            );
            let reader = channel.reader(|b| Some(&buffers[b.index()]));
            let times: Vec<f32> = reader.read_inputs().unwrap().collect();
            let Some(gltf::animation::util::ReadOutputs::MorphTargetWeights(weights)) =
                reader.read_outputs()
            else {
                panic!("{name}: the animation moves something else than weights")
            };
            let weights: Vec<f32> = weights.into_f32().collect();
            assert_eq!(weights.len(), times.len() * count, "{name}");
            played.push((times, weights));
        }
        assert!(played.iter().all(|p| *p == played[0]), "{name}");
        let (times, weights) = played.swap_remove(0);
        Self {
            weights: weights.chunks(count).map(<[f32]>::to_vec).collect(),
            times,
            levels,
            extras,
        }
    }

    /// How far the baked wind moves vertex `i` of `level` at `keyframe`.
    fn offset(&self, level: usize, keyframe: usize, i: usize) -> glam::Vec3 {
        let mut sum = glam::Vec3::ZERO;
        for (weight, target) in self.weights[keyframe].iter().zip(&self.levels[level].1) {
            sum += vec3(target[i]) * *weight;
        }
        sum
    }
}

#[test]
fn baked_wind_follows_the_wind_and_loops() {
    use verdant_plants::wind::{BakeOptions, Moment};
    for (name, plant) in wind_plants() {
        let bake = BakeOptions {
            seconds: 4.0,
            fps: 20.0,
            ..BakeOptions::default()
        };
        let options = ExportOptions {
            texture_size: 32,
            lods: 2,
            wind_bake: Some(bake),
            ..ExportOptions::default()
        };
        let bytes = glb(&plant, &options).unwrap();
        let file = BakedFile::read(name, &bytes);
        let levels: Vec<Plant> = Lod::levels_for(2, false, false)
            .iter()
            .map(|lod| plant.at_lod(lod))
            .collect();

        // A loop of the length asked for, keyframes evenly apart.
        assert_eq!(file.times.len(), 81, "{name}");
        assert_eq!(file.times[0], 0.0, "{name}");
        assert!((file.times[80] - 4.0).abs() < 1e-5, "{name}");
        assert_eq!(file.extras["wind_bake"]["frames"], 80, "{name}");
        // Weights stay from 0 to 1, the range of a slider in Blender, which holds them to
        // it: each moving target goes all the way, and the last, the plant's mean place
        // in the wind, is on throughout.
        let count = file.weights[0].len();
        assert!(
            (2..=bake.targets).contains(&count),
            "{name}: {count} targets"
        );
        for k in 0..count {
            let most = file.weights.iter().map(|w| w[k]).fold(f32::MIN, f32::max);
            let least = file.weights.iter().map(|w| w[k]).fold(f32::MAX, f32::min);
            let range = if k + 1 == count {
                (1.0, 1.0)
            } else {
                (0.0, 1.0)
            };
            assert_eq!((least, most), range, "{name}: target {k}");
        }

        // It ends as it began, and runs into its beginning as fast as it sets out from it:
        // the steps on either side of the seam differ no more than steps do elsewhere.
        assert_eq!(file.weights[80], file.weights[0], "{name}");
        let (positions, _) = &file.levels[0];
        let step = |from: usize, i: usize| file.offset(0, from + 1, i) - file.offset(0, from, i);
        let (mut seam, mut elsewhere) = (0.0f32, 0.0f32);
        for i in (0..positions.len()).step_by(13) {
            seam = seam.max((step(0, i) - step(79, i)).length());
            for from in 0..79 {
                elsewhere = elsewhere.max((step(from + 1, i) - step(from, i)).length());
            }
        }
        assert!(
            seam <= elsewhere * 1.05 + 1e-6,
            "{name}: the loop jumps by {seam} m a keyframe, {elsewhere} m elsewhere"
        );

        // Before the loop's last second, where the wind turns into the wind it began
        // with, the baked plant is where the wind puts it: at every level.
        let (mut squares, mut worst, mut counted) = (0.0f64, 0.0f32, 0usize);
        for (level, grown) in levels.iter().enumerate() {
            let (positions, _) = &file.levels[level];
            assert_eq!(positions.len(), grown.vertex_count(), "{name}");
            for keyframe in [0, 7, 23, 41, 59] {
                let moment = Moment::new(&bake.wind, glam::Vec3::ZERO, file.times[keyframe]);
                let mut i = 0;
                for part in &grown.parts {
                    let m = &part.mesh;
                    for v in 0..m.positions.len() {
                        if i % 3 == 0 {
                            let blown = moment.offset(
                                &plant.wind,
                                plant.height,
                                vec3(m.positions[v]),
                                vec3(m.normals[v]),
                                m.wind[v],
                                m.limb[v],
                            );
                            let off = (file.offset(level, keyframe, i) - blown).length();
                            squares += (off * off) as f64;
                            worst = worst.max(off);
                            counted += 1;
                        }
                        i += 1;
                    }
                }
            }
        }
        let rms = (squares / counted as f64).sqrt() as f32;
        // A fifth of a millimetre on a plant of a metre, two on a tree of ten.
        let allowed = 0.0002 * plant.height.max(1.0);
        assert!(
            rms <= allowed * 0.25 && worst <= allowed * 4.0,
            "{name}: the baked wind is {rms} m off (worst {worst} m)"
        );
        // The file says how close it is, over the whole loop.
        let said = &file.extras["wind_bake"]["error"];
        let (said_rms, said_worst) = (
            said["rms"].as_f64().unwrap(),
            said["worst"].as_f64().unwrap(),
        );
        assert!(
            said_rms <= (allowed * 0.25) as f64 && said_worst <= (allowed * 4.0) as f64,
            "{name}: {said}"
        );
        assert!(
            worst as f64 <= said_worst + 1e-5,
            "{name}: {worst} m, the file says {said_worst}"
        );
    }
}

#[test]
fn fewer_wind_targets_make_a_smaller_file_that_is_further_off() {
    use verdant_plants::wind::BakeOptions;
    let plant = preset_named(PlantKind::Conifer, "spruce", 7);
    let baked = |targets: usize| {
        let options = ExportOptions {
            texture_size: 32,
            lods: 1,
            wind_bake: Some(BakeOptions {
                seconds: 3.0,
                fps: 15.0,
                targets,
                ..BakeOptions::default()
            }),
            ..ExportOptions::default()
        };
        let bytes = glb(&plant, &options).unwrap();
        let file = BakedFile::read("spruce", &bytes);
        assert_eq!(file.weights[0].len(), targets);
        (
            bytes.len(),
            file.extras["wind_bake"]["error"]["rms"].as_f64().unwrap(),
        )
    };
    let (few, rough) = baked(4);
    let (more, fine) = baked(10);
    assert!(
        few < more && rough > fine * 2.0,
        "{few} bytes {rough} m, {more} bytes {fine} m"
    );
    // Still air moves nothing: no targets and no animation.
    let options = ExportOptions {
        texture_size: 32,
        lods: 1,
        wind_bake: Some(BakeOptions {
            wind: verdant_plants::wind::Wind {
                strength: 0.0,
                ..Default::default()
            },
            ..BakeOptions::default()
        }),
        ..ExportOptions::default()
    };
    let bytes = glb(&plant, &options).unwrap();
    let (doc, ..) = gltf::import_slice(&bytes).unwrap();
    assert_eq!(doc.animations().count(), 0);
    assert_eq!(verdant_extras(&doc)["wind_bake"]["targets"], 0);
    // The seasons share one buffer: no bake there.
    let refused = verdant_plants::export::write_seasons(
        &plant.spec,
        &scratch("wind-seasons"),
        "spruce",
        &ExportOptions {
            wind_bake: Some(BakeOptions::default()),
            ..ExportOptions::default()
        },
    );
    assert!(refused.is_err());
}

#[test]
fn nothing_floats_in_the_baked_wind() {
    use verdant_plants::wind::{BakeOptions, Wind, bake};
    // A strong wind, as in `nothing_floats`, and a loop short enough that the keyframes
    // looked at include its last stretch, where two winds are mixed.
    let options = BakeOptions {
        wind: Wind {
            strength: 2.5,
            ..Wind::default()
        },
        seconds: 2.0,
        fps: 12.0,
        ..BakeOptions::default()
    };
    let mut failures = Vec::new();
    for (name, plant) in all_plants(1.0) {
        let baked = bake(&[&plant], &options);
        // One keyframe in the wind itself, one where two winds are mixed.
        for keyframe in [7, 21] {
            let moved: Vec<Vec<V3>> = plant
                .parts
                .iter()
                .zip(&baked.targets[0])
                .map(|(part, targets)| {
                    (0..part.mesh.positions.len())
                        .map(|i| {
                            let mut at = vec3(part.mesh.positions[i]);
                            for (weight, target) in baked.weights[keyframe].iter().zip(targets) {
                                at += vec3(target[i]) * *weight;
                            }
                            at.to_array()
                        })
                        .collect()
                })
                .collect();
            let mut floating: std::collections::BTreeMap<&str, usize> = Default::default();
            for (part, _) in floating_where(&plant, &moved) {
                *floating.entry(plant.parts[part].name).or_default() += 1;
            }
            if !floating.is_empty() {
                failures.push(format!("{name} at keyframe {keyframe}: {floating:?}"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "parts not joined to the plant in the baked wind:\n{}",
        failures.join("\n")
    );
}
