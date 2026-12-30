// Wind for generated plants, shared by the forward and the prepass/shadow vertex shaders.
//
// Every vertex carries four weights (the mesh's colour attribute, `_WIND` in exported
// glTF files):
//   x  bend     height above the ground as a fraction of the plant's height
//   y  sway     how far the vertex follows the swaying of its branch
//   z  flutter  trembling of leaf and petal edges
//   w  phase    random per limb; the same for everything that grows from it, so that
//               leaves, flowers and fruits stay on their twigs
//
// Two more attributes (`_LIMB_DIAGONAL` and `_LIMB_ACROSS`) hold a symmetric matrix, the
// sum of a a^T times the growth of the sway weight over every stretch of limb between the
// ground and the vertex, `a` being the stretch's direction. A vertex sways by its weight
// times the swing less that matrix times the swing: each stretch passes on only the part
// of the swing across it, so limbs turn about their feet instead of being drawn out.

struct WindUniform {
    // xy: wind direction on the ground plane (x, z); z: strength; w: seconds added to
    // the clock, see `wind_time`.
    dir_strength: vec4<f32>,
    // x: bend and y: sway, as fractions of the plant's height at strength 1;
    // z: flutter in metres; w: plant height in metres.
    params: vec4<f32>,
    // x: gust amount; y: gust size (waves per metre); z: gust speed;
    // w: how fast the plant sways, 1 for one that follows the wind.
    gust: vec4<f32>,
    // x: 1 for a plant whose branches swing about the limbs they grow from;
    // y: 1 for branch cards, which fade out as they turn edge-on to the eye;
    // z: 1 while the wind runs with the clock, 0 while it is held at one moment;
    // w: 1 for leaves with an underside of their own, up to 2 the whiter it is with down.
    shape: vec4<f32>,
    // x: how much brighter or dimmer than set the viewer shows every glow; y: 1 on
    // cards and voxels that stand for leaves with an underside of their own;
    // z: on voxels, the share of the sun's light on them that is shown.
    glow: vec4<f32>,
    // The glow's pulse. x: breaths per second; y: how far it dims, 0 to 1; z: waves
    // between the ground and the top; w: how far limbs are out of step, in breaths.
    pulse: vec4<f32>,
    // rgb: the colour a gradient along the plant turns to, linear; a: how much of it
    // the far end takes.
    tint: vec4<f32>,
    // x: iridescence, 0 to 1; y: thickness of its film, nanometres; z: how light the
    // part's own colour is; w: how pale the underside of a leaf is, 0 to 1.
    look: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wind: WindUniform;

const TAU: f32 = 6.2831853;
// How much further than in wind of strength 1 the limbs of a plant swing at most.
const SWAY_ROOM: f32 = 0.6;
// Half the steepest a stem leans from upright in any wind, in radians.
const STEEPEST: f32 = 0.5;

// The limb matrix of a vertex in world space, from its two attributes in the plant's own.
fn limb_to_world(
    world_from_local: mat4x4<f32>,
    diagonal: vec3<f32>,
    across: vec3<f32>,
) -> mat3x3<f32> {
    let m = mat3x3(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
    let local = mat3x3(
        vec3(diagonal.x, across.x, across.y),
        vec3(across.x, diagonal.y, across.z),
        vec3(across.y, across.z, diagonal.z),
    );
    // Turned with the plant; its scale is taken out again.
    let scale = dot(m[1], m[1]);
    return m * local * transpose(m) * (1.0 / max(scale, 1e-12));
}

// The moment the wind is at, in seconds, from Bevy's clock (`globals.time`). The clock
// is shared by every view and pass, so the materials stay the same from frame to frame:
// writing the time into thousands of materials each frame made Bevy prepare all of
// them again every frame. The clock wraps after an hour, and the wind jumps then.
fn wind_time(clock: f32) -> f32 {
    return wind.dir_strength.w + wind.shape.z * clock;
}

// How much of its glow a vertex with the wind weights `weights` gives off now: the
// viewer's gain, less the dip of the pulse where it has got to. The pulse reads the
// height and the phase the wind uses, so whatever grows from a limb pulses with it.
fn glow_now(weights: vec4<f32>, clock: f32) -> f32 {
    let breath = wind_time(clock) * wind.pulse.x - weights.x * wind.pulse.z
        + weights.w * wind.pulse.w;
    return wind.glow.x * (1.0 - wind.pulse.y * (0.5 - 0.5 * cos(TAU * breath)));
}

fn lightness(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.3, 0.55, 0.15));
}

// The colour of a place whose own colour is `base` and which is `along` of the way (0
// to 1) to the far end of the plant's gradient. The new colour keeps the light and dark
// of what it covers, so bark stays bark.
fn gradient(base: vec3<f32>, along: f32) -> vec3<f32> {
    let k = clamp(along, 0.0, 1.0) * wind.tint.a;
    let light = clamp(lightness(base) / max(wind.look.z, 0.004), 0.55, 1.5);
    return mix(base, wind.tint.rgb * light, k);
}

// A leaf seen from below: the colour of its underside, where that is paler than its
// top (the white bands under a fir's needles). `base` is the top's colour, linear.
fn underside(base: vec3<f32>) -> vec3<f32> {
    return mix(base, vec3<f32>(0.2, 0.3, 0.2), wind.look.w);
}

// The same for a leaf whose picture says where its veins are (the alpha of its normal
// map, `veins`): above a half the main veins, pale and downy, below it the fine net, dark
// green lines on the matt grey-green blade.
fn veined_underside(base: vec3<f32>, veins: f32) -> vec3<f32> {
    let felt = clamp(wind.shape.w - 1.0, 0.0, 1.0);
    let matt = mix(vec3<f32>(0.25, 0.34, 0.2), vec3<f32>(0.64, 0.68, 0.54), felt);
    let blade = mix(base, matt, wind.look.w);
    let raised = clamp(veins * 2.0 - 1.0, 0.0, 1.0);
    let net = clamp(1.0 - veins * 2.0, 0.0, 1.0);
    // On white down the veins are the darker, yellower lines.
    let ridge = blade * mix(vec3<f32>(1.5, 1.45, 1.35), vec3<f32>(0.82, 0.86, 0.55), felt);
    let line = blade * vec3<f32>(0.5, 0.62, 0.42);
    return mix(mix(blade, line, net), ridge, raised);
}

// What the sun shining through such a leaf looks like from below: yellower than the light
// off it, and brightest in the veins, which have the least green in them.
fn through_leaf(base: vec3<f32>, veins: f32) -> vec3<f32> {
    let vein = clamp(abs(veins * 2.0 - 1.0), 0.0, 1.0);
    // Down holds back part of it.
    let felt = clamp(wind.shape.w - 1.0, 0.0, 1.0);
    return base * mix(vec3<f32>(2.1, 1.5, 1.6), vec3<f32>(3.9, 2.5, 2.8), vein) * (1.0 - 0.4 * felt);
}

// How much of a pixel of a card shows undersides of leaves, from its normal map. The alpha
// says it for the front. From behind, the tops there are undersides and those tops: what is
// left of the leaves, which the blue channel says (see `NO_LEAF` in cards.rs).
fn card_below(map: vec4<f32>, is_front: bool) -> f32 {
    let leaves = (map.b * 255.0 - 191.0) / 64.0;
    return select(max(leaves - map.a, 0.0), map.a, is_front);
}

// The normal in that map, as the picture of a normal map holds it: z is what x and y leave.
fn card_normal(map: vec4<f32>) -> vec3<f32> {
    let across = map.rg * 2.0 - 1.0;
    return vec3<f32>(map.rg, 0.5 + 0.5 * sqrt(max(1.0 - dot(across, across), 0.0)));
}

// The share of the sun's light on a voxel that reaches the leaves it stands for, the rest
// of which stand in the shade of others.
fn voxel_sun() -> f32 {
    return wind.glow.z;
}

struct FarLeaves {
    // The base colour of tops and undersides together, and the share of the light on it
    // that comes through from the other face.
    base: vec3<f32>,
    transmission: f32,
    // The share of undersides in the light that is sent back.
    below: f32,
};

// Tops of colour `base` and undersides of the same leaves, `below` of the pixel, as one
// surface that lets `transmission` of the light through.
fn far_leaves(base: vec3<f32>, transmission: f32, below: f32) -> FarLeaves {
    let under = veined_underside(base, 0.5) * below;
    let back = (base * (1.0 - below) + under) * (1.0 - transmission);
    let through = mix(base, through_leaf(base, 0.5), below) * transmission;
    let all = back + through;
    return FarLeaves(
        all,
        lightness(through) / max(lightness(all), 1e-4),
        lightness(under) * (1.0 - transmission) / max(lightness(back), 1e-4),
    );
}

// How strong the plant's iridescence is, 0 to 1.
fn sheen() -> f32 {
    return wind.look.x;
}

// The colour a thin film of the plant's thickness sends back to an eye that sees the
// surface at `facing`, the cosine between the surface normal and the way to the eye:
// light that went through the film and back is in or out of step with the light off
// its top, by wavelength. A film looked at more from the side is a shorter way round.
fn film(facing: f32) -> vec3<f32> {
    let ior = 1.3;
    let inside = sqrt(1.0 - (1.0 - facing * facing) / (ior * ior));
    let path = 2.0 * ior * wind.look.y * inside;
    return 0.5 + 0.5 * cos(TAU * path / vec3(650.0, 532.0, 450.0));
}

// World-space offset of a vertex at `world_position` with shading normal `normal`,
// belonging to a plant rooted at `origin` and scaled by `scale`. `limb` is from
// `limb_to_world`; `clock` is `globals.time`.
fn wind_offset(
    world_position: vec3<f32>,
    origin: vec3<f32>,
    scale: f32,
    normal: vec3<f32>,
    weights: vec4<f32>,
    limb: mat3x3<f32>,
    clock: f32,
) -> vec3<f32> {
    let strength = wind.dir_strength.z;
    if strength <= 0.0 {
        return vec3(0.0);
    }
    let time = wind_time(clock);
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

    // Branches swing on their own, slower than the leaves, each stretch of limb turning
    // across itself. A limb that is turned far lies along the wind and is not pushed
    // much further: past strength 1 its swing grows ever more slowly, to no more than
    // 1 + SWAY_ROOM times as far.
    let phase = weights.w * TAU + plant;
    var swaying = gusty;
    if wind.shape.x > 0.5 && gusty > 1.0 {
        swaying = 1.0 + SWAY_ROOM * tanh((gusty - 1.0) / SWAY_ROOM);
    }
    let swing = dir * (0.7 * sin(time * 1.9 * rate + phase))
        + side * (0.5 * sin(time * 1.4 * rate + phase * 1.7))
        + vec3(0.0, 0.3 * sin(time * 2.3 * rate + phase * 0.6), 0.0);
    offset += (swing * weights.y - limb * swing) * (wind.params.y * height * swaying);

    // Leaves and petals tremble.
    let flutter = weights.z * wind.params.z * scale * min(gusty, 3.0);
    let jitter = dot(world_position, vec3(9.0, 13.0, 7.0));
    offset += normal * (flutter * sin(time * 11.0 + phase * 3.0 + jitter));
    offset += dir * (flutter * 0.5 * sin(time * 8.3 + phase * 5.0 + jitter * 0.7));

    // A stem that leans over gets lower, not longer: it bends in an arc that keeps its
    // length, steeper with height up to 2 STEEPEST from upright, and runs straight on
    // from there. However hard the wind blows, the plant is neither drawn out nor
    // pressed into the ground. On a plant with limbs only the lean of the whole plant
    // counts: a branch that swings turns about the limb it grows from, not about the
    // ground.
    let h = max(weights.x * height, 0.0001);
    let over = select(offset.xz, lean, wind.shape.x > 0.5);
    let u = length(over) / h;
    if u > 1e-4 {
        let v = min(u, STEEPEST);
        let past = u - v;
        // How far across and how high the vertex ends up, as shares of h, times u.
        let across = sin(v) * sin(v) + past * sin(2.0 * v);
        let up = 0.5 * sin(2.0 * v) + past * cos(2.0 * v);
        let less = 1.0 - across / (u * u);
        offset.x -= over.x * less;
        offset.z -= over.y * less;
        offset.y -= h * (1.0 - up / u);
    }
    return offset;
}

// Cards from the far levels fade out as they turn edge-on to the eye, where a card is a
// thin line of leaves; the cluster's other cards, facing other ways, show it there.
// `facing` is |n·v| with the card's own normal. Pixels are dropped in a fixed pattern
// (interleaved gradient noise), so the fade dissolves the card instead of thinning
// its leaves. Below FADE_FROM nothing of the card is left, above FADE_TO all of it.
const FADE_FROM: f32 = 0.2;
const FADE_TO: f32 = 0.45;

fn card_kept(facing: f32, pixel: vec2<f32>) -> bool {
    if wind.shape.y <= 0.0 {
        return true;
    }
    let shown = smoothstep(FADE_FROM, FADE_TO, facing);
    let noise = fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715))));
    return shown > noise;
}
