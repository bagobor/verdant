// Voxel bricks drawn without triangles: plants far away as 4×4×4 bricks of cells, each
// brick a 64-bit mask, traced per pixel in compute.
//
// The plants are drawn in bands of distance, nearest first. Before each band
// bricks_hiz.wgsl takes the farthest depth over tiles of the screen (meshes and the bricks
// drawn so far), and plants and bricks wholly behind it are skipped.
//
// cull:    one thread per plant of the band; picks the copy whose cells are about
//          `detail` pixels and lists its bricks.
// args:    one thread; the list's length becomes the raster's dispatch.
// raster:  one thread per listed brick; walks the pixels its box covers, steps the ray
//          through the 4×4×4 cells and keeps the nearest hit per pixel with one 64-bit
//          atomic max of (depth, lit colour).
// resolve: bricks_resolve.wgsl hazes the kept colours and writes them and their depths
//          into the frame.

struct Frame {
    clip_from_world: mat4x4<f32>,
    // Left, right, bottom, top, near; xyz inward.
    planes: array<vec4<f32>, 5>,
    // xyz: the eye; w: pixels per metre at a metre away.
    camera: vec4<f32>,
    // The ray through pixel (x, y) is ray_a + x * ray_b + y * ray_c.
    ray_a: vec4<f32>,
    ray_b: vec4<f32>,
    ray_c: vec4<f32>,
    // Origin and size of the view in pixels.
    viewport: vec4<f32>,
    // xyz: towards the sun; w: the share of light the leaves let through.
    sun_dir: vec4<f32>,
    // rgb: sunlight on a lit face; w: how much the crown's roundness bends the normals.
    sun: vec4<f32>,
    // rgb: sky light; w: pixels a cell should cover.
    ambient: vec4<f32>,
    // rgb: the haze; w: 1 when there is haze.
    fog_color: vec4<f32>,
    // rgb: the haze's glow towards the sun; w: how tight the glow is.
    fog_sun: vec4<f32>,
    // rgb: extinction per metre.
    fog_extinction: vec4<f32>,
    // rgb: inscattering per metre.
    fog_inscattering: vec4<f32>,
    // x: plants; y: room in the list.
    counts: vec4<u32>,
    // Level 0's width and height in tiles, levels.
    hiz: vec4<u32>,
    // Where each level starts in `hiz`.
    hiz_offsets: array<vec4<u32>, 4>,
    // Where the bands of distance start and end.
    buckets: array<vec4<f32>, 2>,
}

const TILE: f32 = 8.0;

struct Set {
    origin: vec3<f32>,
    cell: f32,
    middle: vec3<f32>,
    levels: u32,
    // Bounding sphere of the finest copy, in the plant's space.
    bound: vec4<f32>,
    // x: the share of the sun's light to show; y: how pale the leaves' underside is, z: how
    // white with down; w: how pale leaves without an underside of their own are there.
    light: vec4<f32>,
    // (first brick, bricks) of each copy.
    ranges: array<vec4<u32>, 4>,
}

struct Instance {
    position: vec3<f32>,
    yaw: f32,
    scale: f32,
    shape: u32,
    near: f32,
    far: f32,
}

struct Counter {
    count: atomic<u32>,
    x: u32,
    y: u32,
    z: u32,
    // The band drawn.
    bucket: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> sets: array<Set>;
// x: brick position (10 bits an axis, plus 512); y, z: mask; w: first colour.
@group(0) @binding(2) var<storage, read> bricks: array<vec4<u32>>;
// sRGB colours, a byte each, and how much of the cell is leaves with an underside of their
// own.
@group(0) @binding(3) var<storage, read> colours: array<u32>;
@group(0) @binding(4) var<storage, read> instances: array<Instance>;
// (plant | copy << 28, brick)
@group(0) @binding(5) var<storage, read_write> work: array<vec2<u32>>;
@group(0) @binding(6) var<storage, read_write> counter: Counter;
@group(0) @binding(7) var<storage, read_write> visibility: array<atomic<u64>>;
@group(0) @binding(8) var<storage, read> hiz: array<f32>;

fn edge(i: u32) -> f32 {
    return frame.buckets[i / 4u][i % 4u];
}

// Whether something whose nearest depth is `nearest` and which covers pixels lo..hi lies
// wholly behind what is drawn.
fn occluded(lo: vec2<f32>, hi: vec2<f32>, nearest: f32) -> bool {
    let dims = frame.hiz.xy;
    let a = vec2<u32>(clamp(lo / TILE, vec2(0.0), vec2<f32>(dims - vec2(1u))));
    let b = vec2<u32>(clamp(hi / TILE, vec2(0.0), vec2<f32>(dims - vec2(1u))));
    let extent = max(b.x - a.x, b.y - a.y) + 1u;
    // The level at which the tiles covered span two texels at most.
    var level = 0u;
    while (1u << level) < extent {
        level++;
    }
    if level >= frame.hiz.z {
        return false;
    }
    let width = (dims.x + (1u << level) - 1u) >> level;
    let start = a >> vec2(level);
    let stop = b >> vec2(level);
    let base = frame.hiz_offsets[level / 4u][level % 4u];
    var farthest = 1.0;
    for (var y = start.y; y <= stop.y; y++) {
        for (var x = start.x; x <= stop.x; x++) {
            farthest = min(farthest, hiz[base + y * width + x]);
        }
    }
    return nearest < farthest;
}

fn range_of(shape: Set, level: u32) -> vec2<u32> {
    let r = shape.ranges[level / 2u];
    if level % 2u == 0u {
        return r.xy;
    }
    return r.zw;
}

fn turn(v: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= frame.counts.x {
        return;
    }
    let plant = instances[i];
    let shape = sets[plant.shape];
    let distance = length(plant.position - frame.camera.xyz);
    if distance < plant.near || distance >= plant.far {
        return;
    }
    if distance < edge(counter.bucket) || distance >= edge(counter.bucket + 1u) {
        return;
    }
    let centre = plant.position + turn(shape.bound.xyz, plant.yaw) * plant.scale;
    let radius = shape.bound.w * plant.scale;
    for (var p = 0u; p < 5u; p++) {
        let plane = frame.planes[p];
        if dot(plane.xyz, centre) + plane.w < -radius {
            return;
        }
    }
    // Hidden behind what is drawn: the sphere's nearest point against the tiles it covers.
    let view = frame.clip_from_world * vec4(centre, 1.0);
    let ahead = view.w - radius;
    if ahead > 1.0 {
        let middle = (view.xy / view.w * vec2(0.5, -0.5) + 0.5) * frame.viewport.zw;
        let reach = radius * frame.camera.w / ahead;
        // Reverse Z: depth is near / distance ahead, near being clip z at w = 1.
        let near = (frame.clip_from_world * vec4(frame.camera.xyz, 1.0)).z;
        if occluded(middle - reach, middle + reach, near / ahead) {
            return;
        }
    }
    // Pixels a cell of the finest copy covers.
    let pixels = shape.cell * plant.scale * frame.camera.w / max(distance, 0.001);
    var level = 0u;
    if pixels < frame.ambient.w {
        level = u32(ceil(log2(frame.ambient.w / pixels)));
    }
    level = min(level, shape.levels - 1u);
    let r = range_of(shape, level);
    let room = frame.counts.y;
    let start = atomicAdd(&counter.count, r.y);
    let end = min(start + r.y, room);
    for (var k = start; k < end; k++) {
        work[k] = vec2(i | (level << 28u), r.x + (k - start));
    }
}

@compute @workgroup_size(1)
fn args() {
    let listed = min(atomicLoad(&counter.count), frame.counts.y);
    counter.x = (listed + 63u) / 64u;
    counter.y = 1u;
    counter.z = 1u;
}

fn pack_rgb9e5(c: vec3<f32>) -> u32 {
    let v = clamp(c, vec3(0.0), vec3(65408.0));
    let top = max(v.r, max(v.g, v.b));
    var e = max(-16, i32(floor(log2(max(top, 1e-30))))) + 16;
    var unit = exp2(f32(e - 24));
    if floor(top / unit + 0.5) >= 512.0 {
        e += 1;
        unit *= 2.0;
    }
    let m = vec3<u32>(floor(v / unit + 0.5));
    return min(m.r, 511u) | (min(m.g, 511u) << 9u) | (min(m.b, 511u) << 18u) | (u32(e) << 27u);
}

fn unpack_colour(p: u32) -> vec4<f32> {
    let c = unpack4x8unorm(p);
    let linear = select(
        pow((c.rgb + 0.055) / 1.055, vec3(2.4)), c.rgb / 12.92, c.rgb <= vec3(0.04045));
    return vec4(linear, c.a);
}

fn bit_set(lo: u32, hi: u32, cell: vec3<i32>) -> bool {
    let bit = u32(cell.x + 4 * cell.y + 16 * cell.z);
    if bit < 32u {
        return ((lo >> bit) & 1u) != 0u;
    }
    return ((hi >> (bit - 32u)) & 1u) != 0u;
}

fn lightness(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.3, 0.55, 0.15));
}

// Lit colour of a hit, as Bevy lights the cubes of the voxel level: Lambert
// with diffuse transmission (the leaves let `translucency` of the light through to the
// faces turned from it), ambient light, and the reflection of both off a surface of
// perceptual roughness 0.8 and reflectance 0.35 (GGX, Smith, Schlick, as Bevy). The
// haze is laid over it in bricks_resolve.wgsl, once a pixel instead of once a hit.
// `light` (see Set) mixes the leaves' undersides in and takes the shade of leaves on leaves
// off the sun, as `far_leaves` in wind.wesl and plant_fragment.wesl do for the cubes.
fn shade(
    cell: vec4<f32>,
    light: vec4<f32>,
    normal: vec3<f32>,
    crown: vec3<f32>,
    at: vec3<f32>,
) -> vec3<f32> {
    let n = normalize(mix(normal, crown, frame.sun.w));
    // `underside` in wind.wesl, for the share of undersides the eye sees, see `below`.
    let albedo = mix(cell.rgb, vec3(0.2, 0.3, 0.2), light.w * (0.5 - 0.5 * n.y));
    let through = frame.sun_dir.w;
    let nl = dot(n, frame.sun_dir.xyz);
    // An eye above a cell sees the tops of its leaves, one below their undersides.
    let below = cell.a * (0.5 - 0.5 * n.y);
    let matt = mix(vec3(0.25, 0.34, 0.2), vec3(0.64, 0.68, 0.54), light.z);
    let under = mix(albedo, matt, light.y) * below;
    let back = (albedo * (1.0 - below) + under) * (1.0 - through);
    let passed = albedo * mix(vec3(1.0), vec3(2.1, 1.5, 1.6) * (1.0 - 0.4 * light.z), below)
        * through;
    // The sky reaches the undersides three times as much, see plant_fragment.wesl.
    let open = 1.0 + 2.0 * lightness(under) * (1.0 - through) / max(lightness(back), 1e-4);
    let direct = frame.sun.rgb * (back * light.x * max(nl, 0.0) + passed * max(-nl, 0.0));
    let eye = normalize(frame.camera.xyz - at);
    let nv = clamp(dot(n, eye), 0.0001, 1.0);
    // EnvBRDFApprox (Karis) at perceptual roughness 0.8.
    let c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4(1.0, 0.0425, 1.04, -0.04);
    let r = 0.8 * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2(-1.04, 1.04) * a004 + r.zw;
    let reflectance = 0.35 * sqrt(light.x) * (1.0 - 0.5 * below);
    let f0 = 0.16 * reflectance * reflectance;
    var reflected = frame.ambient.rgb * (f0 * ab.x + ab.y);
    if nl > 0.0 {
        let roughness = 0.64;
        let h = normalize(frame.sun_dir.xyz + eye);
        let nh = clamp(dot(n, h), 0.0, 1.0);
        let a = nh * roughness;
        let k = roughness / (1.0 - nh * nh + a * a);
        let d = k * k / 3.14159265;
        let a2 = roughness * roughness;
        let lv = nl * sqrt((nv - a2 * nv) * nv + a2);
        let ll = nv * sqrt((nl - a2 * nl) * nl + a2);
        let v = 0.5 / (lv + ll);
        let f = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(eye, h), 0.0, 1.0), 5.0);
        // `sun` is the light over pi, as Lambert's term takes it.
        reflected += frame.sun.rgb * 3.14159265 * d * v * f * nl;
    }
    return direct + frame.ambient.rgb * (back * open + passed) + reflected;
}

@compute @workgroup_size(64)
fn raster(@builtin(global_invocation_id) id: vec3<u32>) {
    let listed = min(atomicLoad(&counter.count), frame.counts.y);
    if id.x >= listed {
        return;
    }
    let item = work[id.x];
    let plant = instances[item.x & 0x0fffffffu];
    let level = item.x >> 28u;
    let shape = sets[plant.shape];
    let brick = bricks[item.y];
    let at = vec3<i32>(
        i32(brick.x & 1023u) - 512,
        i32((brick.x >> 10u) & 1023u) - 512,
        i32((brick.x >> 20u) & 1023u) - 512,
    );
    let cell = shape.cell * exp2(f32(level));
    // The brick's box in the plant's space.
    let low = shape.origin + vec3<f32>(at * 4) * cell;

    // Its corners on screen.
    var lo = vec2(1e9);
    var hi = vec2(-1e9);
    var nearest = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let corner = low + vec3<f32>(vec3(k & 1u, (k >> 1u) & 1u, (k >> 2u) & 1u)) * 4.0 * cell;
        let world = plant.position + turn(corner, plant.yaw) * plant.scale;
        let clip = frame.clip_from_world * vec4(world, 1.0);
        if clip.w <= 0.01 {
            return;
        }
        let ndc = clip.xy / clip.w;
        let px = vec2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * frame.viewport.zw;
        lo = min(lo, px);
        hi = max(hi, px);
        nearest = max(nearest, clip.z / clip.w);
    }
    if occluded(lo, hi, nearest) {
        return;
    }
    let first = vec2<i32>(max(floor(lo), vec2(0.0)));
    let last = vec2<i32>(min(ceil(hi), frame.viewport.zw)) - vec2(1);
    if any(last < first) {
        return;
    }

    // The eye and the rays in the brick's cells: the brick spans 0..4 on each axis.
    let size = plant.scale * cell;
    let origin = (turn(frame.camera.xyz - plant.position, -plant.yaw) / plant.scale - low) / cell;
    let ray_a = turn(frame.ray_a.xyz, -plant.yaw) / size;
    let ray_b = turn(frame.ray_b.xyz, -plant.yaw) / size;
    let ray_c = turn(frame.ray_c.xyz, -plant.yaw) / size;
    let crown_middle = plant.position + turn(shape.middle, plant.yaw) * plant.scale;
    let width = u32(frame.viewport.z);

    for (var y = first.y; y <= last.y; y++) {
        for (var x = first.x; x <= last.x; x++) {
            let d = ray_a + f32(x) * ray_b + f32(y) * ray_c;
            let inv = 1.0 / select(d, vec3(1e-12), abs(d) < vec3(1e-12));
            let t_low = (vec3(0.0) - origin) * inv;
            let t_high = (vec3(4.0) - origin) * inv;
            let t_in = min(t_low, t_high);
            let t_out = max(t_low, t_high);
            let enter = max(max(t_in.x, t_in.y), max(t_in.z, 0.0));
            let leave = min(t_out.x, min(t_out.y, t_out.z));
            if enter >= leave {
                continue;
            }
            var axis = 0u;
            if t_in.y >= t_in.x && t_in.y >= t_in.z {
                axis = 1u;
            } else if t_in.z >= t_in.x && t_in.z >= t_in.y {
                axis = 2u;
            }
            let step = vec3<i32>(sign(d));
            var c = clamp(vec3<i32>(floor(origin + d * (enter + (leave - enter) * 1e-4))), vec3(0), vec3(3));
            let delta = abs(inv);
            var next = (vec3<f32>(c) + vec3<f32>(step > vec3(0)) - origin) * inv;
            var t = enter;
            var hit = false;
            for (var s = 0u; s < 10u; s++) {
                if bit_set(brick.y, brick.z, c) {
                    hit = true;
                    break;
                }
                if next.x <= next.y && next.x <= next.z {
                    axis = 0u;
                    t = next.x;
                    c.x += step.x;
                    next.x += delta.x;
                } else if next.y <= next.z {
                    axis = 1u;
                    t = next.y;
                    c.y += step.y;
                    next.y += delta.y;
                } else {
                    axis = 2u;
                    t = next.z;
                    c.z += step.z;
                    next.z += delta.z;
                }
                if any(c < vec3(0)) || any(c > vec3(3)) {
                    break;
                }
            }
            if !hit {
                continue;
            }
            let world_ray = frame.ray_a.xyz + f32(x) * frame.ray_b.xyz + f32(y) * frame.ray_c.xyz;
            let point = frame.camera.xyz + world_ray * t;
            let clip = frame.clip_from_world * vec4(point, 1.0);
            let depth = clip.z / clip.w;
            if depth <= 0.0 {
                continue;
            }
            var face = vec3(0.0);
            face[axis] = -f32(step[axis]);
            let normal = turn(face, plant.yaw);
            let crown = normalize(point - crown_middle + vec3(0.0, 1e-4, 0.0));
            let bit = u32(c.x + 4 * c.y + 16 * c.z);
            // The hit cell's colour follows those of the filled cells before it.
            var before = countOneBits(brick.y & ((1u << (bit & 31u)) - 1u));
            if bit >= 32u {
                before = countOneBits(brick.y) + countOneBits(brick.z & ((1u << (bit - 32u)) - 1u));
            }
            let cell = unpack_colour(colours[brick.w + before]);
            let colour = shade(cell, shape.light, normal, crown, point);
            let value = (u64(bitcast<u32>(depth)) << 32u) | u64(pack_rgb9e5(colour));
            atomicMax(&visibility[u32(y) * width + u32(x)], value);
        }
    }
}
