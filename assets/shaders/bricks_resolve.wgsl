// Writes what the brick raster kept (see bricks.wgsl) into the frame: colour and depth,
// so the meshes drawn before it hide the bricks behind them.

struct Frame {
    clip_from_world: mat4x4<f32>,
    planes: array<vec4<f32>, 5>,
    camera: vec4<f32>,
    ray_a: vec4<f32>,
    ray_b: vec4<f32>,
    ray_c: vec4<f32>,
    viewport: vec4<f32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
// The raster's 64-bit values as pairs of words: (colour as rgb9e5, depth).
@group(0) @binding(1) var<storage, read> kept: array<vec2<u32>>;

fn unpack_rgb9e5(p: u32) -> vec3<f32> {
    let unit = exp2(f32(i32(p >> 27u) - 24));
    return vec3<f32>(vec3(p & 511u, (p >> 9u) & 511u, (p >> 18u) & 511u)) * unit;
}

struct Resolved {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn resolve(@builtin(position) position: vec4<f32>) -> Resolved {
    let pixel = vec2<u32>(position.xy - frame.viewport.xy);
    let value = kept[pixel.y * u32(frame.viewport.z) + pixel.x];
    if value.y == 0u {
        discard;
    }
    var out: Resolved;
    out.colour = vec4(unpack_rgb9e5(value.x), 1.0);
    out.depth = bitcast<f32>(value.y);
    return out;
}
