// Verdant wind for Unity: moves a plant exported with `verdant export --wind-uvs` and
// imported with glTFast or UnityGLTF. Works as a Shader Graph Custom Function (File mode,
// function name VerdantWind) and as an include of a hand-written shader.
//
// Both importers mirror the file's X axis and flip V of every texture coordinate set
// (v becomes 1 - v), and put TEXCOORD_n into UVn:
//   UV1  height, lean          UV4  limb xx, yy
//   UV2  sway, flutter         UV5  limb zz, xy
//   UV3  phase, rate_limbs     UV6  limb xz, yz
// An importer that does neither needs VERDANT_MIRRORED_X and VERDANT_FLIPPED_V set to 0.
// See engine/README.md for what the values are and how to wire the graph.
//
// This file was not compiled by Unity when it was written. The lines between the CORE
// marks are checked against the Rust wind (tests/engine.rs runs them on
// engine/wind_samples.json).
#ifndef VERDANT_WIND_INCLUDED
#define VERDANT_WIND_INCLUDED

#ifndef VERDANT_MIRRORED_X
#define VERDANT_MIRRORED_X 1
#endif
#ifndef VERDANT_FLIPPED_V
#define VERDANT_FLIPPED_V 1
#endif

// The second value of a texture coordinate set as the file has it.
float VerdantSecond(float2 uv)
{
#if VERDANT_FLIPPED_V
    return 1.0 - uv.y;
#else
    return uv.y;
#endif
}

// How far the wind moves a vertex, in object space, metres.
//   positionOS, normalOS   the vertex, object space
//   uv1 to uv6             its texture coordinate sets 1 to 6
//   originWS               where the plant stands (the object's position)
//   directionOS            the wind's direction turned into object space
//                          (TransformWorldToObjectDir of (x, 0, z))
//   directionWS            where the wind blows towards on the ground: world x and z
//   strength               0 calm, 1 a fresh breeze, 3 a storm
//   gust, gustSize, gustSpeed   0.6, 0.35 (waves per metre) and 1.6 by default
//   time                   seconds
float3 VerdantWindOffset(float3 positionOS, float3 normalOS, float2 uv1, float2 uv2, float2 uv3,
    float2 uv4, float2 uv5, float2 uv6, float3 originWS, float3 directionOS, float2 directionWS,
    float strength, float gust, float gustSize, float gustSpeed, float time)
{
#if VERDANT_MIRRORED_X
    float mirror = -1.0;
#else
    float mirror = 1.0;
#endif
    float px = positionOS.x * mirror;
    float py = positionOS.y;
    float pz = positionOS.z;
    float nx = normalOS.x * mirror;
    float ny = normalOS.y;
    float nz = normalOS.z;
    float h = uv1.x;
    float lean = VerdantSecond(uv1);
    float sway = uv2.x;
    float flutter = VerdantSecond(uv2);
    float phase = uv3.x;
    float rate_limbs = VerdantSecond(uv3);
    float lxx = uv4.x;
    float lyy = VerdantSecond(uv4);
    float lzz = uv5.x;
    float lxy = VerdantSecond(uv5);
    float lxz = uv6.x;
    float lyz = VerdantSecond(uv6);
    // Where the plant stands, and the wind's direction in the world and in the plant.
    float2 blows = normalize(directionWS);
    float gust_along = originWS.x * blows.x + originWS.z * blows.y;
    float gust_across = originWS.z * blows.x - originWS.x * blows.y;
    float plant = frac(sin(originWS.x * 12.9898 + originWS.z * 78.233) * 43758.5453) * 6.2831853;
    float2 along = normalize(float2(directionOS.x * mirror, directionOS.z));
    float dx = along.x;
    float dz = along.y;
    float gust_size = gustSize;
    float gust_speed = gustSpeed;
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
    return float3(offx * mirror, offy, offz);
}

// Shader Graph Custom Function: wire Position (Object), Normal (Object), UV nodes 1 to 6,
// Object > Position, the wind's direction through Transform (World to Object, Direction),
// and the wind's settings; add Out to Position (Object) and feed the master's Position.
void VerdantWind_float(float3 PositionOS, float3 NormalOS, float2 UV1, float2 UV2, float2 UV3,
    float2 UV4, float2 UV5, float2 UV6, float3 OriginWS, float3 DirectionOS, float2 DirectionWS,
    float Strength, float Gust, float GustSize, float GustSpeed, float Time, out float3 Out)
{
    Out = VerdantWindOffset(PositionOS, NormalOS, UV1, UV2, UV3, UV4, UV5, UV6, OriginWS,
        DirectionOS, DirectionWS, Strength, Gust, GustSize, GustSpeed, Time);
}

void VerdantWind_half(half3 PositionOS, half3 NormalOS, half2 UV1, half2 UV2, half2 UV3,
    half2 UV4, half2 UV5, half2 UV6, half3 OriginWS, half3 DirectionOS, half2 DirectionWS,
    half Strength, half Gust, half GustSize, half GustSpeed, half Time, out half3 Out)
{
    Out = VerdantWindOffset(PositionOS, NormalOS, UV1, UV2, UV3, UV4, UV5, UV6, OriginWS,
        DirectionOS, DirectionWS, Strength, Gust, GustSize, GustSpeed, Time);
}

#endif
