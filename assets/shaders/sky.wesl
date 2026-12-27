import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals, fog};
import super::look::{Land, hash3, noise2, steps, told, far_at};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> land: Land;

fn clouds(heading: f32, up: f32, drift: f32) -> f32 {
    return noise2(vec2<f32>(heading * 3.2 + drift, up * 17.0)) * 0.65
        + noise2(vec2<f32>(heading * 9.0 + drift * 2.0, up * 38.0)) * 0.35;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let up = max(dir.y, 0.0);
    // Follows what was planted, the hour and the rain (see `flashes` in `look.rs`).
    let turned = fog.bi.y;
    let sky = told(fog.bi.z);
    let dusk = land.hours.dusk;
    let night = land.hours.night;
    let rain = land.hours.rain;
    let low = far_at(mix(land.now.sky_low, land.then.sky_low, turned), dusk.sky_low, night.sky_low, rain, sky);
    let top = far_at(mix(land.now.sky_top, land.then.sky_top, turned), dusk.sky_top, night.sky_top, rain, sky);
    let mist = far_at(mix(land.now.mist, land.then.mist, turned), dusk.mist, night.mist, rain, sky);
    let evening = min(sky.x, 1.0);
    let late = max(sky.x - 1.0, 0.0);
    let clear = 1.0 - sky.y;
    let sun_color = mix(mix(land.now.sun.rgb, land.then.sun.rgb, turned), dusk.sun.rgb, evening);
    var color = mix(low, top, steps(pow(min(up * 1.45, 1.0), 0.8), 7.0, 0.3));

    // Stars: small squares, some of which flicker.
    if (late > 0.0 && dir.y > 0.05) {
        let q = dir * 62.0;
        let cell = floor(q);
        let chance = hash3(cell + 0.5);
        let off = abs(q - cell - 0.5);
        if (chance > 0.955 && max(off.x, max(off.y, off.z)) < 0.1 + chance * 0.1) {
            let flicker = 0.7 + 0.3 * sin(globals.time * (1.0 + chance * 90.0 % 2.0) + chance * 9000.0);
            color = mix(color, night.sun.rgb, late * clear * flicker * smoothstep(0.05, 0.3, dir.y));
        }
    }

    // A pale sun, barely brighter than the silk around it, that sinks and reddens at dusk.
    let sun_dir = normalize(vec3<f32>(-0.42, 0.34 - evening * 0.26 - late * 0.4, -1.0));
    let sun = acos(clamp(dot(dir, sun_dir), -1.0, 1.0));
    color = mix(color, sun_color, smoothstep(0.0765, 0.075, sun) * clear);

    // The moon takes its place, with a halo of two flat washes.
    let moon_dir = normalize(vec3<f32>(0.3, late * 0.72 - 0.25, -1.0));
    let moon = acos(clamp(dot(dir, moon_dir), -1.0, 1.0));
    let halo = step(moon, 0.17) * 0.07 + step(moon, 0.115) * 0.09;
    color = mix(color, night.sun.rgb, late * clear * max(halo, smoothstep(0.0615, 0.06, moon) * 0.96));

    // Long flat clouds with rounded ends. More of them when it rains.
    let heading = atan2(dir.x, -dir.z);
    let drift = globals.time * 0.004;
    var shape = clouds(heading, up, drift) + sky.y * 0.12;
    // The circle closes in the south: the end of it becomes its beginning, or there would be a seam.
    if (heading > 2.5) {
        shape = mix(shape, clouds(heading - 6.2831853, up, drift) + sky.y * 0.12, smoothstep(2.5, 3.1415927, heading));
    }
    let belt = smoothstep(0.02, 0.1, up) * smoothstep(0.62, 0.3, up);
    color = mix(color, mist, smoothstep(0.55, 0.57, shape) * belt * (0.55 - late * clear * 0.2));
    // Lit by the sun, then by nothing but the sky.
    let lit = mix(sun_color, mist, max(late, sky.y));
    color = mix(color, lit, smoothstep(0.66, 0.68, shape) * belt * (0.6 - late * clear * 0.25));
    return vec4<f32>(color, 1.0);
}
