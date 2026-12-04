// Writes what the brick raster kept (see bricks.wgsl) into the frame: colour and depth,
// so the meshes drawn before it hide the bricks behind them. The haze between the eye
// and a brick is laid over its colour here, as Bevy's atmospheric fog does for meshes.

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
    // rgb: the haze; w: 1 when there is haze.
    fog_color: vec4<f32>,
    // rgb: the haze's glow towards the sun; w: how tight the glow is.
    fog_sun: vec4<f32>,
    // rgb: extinction per metre.
    fog_extinction: vec4<f32>,
    // rgb: inscattering per metre.
    fog_inscattering: vec4<f32>,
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
    let depth = bitcast<f32>(value.y);
    var colour = unpack_rgb9e5(value.x);
    if frame.fog_color.w > 0.0 {
        // The pixel's ray, as the raster cast it, and how far along it the hit is:
        // depth is the near plane's clip z over the distance ahead of the eye.
        let ray = frame.ray_a.xyz + f32(pixel.x) * frame.ray_b.xyz + f32(pixel.y) * frame.ray_c.xyz;
        let near = (frame.clip_from_world * vec4(frame.camera.xyz, 1.0)).z;
        let ahead = (frame.clip_from_world * vec4(ray, 0.0)).w;
        let distance = near / depth / ahead * length(ray);
        let glow = pow(max(dot(normalize(ray), frame.sun_dir.xyz), 0.0), frame.fog_sun.w);
        let haze = frame.fog_color.rgb + glow * frame.fog_sun.rgb;
        let extinction = vec3(1.0) - exp(-distance * frame.fog_extinction.rgb);
        let inscattering = vec3(1.0) - exp(-distance * frame.fog_inscattering.rgb);
        colour = colour * (vec3(1.0) - extinction) + haze * inscattering;
    }
    var out: Resolved;
    out.colour = vec4(colour, 1.0);
    out.depth = depth;
    return out;
}
