// Shared by every shader: the biome's look, its sky and its mist.

struct Look {
    light_ink: vec4<f32>,
    shadow_ink: vec4<f32>,
    far_ink: vec4<f32>,
    mist: vec4<f32>,
    sky_top: vec4<f32>,
    sky_low: vec4<f32>,
    sun: vec4<f32>,
    // Direction towards the sun.
    sun_direction: vec4<f32>,
    glow: vec4<f32>,
    // Azurite tint start and end, then mist start and end, in metres.
    distances: vec4<f32>,
    // Low and high edge of the valley mist.
    mist_height: vec4<f32>,
    palette: array<vec4<f32>, 48>,
    // What a planted seed lays on things, and on which share of the ground.
    cover: vec4<f32>,
    // Colour of some leaves around the heart-tree, and how far from it.
    crown: vec4<f32>,
    // How loose the cover is, share of grass tips it takes, if it caps leaves, if water is ice.
    growth: vec4<f32>,
}

// Light and sky at one time of the day: strength of the inks, or how much replaces the biome's.
struct Hour {
    light_ink: vec4<f32>,
    shadow_ink: vec4<f32>,
    far_ink: vec4<f32>,
    mist: vec4<f32>,
    sky_top: vec4<f32>,
    sky_low: vec4<f32>,
    sun: vec4<f32>,
}

struct Hours {
    dusk: Hour,
    night: Hour,
    rain: vec4<f32>,
    // What rain leaves of the light, of the shade, and of the distance one sees.
    wet: vec4<f32>,
}

// Every look, and which region wears which (see `LandUniform` in `look.rs`).
struct Land {
    // The two looks that sky, light and mist are between. Read at every pixel, so they have a fixed
    // place: looking them up by number is slow.
    now: Look,
    then: Look,
    // How far from the first heart-tree everything belongs to its region, the salt of the noises
    // of this world and half the width of a border.
    inside: vec4<f32>,
    // A ball around everything the gourds light.
    lit: vec4<f32>,
    looks: array<Look, 16>,
    regions: array<vec4<f32>, 8>,
    // Position and reach of the gourd lights.
    glows: array<vec4<f32>, 8>,
    hours: Hours,
}

// The hour (0 day, 1 dusk, 2 night) and the rain, sent as one number (see `Air` in `grown.rs`).
fn told(packed: f32) -> vec2<f32> {
    return vec2<f32>(floor(packed) / 1000.0, fract(packed));
}

// An ink of the biome at this hour.
fn ink_at(day: vec4<f32>, dusk: vec4<f32>, night: vec4<f32>, dark: f32) -> vec4<f32> {
    return mix(mix(day, dusk, min(dark, 1.0)), night, max(dark - 1.0, 0.0));
}

// The same for what lies far away and above, which rain also washes out.
fn far_at(day: vec4<f32>, dusk: vec4<f32>, night: vec4<f32>, rain: vec4<f32>, sky: vec2<f32>) -> vec3<f32> {
    // A dry day.
    if (sky.x + sky.y == 0.0) {
        return day.rgb;
    }
    let low = mix(day.rgb, dusk.rgb, dusk.w);
    let late = mix(day.rgb, night.rgb, night.w);
    let c = mix(mix(day.rgb, low, min(sky.x, 1.0)), late, max(sky.x - 1.0, 0.0));
    return mix(c, dot(c, vec3<f32>(0.3, 0.55, 0.15)) * rain.rgb, rain.w * sky.y);
}

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1130, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash3(vec3<f32>(i, 7.0));
    let b = hash3(vec3<f32>(i + vec2<f32>(1.0, 0.0), 7.0));
    let c = hash3(vec3<f32>(i + vec2<f32>(0.0, 1.0), 7.0));
    let d = hash3(vec3<f32>(i + vec2<f32>(1.0, 1.0), 7.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Flat steps with a narrow soft edge, like brush washes laid side by side.
fn steps(value: f32, count: f32, softness: f32) -> f32 {
    let x = value * count;
    let base = floor(x);
    return (base + smoothstep(0.5 - softness, 0.5 + softness, x - base)) / count;
}
