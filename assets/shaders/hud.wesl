import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import super::look::Look;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> gone: vec4<f32>;

// Bars and marks: plain colours, the same in sun and shade.
@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(raw, raw.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    out.world_position = world;
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.position = position_world_to_clip(world.xyz);
    // What hangs right in front of the camera stays in front of the world.
    if (distance(world.xyz, view.world_position.xyz) < 1.0) {
        out.position.z = out.position.w * 0.9 + out.position.z * 0.1;
    }
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Pixels leave one by one, in an even pattern, the same through all that lies on a board.
    if (gone.x > 0.0 && fract(52.9829189 * fract(dot(floor(in.position.xy), vec2<f32>(0.06711056, 0.00583715)))) < gone.x) {
        discard;
    }
    let color = look.palette[u32(round(in.uv.x))].rgb * (0.92 + in.uv_b.x * 0.16);
    // Lit from above and in front of the screen.
    let normal = normalize((view.view_from_world * vec4<f32>(in.world_normal, 0.0)).xyz);
    let light = 0.66 + 0.34 * max(normal.z, 0.0) + 0.42 * max(normal.y, 0.0);
    // Only the panes are drawn over what is behind them (`gone.y`), and say how much in `uv_b.y`.
    return vec4<f32>(color * light * (0.72 + 0.28 * in.uv.y), 1.0 - gone.y * in.uv_b.y);
}
