// Fragment shader of the plant material: Bevy's standard one, with the glow of the
// material scaled by what the vertex shader passed on (how much of it this place on
// the plant gives off, times the pulse), the colour turned to the plant's gradient by
// how far along it the vertex is, and the sheen of a thin film for iridescent parts.
// The inside of the crown gets less of the ambient light. Branch cards fade out
// edge-on. Forward pass only; glow casts no shadow, and a card
// casts its whole shadow at every angle.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};
import super::wind::{gradient, sheen, film, lightness, card_kept};

@fragment
fn fragment(
    vertex_output: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var in = vertex_output;
    // The crown shade, see `plant_vertex.wesl`; the colour itself is white.
    var shade = 1.0;
@if(VERTEX_COLORS) {
    shade = in.color.a;
    in.color = vec4<f32>(1.0);
}
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // Light from the sky reaches the inside of a crown only through its gaps.
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * shade;
// Only the shader of branch cards has the test (`WindExtension::specialize`): a shader
// that may drop a pixel is drawn more slowly, whether it drops one or not.
@if(PLANT_CARDS) {
    if !card_kept(abs(dot(normalize(in.world_normal), pbr_input.V)), in.position.xy) {
        discard;
    }
}
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

@if(VERTEX_UVS_B)
    pbr_input.material.emissive = vec4<f32>(
        pbr_input.material.emissive.rgb * in.uv_b.x,
        pbr_input.material.emissive.a
    );
@if(VERTEX_UVS_B)
    pbr_input.material.base_color = vec4<f32>(
        gradient(pbr_input.material.base_color.rgb, in.uv_b.y),
        pbr_input.material.base_color.a
    );

    let strength = sheen();
    if strength > 0.0 {
        // Both faces of a leaf shine: the film is the same seen from behind.
        let facing = abs(dot(pbr_input.N, pbr_input.V));
        let colour = film(facing);
        let base = pbr_input.material.base_color.rgb;
        // The film's hue at the brightness of what is under it, most of it where the
        // surface turns away from the eye; and highlights in the film's colour.
        let shifted = colour * (lightness(base) / max(lightness(colour), 0.08));
        let share = strength * (0.4 + 0.6 * pow(1.0 - facing, 2.0));
        pbr_input.material.base_color = vec4<f32>(
            mix(base, shifted, share),
            pbr_input.material.base_color.a
        );
        pbr_input.material.reflectance = mix(
            pbr_input.material.reflectance,
            colour,
            strength
        );
    }

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
