import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::skinning;
import bevy_pbr::render::mesh_view_bindings::{view, globals, fog};
import bevy_pbr::render::shadows::fetch_directional_shadow;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import super::look::{Look, hash3, noise2, steps};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

const WATER: u32 = 13u;
const GLOW: u32 = 18u;
// This one and those after it: ember, sprout, ice, petal, flame.
const EMBER: u32 = 25u;
const GROUND_VOXEL: f32 = 0.25;

// uv = (material, occlusion), uv_b = (tone of this voxel, wind)
@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(raw, raw.instance_index);
    @if(SKINNED)
    let world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, raw.instance_index);
    @if(!SKINNED)
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));

    let gust = 0.6 + 0.4 * sin(globals.time * 0.5 + world.x * 0.06);
    let phase = globals.time * 1.5 + world.x * 0.35 + world.z * 0.27;
    world.x += sin(phase) * v.uv_b.y * gust;
    world.z += cos(phase * 0.8) * v.uv_b.y * gust * 0.6;

    out.world_position = world;
    @if(SKINNED)
    out.world_normal = skinning::skin_normals(world_from_local, v.normal);
    @if(!SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, raw.instance_index);
    out.position = position_world_to_clip(world.xyz);
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    return out;
}

fn into_distance(color: vec3<f32>, position: vec3<f32>, away: f32) -> vec3<f32> {
    let d = look.distances;
    let tint = smoothstep(d.x, d.y, away);
    let grey = dot(color, vec3<f32>(0.3, 0.55, 0.15));
    var c = mix(color, look.far_ink.rgb * (0.55 + grey * 1.1), tint * 0.86);

    let fade = pow(clamp((away - d.z) / (d.w - d.z), 0.0, 1.0), 0.75);
    // Feet of the mountains vanish while their tops stay drawn.
    let wave = noise2(position.xz * 0.012) * 12.0;
    let low = 1.0 - smoothstep(look.mist_height.x, look.mist_height.y + wave, position.y);
    let valley = low * smoothstep(45.0, 230.0, away);
    return mix(c, look.mist.rgb, clamp(1.0 - (1.0 - fade) * (1.0 - valley * 0.96), 0.0, 1.0));
}

fn sky_seen_in(dir: vec3<f32>) -> vec3<f32> {
    return mix(look.sky_low.rgb, look.sky_top.rgb, steps(clamp(dir.y * 1.4, 0.0, 1.0), 5.0, 0.3));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let position = in.world_position.xyz;
    let normal = normalize(in.world_normal);
    let to_eye = view.world_position.xyz - position;
    let away = length(to_eye);
    let material = u32(round(in.uv.x));

    // Ground faces are merged, so each of its voxels finds its own tone here.
    var tone = in.uv_b.x;
    if (tone < 0.0) {
        tone = hash3(floor((position - normal * 0.02) / GROUND_VOXEL) + 0.5);
    }
    var albedo = look.palette[material].rgb * (0.88 + tone * 0.24);

    let view_z = (view.view_from_world * vec4<f32>(position, 1.0)).z;
    let facing = dot(normal, look.sun_direction.xyz);
    var sunlit = 0.0;
    if (facing > 0.0) {
        sunlit = fetch_directional_shadow(0u, in.world_position, normal, view_z, in.position.xy);
    }
    // Three flat values: full light, glancing light, shade.
    let light = sunlit * smoothstep(0.03, 0.09, facing) * (0.62 + 0.38 * smoothstep(0.42, 0.5, facing));

    if (material == GLOW || material >= EMBER) {
        return vec4<f32>(into_distance(albedo * 1.05, position, away), 1.0);
    }

    let open = 0.48 + 0.52 * in.uv.y;
    let from_sky = 0.8 + 0.3 * max(normal.y, 0.0) - 0.16 * max(-normal.y, 0.0);
    var ink = look.shadow_ink.rgb * look.shadow_ink.a * open * from_sky;
    ink += look.light_ink.rgb * look.light_ink.a * light * (0.75 + 0.25 * in.uv.y);

    // Lamps of the biome, then the three lights of magic (see `flashes` in `look.rs`).
    for (var i = 0u; i < 11u; i++) {
        var lamp = vec4<f32>(fog.be, fog.directional_light_exponent);
        if (i < 8u) {
            lamp = look.glows[i];
        } else if (i == 8u) {
            lamp = fog.base_color;
        } else if (i == 9u) {
            lamp = fog.directional_light_color;
        }
        if (lamp.w > 0.0) {
            let to_lamp = lamp.xyz - position;
            let near = clamp(1.0 - length(to_lamp) / lamp.w, 0.0, 1.0);
            let side = 0.45 + 0.55 * max(dot(normal, normalize(to_lamp)), 0.0);
            ink += look.glow.rgb * steps(near * near, 4.0, 0.35) * side * 0.9;
        }
    }
    var color = albedo * ink;

    if (material == WATER) {
        let toward = -to_eye / away;
        let ripple = noise2(position.xz * vec2<f32>(0.9, 5.0) + vec2<f32>(globals.time * 0.55, 0.0));
        let mirrored = sky_seen_in(vec3<f32>(toward.x, -toward.y, toward.z));
        color = mix(color, mirrored, 0.25 + 0.4 * pow(1.0 - clamp(-toward.y, 0.0, 1.0), 2.0));
        color = mix(color, look.mist.rgb, smoothstep(0.74, 0.77, ripple) * 0.6);
        color *= mix(vec3<f32>(0.72, 0.8, 0.88), vec3<f32>(1.0), sunlit);
    }
    return vec4<f32>(into_distance(color, position, away), 1.0);
}
