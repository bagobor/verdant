// Verdant wind for Godot 4: moves a plant exported with `verdant export --wind-uvs`.
//
// Godot's glTF importer keeps the file's axes (Y up, metres) and puts the texture
// coordinate sets here:
//   TEXCOORD_1 -> UV2          height, lean
//   TEXCOORD_2 -> CUSTOM0.xy   sway, flutter
//   TEXCOORD_3 -> CUSTOM0.zw   phase, rate_limbs
//   TEXCOORD_4 -> CUSTOM1.xy   limb xx, yy
//   TEXCOORD_5 -> CUSTOM1.zw   limb zz, xy
//   TEXCOORD_6 -> CUSTOM2.xy   limb xz, yz
// See engine/README.md for what the values are and how to set the plant up.
//
// This file was not run in Godot when it was written. The lines between the CORE marks
// are checked against the Rust wind (tests/engine.rs runs them on engine/wind_samples.json).
shader_type spatial;
render_mode cull_disabled;

uniform sampler2D albedo_texture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D normal_texture : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float roughness : hint_range(0.0, 1.0) = 0.8;
// 0.5 for leaves, whose texture has holes; 0 for bark.
uniform float alpha_scissor : hint_range(0.0, 1.0) = 0.5;

// The wind. Declare these as globals (Project Settings > Shader Globals) and write
// `global uniform` here to blow one wind over every plant.
uniform vec2 wind_direction = vec2(0.921, 0.389); // towards, on the ground: world x and z
uniform float wind_strength = 1.0; // 0 calm, 1 a fresh breeze, 3 a storm
uniform float wind_gust : hint_range(0.0, 1.0) = 0.6;
uniform float wind_gust_size = 0.35; // waves per metre
uniform float wind_gust_speed = 1.6;

// How far the wind moves a vertex, in the plant's own space, metres.
vec3 verdant_wind(vec3 position, vec3 normal, vec2 uv1, vec4 custom0, vec4 custom1, vec4 custom2, mat4 model, float time) {
    float px = position.x;
    float py = position.y;
    float pz = position.z;
    float nx = normal.x;
    float ny = normal.y;
    float nz = normal.z;
    float h = uv1.x;
    float lean = uv1.y;
    float sway = custom0.x;
    float flutter = custom0.y;
    float phase = custom0.z;
    float rate_limbs = custom0.w;
    float lxx = custom1.x;
    float lyy = custom1.y;
    float lzz = custom1.z;
    float lxy = custom1.w;
    float lxz = custom2.x;
    float lyz = custom2.y;
    // Where the plant stands, and the wind's direction in the world and in the plant.
    vec3 origin = model[3].xyz;
    vec2 blows = normalize(wind_direction);
    float gust_along = origin.x * blows.x + origin.z * blows.y;
    float gust_across = origin.z * blows.x - origin.x * blows.y;
    float plant = fract(sin(origin.x * 12.9898 + origin.z * 78.233) * 43758.5453) * 6.2831853;
    vec3 own = vec3(blows.x, 0.0, blows.y) * mat3(model);
    vec2 along = normalize(own.xz);
    float dx = along.x;
    float dz = along.y;
    float strength = wind_strength;
    float gust = wind_gust;
    float gust_size = wind_gust_size;
    float gust_speed = wind_gust_speed;
    // VERDANT-WIND-CORE-BEGIN (the same lines in the Godot, Unity and Unreal files)
    float roll = time * gust_speed;
    float wave = 0.6 * sin(gust_along * gust_size - roll) + 0.4 * sin(gust_along * gust_size * 0.43 + gust_across * gust_size * 0.71 - roll * 0.67 + 1.7);
    float gusty = max(strength, 0.0) * max(1.0 + gust * wave, 0.0);
    float rate = abs(rate_limbs);
    float rock = 1.0 + 0.18 * sin(time * 1.3 * rate + plant);
    float push = gusty * rock * lean;
    float leanx = dx * push;
    float leanz = dz * push;
    float turn = phase * 6.2831853 + plant;
    float swaying = gusty;
    if (rate_limbs > 0.0 && gusty > 1.0) {
        swaying = 1.0 + 0.6 * tanh((gusty - 1.0) / 0.6);
    }
    float swing_along = 0.7 * sin(time * 1.9 * rate + turn);
    float swing_side = 0.5 * sin(time * 1.4 * rate + turn * 1.7);
    float sy = 0.3 * sin(time * 2.3 * rate + turn * 0.6);
    float sx = dx * swing_along - dz * swing_side;
    float sz = dz * swing_along + dx * swing_side;
    float offx = leanx + (sx * sway - (lxx * sx + lxy * sy + lxz * sz)) * swaying;
    float offy = (sy * sway - (lxy * sx + lyy * sy + lyz * sz)) * swaying;
    float offz = leanz + (sz * sway - (lxz * sx + lyz * sy + lzz * sz)) * swaying;
    float tremble = flutter * min(gusty, 3.0);
    float jitter = px * 9.0 + py * 13.0 + pz * 7.0;
    float tremble_out = tremble * sin(time * 11.0 + turn * 3.0 + jitter);
    float tremble_along = tremble * 0.5 * sin(time * 8.3 + turn * 5.0 + jitter * 0.7);
    offx = offx + nx * tremble_out + dx * tremble_along;
    offy = offy + ny * tremble_out;
    offz = offz + nz * tremble_out + dz * tremble_along;
    float stem = max(h, 0.0001);
    float overx = offx;
    float overz = offz;
    if (rate_limbs > 0.0) {
        overx = leanx;
        overz = leanz;
    }
    float u = sqrt(overx * overx + overz * overz) / stem;
    if (u > 0.0001) {
        float v = min(u, 0.5);
        float past = u - v;
        float across = sin(v) * sin(v) + past * sin(2.0 * v);
        float up = 0.5 * sin(2.0 * v) + past * cos(2.0 * v);
        float less = 1.0 - across / (u * u);
        offx = offx - overx * less;
        offz = offz - overz * less;
        offy = offy - stem * (1.0 - up / u);
    }
    // VERDANT-WIND-CORE-END
    return vec3(offx, offy, offz);
}

void vertex() {
    VERTEX += verdant_wind(VERTEX, NORMAL, UV2, CUSTOM0, CUSTOM1, CUSTOM2, MODEL_MATRIX, TIME);
}

void fragment() {
    vec4 albedo = texture(albedo_texture, UV);
    ALBEDO = albedo.rgb;
    ALPHA = albedo.a;
    ALPHA_SCISSOR_THRESHOLD = alpha_scissor;
    NORMAL_MAP = texture(normal_texture, UV).rgb;
    ROUGHNESS = roughness;
    METALLIC = 0.0;
}
