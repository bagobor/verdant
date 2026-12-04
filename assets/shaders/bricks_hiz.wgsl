// The farthest depth (smallest, reverse Z) over tiles of the screen, for the brick
// renderer's occlusion tests (bricks.wgsl): the meshes' depth and the bricks drawn so far.
//
// level0[_ms]: one thread per TILE×TILE pixel tile.
// mips:        one thread per texel of every coarser level, read straight from level 0.

const TILE: u32 = 8u;

struct Frame {
    clip_from_world: mat4x4<f32>,
    planes: array<vec4<f32>, 5>,
    camera: vec4<f32>,
    ray_a: vec4<f32>,
    ray_b: vec4<f32>,
    ray_c: vec4<f32>,
    viewport: vec4<f32>,
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
    fog_color: vec4<f32>,
    fog_sun: vec4<f32>,
    fog_extinction: vec4<f32>,
    fog_inscattering: vec4<f32>,
    counts: vec4<u32>,
    // Level 0's width and height in tiles, levels.
    hiz: vec4<u32>,
    // Where each level starts in `hiz`.
    hiz_offsets: array<vec4<u32>, 4>,
    buckets: array<vec4<f32>, 2>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
// The raster's 64-bit values as pairs of words: (colour, depth).
@group(0) @binding(1) var<storage, read> kept: array<vec2<u32>>;
@group(0) @binding(2) var<storage, read_write> hiz: array<f32>;
@group(0) @binding(3) var depth_ms: texture_depth_multisampled_2d;
@group(0) @binding(4) var depth_single: texture_depth_2d;

fn offset_of(level: u32) -> u32 {
    return frame.hiz_offsets[level / 4u][level % 4u];
}

// The nearer of the mesh and the brick at pixel p; `d` is the mesh's.
fn nearer(p: vec2<u32>, d: f32) -> f32 {
    let brick = bitcast<f32>(kept[p.y * u32(frame.viewport.z) + p.x].y);
    return max(d, brick);
}

fn pixel(id: vec2<u32>, k: u32) -> vec2<u32> {
    let size = vec2<u32>(frame.viewport.zw);
    return min(id * TILE + vec2(k % TILE, k / TILE), size - vec2(1u));
}

// The two entry points differ only in the depth they read; each must name only its own.
@compute @workgroup_size(8, 8)
fn level0_ms(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= frame.hiz.x || id.y >= frame.hiz.y {
        return;
    }
    var farthest = 1.0;
    for (var k = 0u; k < TILE * TILE; k++) {
        let p = pixel(id.xy, k);
        let d = textureLoad(depth_ms, p + vec2<u32>(frame.viewport.xy), 0);
        farthest = min(farthest, nearer(p, d));
    }
    hiz[id.y * frame.hiz.x + id.x] = farthest;
}

@compute @workgroup_size(8, 8)
fn level0_single(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= frame.hiz.x || id.y >= frame.hiz.y {
        return;
    }
    var farthest = 1.0;
    for (var k = 0u; k < TILE * TILE; k++) {
        let p = pixel(id.xy, k);
        let d = textureLoad(depth_single, p + vec2<u32>(frame.viewport.xy), 0);
        farthest = min(farthest, nearer(p, d));
    }
    hiz[id.y * frame.hiz.x + id.x] = farthest;
}

@compute @workgroup_size(64)
fn mips(@builtin(global_invocation_id) id: vec3<u32>) {
    var i = id.x;
    for (var level = 1u; level < frame.hiz.z; level++) {
        let w = (frame.hiz.x + (1u << level) - 1u) >> level;
        let h = (frame.hiz.y + (1u << level) - 1u) >> level;
        if i < w * h {
            let t = vec2(i % w, i / w);
            let start = t << vec2(level);
            let stop = min(start + vec2(1u << level), frame.hiz.xy);
            var farthest = 1.0;
            for (var y = start.y; y < stop.y; y++) {
                for (var x = start.x; x < stop.x; x++) {
                    farthest = min(farthest, hiz[y * frame.hiz.x + x]);
                }
            }
            hiz[offset_of(level) + i] = farthest;
            return;
        }
        i -= w * h;
    }
}
