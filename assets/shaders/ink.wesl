import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::skinning;
import bevy_pbr::render::mesh_view_bindings::{view, globals, fog};
import bevy_pbr::render::shadows::fetch_directional_shadow;
import bevy_pbr::render::view_transformations::position_world_to_clip;
import super::look::{Land, hash3, noise2, steps, told, ink_at, far_at};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> land: Land;

const WATER: u32 = 13u;
const GLOW: u32 = 18u;
// This one and those after it: ember, sprout, ice, petal, flame.
const EMBER: u32 = 25u;
const CLOUD: u32 = 31u;
const GROUND_VOXEL: f32 = 0.25;
const LEAF_LIGHT: u32 = 7u;
const LEAF_DARK: u32 = 9u;
const ROCK: u32 = 11u;
const ROCK_DARK: u32 = 12u;
const GRASS: u32 = 14u;
const FLOWER: u32 = 22u;
// Whatever walks stays below this, so patterns that depend on the place do not run over it.
const CANOPY: f32 = 4.5;

// uv = (material, occlusion), uv_b = (tone of this voxel, wind)
@if(PACKED)
struct Corner {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) face: vec2<u32>,
}

// The land is packed (see `packed` in `meshing.rs`): reading a corner costs more than moving it.
@if(PACKED)
@vertex
fn vertex(raw: Corner) -> VertexOutput {
    let face = unpack4x8unorm(raw.face.y);
    // The last tone means that the ground picks its own.
    let tone = select(face.z, -1.0, face.z == 1.0);
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    var out: VertexOutput;
    out.world_position = blown(world_from_local * vec4<f32>(raw.position, 1.0), face.w * 0.25);
    out.world_normal = (world_from_local * vec4<f32>(unpack4x8snorm(raw.face.x).xyz, 0.0)).xyz;
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = vec2<f32>(f32(raw.face.y & 255u), face.y);
    out.uv_b = vec2<f32>(tone, face.w * 0.25);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = raw.instance_index;
    return out;
}

// Whether this point of the screen shows something that comes or goes (see `fade.rs`).
@if(FADES)
fn shows(tag: u32, at: vec2<f32>) -> bool {
    let age = globals.time - f32(tag & 0x7fffffffu) * 0.001;
    // The clock starts again after an hour. A hair below nothing is only rounding: what has just come
    // would be whole for one frame.
    let done = select(clamp(age / 0.5, 0.0, 1.0), 1.0, age < -1.0);
    let grain = fract(52.9829189 * fract(dot(floor(at), vec2<f32>(0.06711056, 0.00583715))));
    return (grain < done) != ((tag >> 31u) == 1u);
}

// Where the wind has moved something.
fn blown(still: vec4<f32>, sway: f32) -> vec4<f32> {
    var world = still;
    if (sway != 0.0) {
        let gust = 0.6 + 0.4 * sin(globals.time * 0.5 + world.x * 0.06);
        let phase = globals.time * 1.5 + world.x * 0.35 + world.z * 0.27;
        world.x += sin(phase) * sway * gust;
        world.z += cos(phase * 0.8) * sway * gust * 0.6;
    }
    return world;
}

@if(!PACKED)
@vertex
fn vertex(raw: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(raw, raw.instance_index);
    @if(SKINNED)
    let world_from_local = skinning::skin_model(v.joint_indices, v.joint_weights, raw.instance_index);
    @if(!SKINNED)
    let world_from_local = mesh_functions::get_world_from_local(raw.instance_index);
    let world = blown(mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0)), v.uv_b.y);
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

// Sky, light and mist slowly go from one look to another, as the hero walks from region to region
// or a seed is planted (see `Air` in `grown.rs`).
fn turned(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return mix(a, b, fog.bi.y);
}

// How one region passes into the next. The same as `mingle.rs` of worldgen, where trees and walls
// read it: change one and the other.
fn dice(cell: vec2<f32>, salt: u32) -> f32 {
    let c = vec2<u32>(vec2<i32>(cell));
    var h = (c.x * 374761393u) ^ (c.y * 668265263u) ^ (salt * 2246822519u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffffu) / 16777216.0;
}

fn smooth_noise(p: vec2<f32>, salt: u32) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let u = f * f * (3.0 - 2.0 * f);
    let near = mix(dice(cell, salt), dice(cell + vec2<f32>(1.0, 0.0), salt), u.x);
    let far = mix(dice(cell + vec2<f32>(0.0, 1.0), salt), dice(cell + vec2<f32>(1.0, 1.0), salt), u.x);
    return mix(near, far, u.y);
}

// The region a place is in. Across a border, tongues, patches and then blocks of both lie side by
// side.
fn region_of(position: vec3<f32>) -> vec4<f32> {
    var first = land.regions[0];
    // Most of what is seen lies well inside the region one stands in.
    if (distance(position.xz, first.xy) < land.inside.x) {
        return first;
    }
    let salt = u32(land.inside.y);
    let q = position.xz / 150.0;
    let bent = position.xz + (vec2<f32>(smooth_noise(q, salt), smooth_noise(q, salt + 1u)) - 0.5) * 60.0;
    var second = first;
    var best = distance(bent, first.xy);
    var other = 1.0e9;
    for (var i = 1u; i < 8u; i++) {
        let region = land.regions[i];
        if (region.z < 0.0) {
            break;
        }
        let away = distance(bent, region.xy);
        if (away < best) {
            second = first;
            other = best;
            first = region;
            best = away;
        } else if (away < other) {
            second = region;
            other = away;
        }
    }
    let width = land.inside.z;
    if (other - best >= width) {
        return first;
    }
    // In the order of their heart-trees, as in the world.
    var a = first;
    var b = second;
    var closer = best - other;
    if (second.x < first.x || (second.x == first.x && second.y < first.y)) {
        a = second;
        b = first;
        closer = other - best;
    }
    let block = floor(position.xz / 0.5);
    let middle = (block + 0.5) * 0.5;
    let n = smooth_noise(middle / 34.0, salt + 2u) * 0.55 + smooth_noise(middle / 8.0, salt + 3u) * 0.3 + dice(block, salt + 4u) * 0.15;
    if (smoothstep(0.24, 0.76, n) < smoothstep(-width, width, closer)) {
        return b;
    }
    return a;
}

// The wave that leaves the heart-tree when a seed is planted: how much of it has come here.
fn reached(position: vec3<f32>, region: vec4<f32>) -> f32 {
    // Long gone by.
    if (region.w < 100.0 || fog.bi.x > 1.0e5) {
        return 1.0;
    }
    let ragged = hash3(floor(position / GROUND_VOXEL) + 0.5) * 3.0;
    return 1.0 - smoothstep(fog.bi.x - 1.5, fog.bi.x, distance(position.xz, region.xy) + ragged);
}

// Colour of something where the seed has grown.
fn grown(next: u32, away: f32, material: u32, position: vec3<f32>, normal: vec3<f32>, is_ground: bool, tip: f32) -> vec3<f32> {
    let cover = land.looks[next].cover;
    let crown = land.looks[next].crown;
    let growth = land.looks[next].growth;
    var color = land.looks[next].palette[material].rgb;
    let near = 1.0 - smoothstep(crown.w * 0.35, crown.w, away);
    let voxel = floor((position - normal * 0.02) / GROUND_VOXEL);
    if (material >= LEAF_LIGHT && material <= LEAF_DARK && position.y > CANOPY) {
        // Seen from below most of the time, so it is brighter than its colour.
        if (near > 0.1 && noise2(position.xz * 0.33 + position.y * 0.21) > 1.0 - near * 0.62) {
            let kind = select(crown.rgb, land.looks[next].palette[FLOWER].rgb, noise2(position.zx * 0.21 + 9.0) > 0.62);
            color = kind * (1.05 + 0.2 * f32(material == LEAF_LIGHT));
        }
        // Snow lies on top, and hangs over the sides here and there.
        if (growth.z > 0.0 && normal.y > -0.3) {
            let hangs = away < 80.0 && hash3(floor(position / 0.4) + 0.5) > 0.6;
            if (normal.y > 0.45 || hangs) {
                color = cover.rgb;
            }
        }
    } else if (is_ground && normal.y > 0.5 && position.y > -0.2) {
        let share = cover.w * (1.0 + near * 0.9);
        var pattern = 0.0;
        if (growth.x > 0.5) {
            pattern = hash3(floor(vec3<f32>(position.x, 0.0, position.z) / 0.09) + 0.5);
        } else {
            pattern = noise2(voxel.xz * 0.13) * 0.8 + hash3(voxel) * 0.2;
        }
        color = mix(color, cover.rgb, step(1.0 - share, pattern));
    } else if ((material == ROCK || material == ROCK_DARK) && normal.y > 0.6 && growth.z > 0.0) {
        color = cover.rgb;
    } else if (material == GRASS && tip > 0.036 && noise2(position.xz * 0.6) < growth.y) {
        color = cover.rgb;
    }
    return color;
}

fn mist_now() -> vec3<f32> {
    return far_at(turned(land.now.mist, land.then.mist), land.hours.dusk.mist, land.hours.night.mist, land.hours.rain, told(fog.bi.z));
}

// From where valleys fill with mist, in metres.
const VALLEY: f32 = 45.0;

fn into_distance(color: vec3<f32>, position: vec3<f32>, away: f32) -> vec3<f32> {
    let sky = told(fog.bi.z);
    // Rain brings the mist closer.
    let d = turned(land.now.distances, land.then.distances) * mix(1.0, land.hours.wet.z, sky.y);
    var c = color;
    if (away > d.x) {
        let far = far_at(turned(land.now.far_ink, land.then.far_ink), land.hours.dusk.far_ink, land.hours.night.far_ink, land.hours.rain, sky);
        let grey = dot(color, vec3<f32>(0.3, 0.55, 0.15));
        c = mix(color, far * (0.55 + grey * 1.1), smoothstep(d.x, d.y, away) * 0.86);
    }
    // Neither has begun yet.
    if (away < min(d.z, VALLEY)) {
        return c;
    }
    let fade = pow(clamp((away - d.z) / (d.w - d.z), 0.0, 1.0), 0.75);
    // Feet of the mountains vanish while their tops stay drawn.
    let wave = noise2(position.xz * 0.012) * 12.0;
    let edges = turned(land.now.mist_height, land.then.mist_height);
    let low = 1.0 - smoothstep(edges.x, edges.y + wave, position.y);
    let valley = low * smoothstep(VALLEY, 230.0, away);
    return mix(c, mist_now(), clamp(1.0 - (1.0 - fade) * (1.0 - valley * 0.96), 0.0, 1.0));
}

// What one lamp (position, reach) gives here.
fn lamp(at: vec4<f32>, position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let to_lamp = at.xyz - position;
    let apart = dot(to_lamp, to_lamp);
    if (apart >= at.w * at.w) {
        return 0.0;
    }
    let near = 1.0 - sqrt(apart) / at.w;
    let side = 0.45 + 0.55 * max(dot(normal, normalize(to_lamp)), 0.0);
    return steps(near * near, 4.0, 0.35) * side * 0.9;
}

// The pool of a lit lamp of a mine (a reach of 64 m more marks it): the very circle the rules hold
// the lizards out of (`Lamps::lights`), by the voxels of the ground. 2 inside it, 1 on its edge.
fn pool(at: vec4<f32>, position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let radius = at.w - 64.0;
    // The lamp hangs 1.6 m over its floor, and holds that floor to 2.5 m over or under.
    let high = at.y - position.y;
    if (high < -0.9 || high > 4.1) {
        return 0.0;
    }
    let voxel = (floor((position.xz - normal.xz * 0.02) / GROUND_VOXEL) + 0.5) * GROUND_VOXEL;
    let apart = distance(at.xz, voxel);
    if (apart >= radius) {
        return 0.0;
    }
    return select(2.0, 1.0, apart > radius - 0.35);
}

/// One of the three lights of magic. A reach of 32 m more marks a lamp that is carried in the dark:
/// it is taken off, and the light is twice as strong.
fn magic(at: vec4<f32>, position: vec3<f32>, normal: vec3<f32>) -> f32 {
    let carried = step(32.0, at.w);
    return lamp(vec4<f32>(at.xyz, at.w - 32.0 * carried), position, normal) * (1.0 + carried);
}

fn sky_seen_in(dir: vec3<f32>) -> vec3<f32> {
    let sky = told(fog.bi.z);
    let low = far_at(turned(land.now.sky_low, land.then.sky_low), land.hours.dusk.sky_low, land.hours.night.sky_low, land.hours.rain, sky);
    let top = far_at(turned(land.now.sky_top, land.then.sky_top), land.hours.dusk.sky_top, land.hours.night.sky_top, land.hours.rain, sky);
    return mix(low, top, steps(clamp(dir.y * 1.4, 0.0, 1.0), 5.0, 0.3));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let position = in.world_position.xyz;
    // How much land one point of the screen covers, in voxels of the ground.
    let covers = max(length(dpdx(position)), length(dpdy(position))) / GROUND_VOXEL;
    @if(FADES) {
        if (!shows(mesh_functions::get_tag(in.instance_index), in.position.xy)) {
            discard;
        }
    }
    let normal = normalize(in.world_normal);
    let to_eye = view.world_position.xyz - position;
    let away = length(to_eye);
    let material = u32(round(in.uv.x));

    // Ground faces are merged, so each of its voxels finds its own tone here.
    var tone = in.uv_b.x;
    if (tone < 0.0) {
        tone = hash3(floor((position - normal * 0.02) / GROUND_VOXEL) + 0.5);
        // Voxels smaller than a point of the screen would glitter as one walks.
        tone = mix(tone, 0.5, smoothstep(0.4, 1.4, covers));
    }
    let region = region_of(position);
    var albedo = land.looks[u32(region.z)].palette[material].rgb;
    var change = 0.0;
    var next = 0u;
    if (region.w >= 0.0) {
        next = u32(region.w) % 100u;
        change = reached(position, region);
        albedo = mix(albedo, grown(next, distance(position.xz, region.xy), material, position, normal, in.uv_b.x < 0.0, in.uv_b.y), change);
        // The front of the wave shines.
        albedo = mix(albedo, land.looks[next].cover.rgb * 1.15, change * (1.0 - change) * 3.2);
    }
    albedo *= 0.88 + tone * 0.24;

    let view_z = (view.view_from_world * vec4<f32>(position, 1.0)).z;
    let facing = dot(normal, land.now.sun_direction.xyz);
    var sunlit = 0.0;
    if (facing > 0.0) {
        sunlit = fetch_directional_shadow(0u, in.world_position, normal, view_z, in.position.xy);
    }
    // Three flat values: full light, glancing light, shade.
    let light = sunlit * smoothstep(0.03, 0.09, facing) * (0.62 + 0.38 * smoothstep(0.42, 0.5, facing));

    if (material == GLOW || (material >= EMBER && material != CLOUD)) {
        return vec4<f32>(into_distance(albedo * 1.05, position, away), 1.0);
    }

    let open = 0.48 + 0.52 * in.uv.y;
    let from_sky = 0.8 + 0.3 * max(normal.y, 0.0) - 0.16 * max(-normal.y, 0.0);
    let sky = told(fog.bi.z);
    var shade = ink_at(turned(land.now.shadow_ink, land.then.shadow_ink), land.hours.dusk.shadow_ink, land.hours.night.shadow_ink, sky.x);
    var sun = ink_at(turned(land.now.light_ink, land.then.light_ink), land.hours.dusk.light_ink, land.hours.night.light_ink, sky.x);
    shade.a *= mix(1.0, land.hours.wet.y, sky.y);
    sun.a *= mix(1.0, land.hours.wet.x, sky.y);
    var ink = shade.rgb * shade.a * open * from_sky;
    ink += sun.rgb * sun.a * light * (0.75 + 0.25 * in.uv.y);

    // Lamps of the biome, then the three lights of magic (see `flashes` in `look.rs`). Most pixels
    // are far from all of them, and asking each lamp at each pixel took a third of the frame.
    let from_lit = position - land.lit.xyz;
    if (dot(from_lit, from_lit) < land.lit.w * land.lit.w) {
        let shine = turned(land.now.glow, land.then.glow).rgb;
        var held = 0.0;
        for (var i = 0u; i < 8u; i++) {
            if (land.glows[i].w > 64.0) {
                held = max(held, pool(land.glows[i], position, normal));
            } else {
                ink += shine * lamp(land.glows[i], position, normal);
            }
        }
        // Pools that meet are one: only their outer edge is drawn bright.
        if (held > 0.0) {
            // On what stands up it is only a glow.
            ink += shine * select(0.55, 1.35, held < 1.5) * select(0.22, 1.0, normal.y > 0.5);
        }
    }
    let flash = magic(fog.base_color, position, normal) + magic(fog.directional_light_color, position, normal) + magic(vec4<f32>(fog.be, fog.directional_light_exponent), position, normal);
    ink += land.now.glow.rgb * flash;
    var color = albedo * ink;

    if (material == WATER) {
        let toward = -to_eye / away;
        let ripple = noise2(position.xz * vec2<f32>(0.9, 5.0) + vec2<f32>(globals.time * 0.55, 0.0));
        let mirrored = sky_seen_in(vec3<f32>(toward.x, -toward.y, toward.z));
        let ice = change * land.looks[next].growth.w;
        color = mix(color, mirrored, (0.25 + 0.4 * pow(1.0 - clamp(-toward.y, 0.0, 1.0), 2.0)) * (1.0 - ice * 0.55) * (1.0 - change * 0.45));
        color = mix(color, mist_now(), smoothstep(0.74, 0.77, ripple) * 0.6 * (1.0 - ice));
        if (ice > 0.0) {
            // Cracks that wander, cut in small squares, and snow blown over it.
            let p = floor(position.xz / 0.0625) * 0.0625;
            let bent = p + noise2(p * 1.3) * 0.7;
            let crack = min(abs(noise2(bent * 0.55) - 0.5), abs(noise2(bent * 0.8 + 31.0) - 0.5) * 1.6);
            let snow = step(0.68, noise2(floor(position.xz / GROUND_VOXEL) * 0.16 + 5.0));
            let white = land.looks[next].cover.rgb * (0.72 + 0.28 * sunlit);
            color = mix(color, white, max(1.0 - smoothstep(0.012, 0.02, crack), snow * 0.8) * ice * 0.85);
        }
        color *= mix(vec3<f32>(0.72, 0.8, 0.88), vec3<f32>(1.0), sunlit);
    }
    return vec4<f32>(into_distance(color, position, away), 1.0);
}
