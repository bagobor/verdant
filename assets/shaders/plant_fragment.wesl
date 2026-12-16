// Fragment shader of the plant material: Bevy's standard one, with the glow of the
// material scaled by what the vertex shader passed on (how much of it this place on
// the plant gives off, times the pulse), the colour turned to the plant's gradient by
// how far along it the vertex is, and the sheen of a thin film for iridescent parts.
// The inside of the crown gets less of the ambient light. A leaf with an underside of its
// own is lit there as a face that looks down, with the light that comes through it added
// in a colour of its own. Branch cards fade out
// edge-on. Forward pass only; glow casts no shadow, and a card
// casts its whole shadow at every angle.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::{
        STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
        STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS,
        STANDARD_MATERIAL_FLAGS_ALPHA_MODE_ALPHA_TO_COVERAGE,
    },
};
import bevy_pbr::render::pbr_bindings::{normal_map_texture, normal_map_sampler};
import super::wind::{
    gradient, sheen, film, lightness, card_kept, underside, veined_underside, through_leaf,
};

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
    // Alpha to coverage: the mask's edge sharpened to the width of a pixel, so the
    // samples a pixel covers follow the cut-out's edge at the cutoff instead of the
    // blurred alpha of a mip level, which would thin needles with distance. Without
    // multisampling Bevy cuts at the cutoff, and the cut falls where it did.
    let alpha = pbr_input.material.base_color.a;
    let width = max(fwidth(alpha), 1e-4);
    let mode = pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS;
    if mode == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_ALPHA_TO_COVERAGE {
        let covered = (alpha - pbr_input.material.alpha_cutoff) / width + 0.5;
        // No sample covered: dropped, as a cut-out drops it. Without this every pixel
        // of a mostly empty needle card is shaded, which cost the taiga a third more.
        if covered <= 0.0 {
            discard;
        }
        pbr_input.material.base_color.a = min(covered, 1.0);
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

// Sampled on both faces: a sample in a branch has no mip level.
@if(PLANT_UNDERSIDES)
    let veins = textureSample(normal_map_texture, normal_map_sampler, in.uv).a;
@if(PLANT_UNDERSIDES)
    var through = vec3<f32>(0.0);
    if !is_front {
@if(PLANT_UNDERSIDES) {
        let top = pbr_input.material.base_color.rgb;
        through = through_leaf(top, veins);
        pbr_input.material.base_color =
            vec4<f32>(veined_underside(top, veins), pbr_input.material.base_color.a);
        // The relief of the top from behind: its grooves are ridges here.
        pbr_input.N = -pbr_input.N;
        pbr_input.world_normal = -pbr_input.world_normal;
        // No wax on it: it doesn't shine.
        pbr_input.material.perceptual_roughness = 0.9;
        pbr_input.material.reflectance = pbr_input.material.reflectance * 0.5;
}
@else {
        pbr_input.material.base_color = vec4<f32>(
            underside(pbr_input.material.base_color.rgb),
            pbr_input.material.base_color.a
        );
}
    }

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
@if(PLANT_UNDERSIDES) {
        if !is_front {
            // Bevy lights a face and what comes through it in one colour. Here the light
            // through the leaf is summed apart, with nothing sent back.
            var behind = pbr_input;
            behind.material.base_color = vec4<f32>(
                through * pbr_input.material.diffuse_transmission,
                pbr_input.material.base_color.a
            );
            behind.material.diffuse_transmission = 1.0;
            behind.material.reflectance = vec3<f32>(0.0);
            behind.material.emissive = vec4<f32>(0.0);
            let lit_through = apply_pbr_lighting(behind);
            pbr_input.material.base_color = vec4<f32>(
                pbr_input.material.base_color.rgb
                    * (1.0 - pbr_input.material.diffuse_transmission),
                pbr_input.material.base_color.a
            );
            pbr_input.material.diffuse_transmission = 0.0;
            // The ground sends sunlight back up, which the even light of the sky leaves out.
            // How much was set by eye, beside photographs of both faces of one leaf.
            pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * 3.0;
            out.color = apply_pbr_lighting(pbr_input);
            out.color = vec4<f32>(out.color.rgb + lit_through.rgb, out.color.a);
        } else {
            out.color = apply_pbr_lighting(pbr_input);
        }
}
@else
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
