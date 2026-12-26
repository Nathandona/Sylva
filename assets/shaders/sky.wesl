import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};
import super::look::{Look, noise2, steps};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let up = max(dir.y, 0.0);
    var color = mix(look.sky_low.rgb, look.sky_top.rgb, steps(pow(min(up * 1.45, 1.0), 0.8), 7.0, 0.3));

    // A pale sun, barely brighter than the silk around it.
    let sun_dir = normalize(vec3<f32>(-0.42, 0.34, -1.0));
    let sun = acos(clamp(dot(dir, sun_dir), -1.0, 1.0));
    color = mix(color, look.sun.rgb, smoothstep(0.0765, 0.075, sun));

    // Long flat clouds with rounded ends.
    let heading = atan2(dir.x, -dir.z);
    let drift = globals.time * 0.004;
    let shape = noise2(vec2<f32>(heading * 3.2 + drift, up * 17.0)) * 0.65
        + noise2(vec2<f32>(heading * 9.0 + drift * 2.0, up * 38.0)) * 0.35;
    let belt = smoothstep(0.02, 0.1, up) * smoothstep(0.62, 0.3, up);
    color = mix(color, look.mist.rgb, smoothstep(0.55, 0.57, shape) * belt * 0.55);
    color = mix(color, look.sun.rgb, smoothstep(0.66, 0.68, shape) * belt * 0.6);
    return vec4<f32>(color, 1.0);
}
