import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::view_transformations::{position_view_to_clip, position_world_to_clip};
import super::look::Look;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> gone: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> relief: Relief;

struct Relief {
    at: vec4<f32>,
    way: vec4<f32>,
    size: vec4<f32>,
}

// The tag of what hangs from the camera and is placed from the eye, not in the world. See `eye.rs`.
const FROM_EYE: u32 = 1u;

fn to_clip(at: vec3<f32>, raw: u32) -> vec4<f32> {
    if (mesh_functions::get_tag(raw) == FROM_EYE) {
        return position_view_to_clip(at);
    }
    return position_world_to_clip(at);
}

// The slant at which the small map is seen, from level: sine and cosine of 52 degrees.
const TIP: vec2<f32> = vec2<f32>(0.788, 0.616);
// Half the number of columns along a side of its land.
const HALF: f32 = 25.0;

// A vertex of the land of the small map. It comes as columns in metres around where it was built,
// `uv_b.y` saying which. What is outside the circle is pushed onto its edge, which makes the cut
// side of the block, and a column wholly outside is made into nothing.
fn tipped(position: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, uv_b: vec2<f32>, raw: u32) -> VertexOutput {
    var out: VertexOutput;
    let which = u32(round(uv_b.y));
    let middle = (vec2<f32>(f32(which % 64u), f32(which / 64u)) - HALF) * relief.way.z - relief.at.xy;
    let reach = relief.at.z;
    if (length(max(abs(middle) - vec2<f32>(relief.way.z * 0.5), vec2<f32>(0.0))) >= reach) {
        out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    var p = position.xz - relief.at.xy;
    var n = normal;
    let far = length(p);
    if (far > reach - 0.01) {
        p *= reach / max(far, reach);
        // The cut side faces out, whichever side of its column it was.
        if (n.y < 0.5) {
            n = vec3<f32>(p.x, 0.0, p.y) / reach;
        }
    }
    let k = relief.size.x;
    // Heights are soft at both ends, so that a cliff never hides the hero. Far below stand the foot
    // of the block and the lip of lacquer under it.
    var y = (position.y - relief.at.w) * k * relief.way.w;
    let most = select(relief.size.z, relief.size.y, y > 0.0);
    y = most * tanh(y / most);
    if (position.y < -9000.0) {
        y = -relief.size.w + select(0.0, 2.0, position.y > -95000.0);
    }
    let s = relief.way.x;
    let c = relief.way.y;
    let right = p.x * c - p.y * s;
    let ahead = -p.x * s - p.y * c;
    let spot = vec2<f32>(right * k, ahead * k * TIP.x + y * TIP.y);
    let world_from_local = mesh_functions::get_world_from_local(raw);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(spot, 0.0, 1.0));
    out.world_position = world;
    out.position = to_clip(world.xyz, raw);
    // Flat on the screen, so that the perspective of the eye never leans it. The depth says only
    // what hides what, behind the signs and before the world.
    let near = -ahead * k * TIP.y + y * TIP.x;
    out.position.z = out.position.w * (0.912 + near * 0.00008);
    // Lit from high on the left.
    var light = 1.12;
    if (n.y < 0.5) {
        light = 0.74 - 0.2 * (n.x * c - n.z * s);
    }
    out.world_normal = vec3<f32>(0.0);
    out.uv = vec2<f32>(uv.x, uv.y * light);
    out.uv_b = uv_b;
    return out;
}

// Bars and marks: plain colours, the same in sun and shade.
@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(raw, raw.instance_index);
    if (relief.at.z > 0.0) {
        return tipped(v.position, v.normal, v.uv, v.uv_b, raw.instance_index);
    }
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    out.world_position = world;
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.position = to_clip(world.xyz, raw.instance_index);
    let from_eye = mesh_functions::get_tag(raw.instance_index) == FROM_EYE;
    // The fragment shader lights it from the eye.
    if (!from_eye) {
        out.world_normal = (view.view_from_world * vec4<f32>(out.world_normal, 0.0)).xyz;
    }
    // What hangs right in front of the camera stays in front of the world.
    if (from_eye || distance(world.xyz, view.world_position.xyz) < 1.0) {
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
    // The land of the small map was lit where it was shaped, and says how much.
    if (relief.at.z > 0.0) {
        return vec4<f32>(color * in.uv.y, 1.0);
    }
    // Lit from above and in front of the screen.
    let normal = normalize(in.world_normal);
    let light = 0.66 + 0.34 * max(normal.z, 0.0) + 0.42 * max(normal.y, 0.0);
    return vec4<f32>(color * light * (0.72 + 0.28 * in.uv.y), 1.0);
}
