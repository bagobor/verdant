// Forward vertex shader of the plant material: Bevy's mesh vertex shader plus wind.
// The colour attribute holds wind weights, not a colour, so it isn't passed on; the
// colour passed on carries the crown shade in its alpha.
// The second texture coordinate is no coordinate either: its x is how much of the
// material's glow the vertex gives off, which `plant_fragment.wesl` reads.

import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::globals,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};
import super::wind::{wind_offset, limb_to_world, glow_now};

@vertex
fn vertex(
    vertex_in: Vertex,
    // The limb matrix, see `wind.wesl`.
    @location(10) limb_diagonal: vec3<f32>,
    @location(11) limb_across: vec3<f32>,
    // How much sky light reaches the vertex past the crown.
    @location(12) shade: f32,
) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);

@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);

@if(VERTEX_POSITIONS) {
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
@if(VERTEX_COLORS && VERTEX_NORMALS) {
    let offset = wind_offset(
        out.world_position.xyz,
        world_from_local[3].xyz,
        length(world_from_local[1].xyz),
        out.world_normal,
        vertex.color,
        limb_to_world(world_from_local, limb_diagonal, limb_across),
        globals.time,
    );
    out.world_position = vec4(out.world_position.xyz + offset, out.world_position.w);
}
    out.position = position_world_to_clip(out.world_position.xyz);
}

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_UVS_B && VERTEX_COLORS)
    out.uv_b.x = vertex.uv_b.x * glow_now(vertex.color, globals.time);

@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_in.instance_index
    );

// The colour's alpha carries the crown shade to the fragment shader, which takes it
// out before Bevy multiplies the base colour by the vertex colour.
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0, 1.0, 1.0, shade);

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;

@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);

    return out;
}
