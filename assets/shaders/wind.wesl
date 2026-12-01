// Wind for generated plants, shared by the forward and the prepass/shadow vertex shaders.
//
// Every vertex carries four weights (the mesh's colour attribute, `_WIND` in exported
// glTF files):
//   x  bend     height above the ground as a fraction of the plant's height
//   y  sway     how far the vertex follows the swaying of its branch
//   z  flutter  trembling of leaf and petal edges
//   w  phase    random per limb; the same for everything that grows from it, so that
//               leaves, flowers and fruits stay on their twigs

struct WindUniform {
    // xy: wind direction on the ground plane (x, z); z: strength; w: time in seconds.
    dir_strength: vec4<f32>,
    // x: bend and y: sway, as fractions of the plant's height at strength 1;
    // z: flutter in metres; w: plant height in metres.
    params: vec4<f32>,
    // x: gust amount; y: gust size (waves per metre); z: gust speed;
    // w: how fast the plant sways, 1 for one that follows the wind.
    gust: vec4<f32>,
    // x: 1 for a plant whose branches swing about the limbs they grow from.
    shape: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wind: WindUniform;

const TAU: f32 = 6.2831853;
// How much further than in wind of strength 1 the limbs of a plant swing at most.
const SWAY_ROOM: f32 = 0.6;

// World-space offset of a vertex at `world_position` with shading normal `normal`,
// belonging to a plant rooted at `origin` and scaled by `scale`.
fn wind_offset(
    world_position: vec3<f32>,
    origin: vec3<f32>,
    scale: f32,
    normal: vec3<f32>,
    weights: vec4<f32>,
) -> vec3<f32> {
    let strength = wind.dir_strength.z;
    if strength <= 0.0 {
        return vec3(0.0);
    }
    let time = wind.dir_strength.w;
    let dir = vec3(wind.dir_strength.x, 0.0, wind.dir_strength.y);
    let side = vec3(-dir.z, 0.0, dir.x);
    let height = wind.params.w * scale;

    // Gusts roll over the ground along the wind, so neighbouring plants bow in turn.
    let along = dot(origin, dir);
    let across = dot(origin, side);
    let k = wind.gust.y;
    let roll = time * wind.gust.z;
    let wave = 0.6 * sin(along * k - roll)
        + 0.4 * sin(along * k * 0.43 + across * k * 0.71 - roll * 0.67 + 1.7);
    let gusty = strength * max(1.0 + wind.gust.x * wave, 0.0);

    // No two plants move in step.
    let plant = fract(sin(dot(origin.xz, vec2(12.9898, 78.233))) * 43758.5453) * TAU;

    // The whole plant leans with the wind, most at the top, and rocks a little.
    let bend = weights.x * weights.x;
    let rate = wind.gust.w;
    let rock = 1.0 + 0.18 * sin(time * 1.3 * rate + plant);
    var offset = dir * (gusty * rock * wind.params.x * height * bend);
    let lean = offset.xz;

    // Branches swing on their own, slower than the leaves. A limb that is turned far
    // lies along the wind and is not pushed much further: past strength 1 its swing
    // grows ever more slowly, to no more than 1 + SWAY_ROOM times as far. Moved rather
    // than turned, a limb swung further would be drawn out longer.
    let phase = weights.w * TAU + plant;
    var swaying = gusty;
    if wind.shape.x > 0.5 && gusty > 1.0 {
        swaying = 1.0 + SWAY_ROOM * tanh((gusty - 1.0) / SWAY_ROOM);
    }
    let sway = weights.y * wind.params.y * height * swaying;
    offset += dir * (sway * 0.7 * sin(time * 1.9 * rate + phase));
    offset += side * (sway * 0.5 * sin(time * 1.4 * rate + phase * 1.7));
    offset.y += sway * 0.3 * sin(time * 2.3 * rate + phase * 0.6);

    // Leaves and petals tremble.
    let flutter = weights.z * wind.params.z * scale * min(gusty, 3.0);
    let jitter = dot(world_position, vec3(9.0, 13.0, 7.0));
    offset += normal * (flutter * sin(time * 11.0 + phase * 3.0 + jitter));
    offset += dir * (flutter * 0.5 * sin(time * 8.3 + phase * 5.0 + jitter * 0.7));

    // A stem that leans over gets lower, not longer. On a plant with limbs only the
    // lean of the whole plant counts: a branch that swings turns about the limb it
    // grows from, not about the ground.
    let h = max(weights.x * height, 0.0001);
    let over = select(offset.xz, lean, wind.shape.x > 0.5);
    let d = min(length(over), h * 0.95);
    offset.y -= h - sqrt(h * h - d * d);
    return offset;
}
