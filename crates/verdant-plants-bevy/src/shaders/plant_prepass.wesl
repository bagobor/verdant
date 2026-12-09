// Prepass and shadow vertex shader of the plant material: Bevy's prepass vertex shader
// plus the same wind as `plant_vertex.wesl`, so shadows move with the plants.

import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{
        mesh_functions,
        view_transformations::position_world_to_clip,
    },
};
import bevy_render::globals::Globals;
import super::wind::{wind_offset, limb_to_world};

// The prepass and shadow passes bind Bevy's clock here, not where the forward pass has
// it (`mesh_view_bindings::globals`).
@group(0) @binding(1) var<uniform> globals: Globals;

@vertex
fn vertex(
    vertex_in: Vertex,
    // The limb matrix, see `wind.wesl`.
    @location(10) limb_diagonal: vec3<f32>,
    @location(11) limb_across: vec3<f32>,
) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);

    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
@if(VERTEX_COLORS) {
    // The shadow pass has no normals; leaves flutter up and down there instead, which
    // is close enough for a shadow.
    var world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_NORMALS)
    world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
    let offset = wind_offset(
        out.world_position.xyz,
        world_from_local[3].xyz,
        length(world_from_local[1].xyz),
        world_normal,
        vertex.color,
        limb_to_world(world_from_local, limb_diagonal, limb_across),
        globals.time,
    );
    out.world_position = vec4(out.world_position.xyz + offset, out.world_position.w);
}
    out.position = position_world_to_clip(out.world_position.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_in.instance_index
    );
}

@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);

@if(MOTION_VECTOR_PREPASS) {
    // Wind is left out of the motion vectors.
    let prev_model = mesh_functions::get_previous_world_from_local(vertex_in.instance_index);
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(
        prev_model,
        vec4<f32>(vertex.position, 1.0)
    );
}

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;

@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);

    return out;
}
