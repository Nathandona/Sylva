//! The biome's look: colours read from a file, handed to every shader, reloaded on save.

use crate::meshing::FACE;
use bevy::{
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::PathBuf, time::SystemTime};
use crate::grown::{Air, Wave};
use sylva_sim::{Place, arms::Seed, region::Regions};
use sylva_worldgen::{Character, RegionId, mingle::MINGLE};

/// Each biome as `Biome` lists them: wild, then as each seed makes it, as `Seed` lists them.
const BIOMES: [&str; 4 * STATES] = [
    "biomes/old_forest.ron",
    "biomes/old_forest_frost.ron",
    "biomes/old_forest_thorn.ron",
    "biomes/old_forest_bloom.ron",
    "biomes/old_forest_ember.ron",
    "biomes/old_forest_gale.ron",
    "biomes/cloud_sea.ron",
    "biomes/cloud_sea_frost.ron",
    "biomes/cloud_sea_thorn.ron",
    "biomes/cloud_sea_bloom.ron",
    "biomes/cloud_sea_ember.ron",
    "biomes/cloud_sea_gale.ron",
    "biomes/red_canyon.ron",
    "biomes/red_canyon_frost.ron",
    "biomes/red_canyon_thorn.ron",
    "biomes/red_canyon_bloom.ron",
    "biomes/red_canyon_ember.ron",
    "biomes/red_canyon_gale.ron",
    "biomes/mushroom_hollow.ron",
    "biomes/mushroom_hollow_frost.ron",
    "biomes/mushroom_hollow_thorn.ron",
    "biomes/mushroom_hollow_bloom.ron",
    "biomes/mushroom_hollow_ember.ron",
    "biomes/mushroom_hollow_gale.ron",
];
/// What each character changes in the look of its biome, as `Character::ALL` lists them. Those
/// that are not here are what their biome looks like.
const CHARACTERS: [&str; Character::ALL.len()] = [
    "",
    "bamboo_valley",
    "lakes",
    "giant_roots",
    "marsh",
    "overgrown_ruins",
    "",
    "stone_arches",
    "drowned_temple",
    "white_fields",
    "",
    "deep_gorge",
    "salt_flats",
    "pillars",
    "oasis",
    "",
    "lantern_pools",
    "coral_terraces",
];
/// How much of what a character changes is kept where a seed is planted, 0 to 1.
const KEPT: f32 = 0.45;
/// What the time of day and the rain do to all of them.
const HOURS: &str = "biomes/hours.ron";
/// The look of the rooms under the First Tree, which no hour or rain reaches.
const ROOTS: &str = "biomes/roots.ron";
pub const STATES: usize = 1 + Seed::ALL.len();
/// Regions the shaders know about, the closest ones, and how far they look for them.
const REGIONS: usize = 8;
const REGIONS_REACH: f32 = 1100.0;
pub const MAX_GLOWS: usize = 8;
pub const MAX_FLASHES: usize = 3;
/// Render layer seen by the sun but not by the camera.
pub const SUN_ONLY: usize = 1;
/// Two looks for each region: wild, then planted.
const SHOWN_LOOKS: usize = 2 * REGIONS;
/// The farthest a border is bent from where it would be, in metres.
const BENT_MOST: f32 = 45.0;

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<InkMaterial>::default(),
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<HudMaterial>::default(),
        ))
        .insert_resource(BiomeFile::load().unwrap_or_else(|e| panic!("{e}")))
        .init_resource::<Glows>()
        .add_systems(PreStartup, setup)
        .add_systems(Update, (reload, apply.after(crate::grown::breathe)).chain());
    }
}

#[derive(Deserialize)]
struct Biome {
    light_ink: String,
    shadow_ink: String,
    light_strength: f32,
    shadow_strength: f32,
    far_ink: String,
    mist: String,
    far_tint: (f32, f32),
    mist_fade: (f32, f32),
    mist_height: (f32, f32),
    sky_top: String,
    sky_low: String,
    sun: String,
    sun_direction: (f32, f32, f32),
    glow: String,
    #[serde(default)]
    growth: Option<Growth>,
    palette: Palette,
}

/// What a planted seed lays over things, beyond their colours.
#[derive(Deserialize)]
struct Growth {
    /// Falls on the ground, on rocks and leaves, and on this share of the ground.
    cover: String,
    cover_share: f32,
    /// Wide patches at 0, loose petals at 1.
    cover_grain: f32,
    /// Share of the grass whose tips take the same colour.
    tips: f32,
    /// Also lies on the leaves, high up.
    caps: bool,
    /// Colour of some of the leaves around the heart-tree, and how far from it, in metres.
    crown: String,
    crown_reach: f32,
    /// Water is ice.
    frozen: bool,
}

macro_rules! palette {
    ($($name:ident),* $(,)?) => {
        /// One colour per `sylva_worldgen::Mat`, in the same order.
        #[derive(Deserialize)]
        struct Palette { $($name: String),* }

        /// The names of the colours, in order.
        const PALETTE: &[&str] = &[$(stringify!($name)),*];

        impl Palette {
            fn colors(&self) -> Vec<(&'static str, &str)> {
                vec![$((stringify!($name), self.$name.as_str())),*]
            }
        }
    };
}

palette!(
    moss, moss_dark, path, earth, bark, bark_dark, leaf_light, leaf_mid, leaf_dark, ochre, rock,
    rock_dark, water, grass, bamboo, cinnabar, cinnabar_dark, glow, skin, ink, cloth, flower,
    hair, cloth_light, ember, sprout, ice, petal, flame, gale, cloud,
    lacquer, lacquer_lit, lacquer_marked, silk, silk_dim, malachite, gold, azure, warn,
);

#[derive(Clone, ShaderType, Debug)]
pub struct LookUniform {
    light_ink: Vec4,
    shadow_ink: Vec4,
    far_ink: Vec4,
    mist: Vec4,
    sky_top: Vec4,
    sky_low: Vec4,
    sun: Vec4,
    sun_direction: Vec4,
    glow: Vec4,
    distances: Vec4,
    mist_height: Vec4,
    palette: [Vec4; 48],
    cover: Vec4,
    crown: Vec4,
    growth: Vec4,
}

/// Written out because a list as long as the palette has no default of its own.
impl Default for LookUniform {
    fn default() -> Self {
        let none = Vec4::ZERO;
        Self { light_ink: none, shadow_ink: none, far_ink: none, mist: none, sky_top: none, sky_low: none, sun: none, sun_direction: none, glow: none, distances: none, mist_height: none, palette: [none; 48], cover: none, crown: none, growth: none }
    }
}

fn color(name: &str, hex: &str) -> Result<Vec4, String> {
    let color = Srgba::hex(hex).map_err(|e| format!("{name} is not a colour ({hex}): {e}"))?;
    Ok(LinearRgba::from(color).to_vec4())
}

impl Biome {
    fn uniform(&self) -> Result<LookUniform, String> {
        let mut palette = [Vec4::ZERO; 48];
        for (slot, (name, hex)) in palette[1..].iter_mut().zip(self.palette.colors()) {
            *slot = color(name, hex)?;
        }
        let (x, y, z) = self.sun_direction;
        Ok(LookUniform {
            light_ink: color("light_ink", &self.light_ink)?.with_w(self.light_strength),
            shadow_ink: color("shadow_ink", &self.shadow_ink)?.with_w(self.shadow_strength),
            far_ink: color("far_ink", &self.far_ink)?,
            mist: color("mist", &self.mist)?,
            sky_top: color("sky_top", &self.sky_top)?,
            sky_low: color("sky_low", &self.sky_low)?,
            sun: color("sun", &self.sun)?,
            sun_direction: Vec3::new(x, y, z).normalize().extend(0.0),
            glow: color("glow", &self.glow)?,
            distances: Vec4::new(self.far_tint.0, self.far_tint.1, self.mist_fade.0, self.mist_fade.1),
            mist_height: Vec4::new(self.mist_height.0, self.mist_height.1, 0.0, 0.0),
            palette,
            cover: match &self.growth {
                Some(growth) => color("cover", &growth.cover)?.with_w(growth.cover_share),
                None => Vec4::ZERO,
            },
            crown: match &self.growth {
                Some(growth) => color("crown", &growth.crown)?.with_w(growth.crown_reach),
                None => Vec4::ZERO,
            },
            growth: self.growth.as_ref().map_or(Vec4::ZERO, |growth| Vec4::new(growth.cover_grain, growth.tips, growth.caps as i32 as f32, growth.frozen as i32 as f32)),
        })
    }
}

/// What a character lays over the look of its biome.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Own {
    light_ink: Option<String>,
    shadow_ink: Option<String>,
    light_strength: Option<f32>,
    shadow_strength: Option<f32>,
    far_ink: Option<String>,
    mist: Option<String>,
    far_tint: Option<(f32, f32)>,
    mist_fade: Option<(f32, f32)>,
    mist_height: Option<(f32, f32)>,
    sky_top: Option<String>,
    sky_low: Option<String>,
    sun: Option<String>,
    palette: HashMap<String, String>,
}

/// A colour of a look once a character has changed it. Where nothing is planted it is the new
/// colour. Elsewhere the planted colour is turned the same way, but less far.
fn turned(look: Vec4, wild: Vec4, own: Vec4, planted: bool) -> Vec4 {
    let new = if planted {
        let ratio = (own.truncate() + 0.02) / (wild.truncate() + 0.02);
        look.truncate() * Vec3::ONE.lerp(ratio.clamp(Vec3::splat(0.4), Vec3::splat(2.0)), KEPT)
    } else {
        own.truncate()
    };
    new.extend(look.w)
}

impl Own {
    fn lay(&self, look: &LookUniform, wild: &LookUniform, planted: bool) -> Result<LookUniform, String> {
        let mut out = look.clone();
        for (name, hex, to, was) in [
            ("light_ink", &self.light_ink, &mut out.light_ink, wild.light_ink),
            ("shadow_ink", &self.shadow_ink, &mut out.shadow_ink, wild.shadow_ink),
            ("far_ink", &self.far_ink, &mut out.far_ink, wild.far_ink),
            ("mist", &self.mist, &mut out.mist, wild.mist),
            ("sky_top", &self.sky_top, &mut out.sky_top, wild.sky_top),
            ("sky_low", &self.sky_low, &mut out.sky_low, wild.sky_low),
            ("sun", &self.sun, &mut out.sun, wild.sun),
        ] {
            if let Some(hex) = hex {
                *to = turned(*to, was, color(name, hex)?, planted);
            }
        }
        for (name, hex) in &self.palette {
            let slot = 1 + PALETTE.iter().position(|other| other == name).ok_or_else(|| format!("{name} is no colour of the palette"))?;
            out.palette[slot] = turned(out.palette[slot], wild.palette[slot], color(name, hex)?, planted);
        }
        let number = |to: &mut f32, was: f32, own: Option<f32>| {
            if let Some(own) = own {
                // A share of the way, for what is planted.
                *to = if planted { *to * (1.0 + (own / was - 1.0) * KEPT) } else { own };
            }
        };
        number(&mut out.light_ink.w, wild.light_ink.w, self.light_strength);
        number(&mut out.shadow_ink.w, wild.shadow_ink.w, self.shadow_strength);
        number(&mut out.distances.x, wild.distances.x, self.far_tint.map(|d| d.0));
        number(&mut out.distances.y, wild.distances.y, self.far_tint.map(|d| d.1));
        number(&mut out.distances.z, wild.distances.z, self.mist_fade.map(|d| d.0));
        number(&mut out.distances.w, wild.distances.w, self.mist_fade.map(|d| d.1));
        if let Some((low, high)) = self.mist_height {
            (out.mist_height.x, out.mist_height.y) = (low, high);
        }
        Ok(out)
    }
}

/// Light and sky at one time of the day.
#[derive(Deserialize)]
struct Hour {
    light_ink: String,
    shadow_ink: String,
    light_strength: f32,
    shadow_strength: f32,
    far_ink: String,
    mist: String,
    sky_top: String,
    sky_low: String,
    sun: String,
    share: f32,
}

#[derive(Deserialize)]
struct Rain {
    tint: String,
    share: f32,
    light: f32,
    shadow: f32,
    closer: f32,
}

#[derive(Deserialize)]
struct Hours {
    dusk: Hour,
    night: Hour,
    rain: Rain,
}

#[derive(Clone, Copy, Default, ShaderType, Debug)]
struct HourUniform {
    light_ink: Vec4,
    shadow_ink: Vec4,
    far_ink: Vec4,
    mist: Vec4,
    sky_top: Vec4,
    sky_low: Vec4,
    sun: Vec4,
}

#[derive(Clone, Copy, Default, ShaderType, Debug)]
struct HoursUniform {
    dusk: HourUniform,
    night: HourUniform,
    /// Its colour and how much of it, then what is left of the light, the shade and the distance.
    rain: Vec4,
    wet: Vec4,
}

impl Hour {
    fn uniform(&self) -> Result<HourUniform, String> {
        let shared = |name, hex: &String| Ok::<_, String>(color(name, hex)?.with_w(self.share));
        Ok(HourUniform {
            light_ink: color("light_ink", &self.light_ink)?.with_w(self.light_strength),
            shadow_ink: color("shadow_ink", &self.shadow_ink)?.with_w(self.shadow_strength),
            far_ink: shared("far_ink", &self.far_ink)?,
            mist: shared("mist", &self.mist)?,
            sky_top: shared("sky_top", &self.sky_top)?,
            sky_low: shared("sky_low", &self.sky_low)?,
            sun: color("sun", &self.sun)?,
        })
    }
}

impl Hours {
    fn uniform(&self) -> Result<HoursUniform, String> {
        let rain = &self.rain;
        Ok(HoursUniform { dusk: self.dusk.uniform()?, night: self.night.uniform()?, rain: color("tint", &rain.tint)?.with_w(rain.share), wet: Vec4::new(rain.light, rain.shadow, rain.closer, 0.0) })
    }
}

/// All looks, and which region wears which.
#[derive(Clone, Default, ShaderType, Debug)]
pub struct LandUniform {
    /// The two looks that sky, light and mist are between.
    now: LookUniform,
    then: LookUniform,
    /// How far from the first heart-tree everything belongs to its region, then what the noises
    /// of this world start from and half the width of a border (see `mingle.rs`).
    inside: Vec4,
    /// A ball around everything the gourds light.
    lit: Vec4,
    looks: [LookUniform; SHOWN_LOOKS],
    /// Where its heart-tree stands (x, z), its look when wild, and the one of what grows there: -1
    /// for nothing, 100 more while the wave of a planting goes through it. The closest first.
    regions: [Vec4; REGIONS],
    glows: [Vec4; MAX_GLOWS],
    hours: HoursUniform,
}

/// Which look a region has, wild or not. That of the First Tree is the old wood's.
pub fn look_of(character: Option<Character>, planted: Option<Seed>) -> usize {
    character.map_or(0, |character| character as usize) * STATES + planted.map_or(0, |seed| 1 + seed as usize)
}

#[derive(Resource)]
pub struct BiomeFile {
    /// As `look_of` numbers them.
    looks: Vec<LookUniform>,
    hours: HoursUniform,
    /// The rooms of the Roots.
    roots: LookUniform,
    saved: SystemTime,
}

impl BiomeFile {
    pub fn color(&self, mat: sylva_worldgen::Mat) -> LinearRgba {
        LinearRgba::from_vec4(self.looks[0].palette[mat as usize])
    }

    fn path(biome: &str) -> PathBuf {
        crate::assets_dir().join(biome)
    }

    fn saved() -> SystemTime {
        let own = CHARACTERS.iter().filter(|name| !name.is_empty()).map(|name| Self::own(name));
        BIOMES.iter().chain([&HOURS, &ROOTS]).map(|name| Self::path(name)).chain(own).filter_map(|path| fs::metadata(path).and_then(|m| m.modified()).ok()).max().unwrap_or(SystemTime::UNIX_EPOCH)
    }

    fn own(name: &str) -> PathBuf {
        crate::assets_dir().join(format!("biomes/character/{name}.ron"))
    }

    fn load() -> Result<Self, String> {
        let saved = Self::saved();
        let read = |name: &str| {
            let text = fs::read_to_string(Self::path(name)).map_err(|e| format!("{name}: {e}"))?;
            let biome: Biome = ron::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            biome.uniform().map_err(|e| format!("{name}: {e}"))
        };
        let biomes: Vec<LookUniform> = BIOMES.iter().map(|name| read(name)).collect::<Result<_, _>>()?;
        let mut looks = Vec::new();
        for (character, name) in Character::ALL.into_iter().zip(CHARACTERS) {
            let own: Own = if name.is_empty() {
                Own::default()
            } else {
                let text = fs::read_to_string(Self::own(name)).map_err(|e| format!("{name}: {e}"))?;
                ron::from_str(&text).map_err(|e| format!("{name}: {e}"))?
            };
            let states = &biomes[character.biome() as usize * STATES..][..STATES];
            for (state, look) in states.iter().enumerate() {
                looks.push(own.lay(look, &states[0], state > 0).map_err(|e| format!("{name}: {e}"))?);
            }
        }
        let text = fs::read_to_string(Self::path(HOURS)).map_err(|e| format!("{HOURS}: {e}"))?;
        let hours: Hours = ron::from_str(&text).map_err(|e| format!("{HOURS}: {e}"))?;
        let hours = hours.uniform().map_err(|e| format!("{HOURS}: {e}"))?;
        let roots = read(ROOTS)?;
        Ok(Self { hours, looks, roots, saved })
    }
}

/// Lights in the world: position, and reach in metres.
#[derive(Resource, Default)]
pub struct Glows(pub Vec<Vec4>);

/// The same for magic, which changes every frame. Changing the material would send it again for
/// each of the thousands of things that share it (7 ms a frame), so these lights travel in the
/// camera's fog settings, which Sylva has no other use for. `ink.wesl` unpacks them.
///
/// `air` travels with them: how far the wave of a planting has come, in metres, how much the sky and
/// the light have followed, 0 to 1, then the hour and the rain in one number (see `Air` in `grown.rs`).
pub fn flashes(lights: [Vec4; MAX_FLASHES], air: Vec3) -> DistanceFog {
    let [a, b, c] = lights;
    let raw = |v: Vec4| Color::LinearRgba(LinearRgba::from_vec4(v));
    DistanceFog {
        color: raw(a),
        directional_light_color: raw(b),
        directional_light_exponent: c.w,
        falloff: FogFalloff::Atmospheric { extinction: c.truncate(), inscattering: air },
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
#[bind_group_data(Fading)]
pub struct InkMaterial {
    #[uniform(0)]
    land: LandUniform,
    /// See `fade.rs`.
    fades: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Fading(u32);

impl From<&InkMaterial> for Fading {
    fn from(ink: &InkMaterial) -> Self {
        Self(ink.fades as u32)
    }
}

impl Material for InkMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ink.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/ink.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Shadows only need to know where things are.
        if !layout.0.contains(FACE) || descriptor.vertex.shader_defs.contains(&"PREPASS_PIPELINE".into()) {
            return Ok(());
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), FACE.at_shader_location(1)])?];
        let defs = ["PACKED", "VERTEX_UVS", "VERTEX_UVS_A", "VERTEX_UVS_B"];
        descriptor.vertex.shader_defs.extend(defs.map(Into::into));
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.extend(defs.map(Into::into));
        }
        if key.bind_group_data.0 == 1 {
            let defs = ["FADES", "VERTEX_OUTPUT_INSTANCE_INDEX"];
            descriptor.vertex.shader_defs.extend(defs.map(Into::into));
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.extend(defs.map(Into::into));
            }
        }
        Ok(())
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct SkyMaterial {
    #[uniform(0)]
    land: LandUniform,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }

    /// Not see-through at all: this way it is drawn last, and only where nothing hides it.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // We look at the dome from the inside.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Sorts the veil, which hangs before the eye, after the sky.
pub const VEIL_AFTER: f32 = 100.0;

/// For bars and marks, which light must not change.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct HudMaterial {
    #[uniform(0)]
    look: LookUniform,
    /// How much of it has gone, 0 to 1, in the first number. Boards come and go this way.
    #[uniform(1)]
    pub gone: Vec4,
    /// For the land of the small map only, see `relief.rs`: it is slid, cut round and tipped by
    /// the shader, so that nothing is built again while it moves. All zero for all else.
    #[uniform(2)]
    pub relief: Relief,
}

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub struct Relief {
    /// Where the hero is from where the land was built (metres, x and z), how far it shows, and
    /// how high the hero stands.
    pub at: Vec4,
    /// Sine and cosine of the way one looks, the side of a column and half their number.
    pub way: Vec4,
    /// Points to a metre, how high and how low the land may go and how far down it is cut.
    pub size: Vec4,
}

impl Material for HudMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/hud.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/hud.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

}

#[derive(Resource)]
pub struct HudInk(pub Handle<HudMaterial>);

/// The one material everything in the world shares.
#[derive(Resource)]
pub struct Ink(pub Handle<InkMaterial>, pub Handle<InkMaterial>);

/// Follows the camera, so the sky is always equally far.
#[derive(Component)]
pub struct Sky;

#[derive(Component)]
struct Sun;

fn setup(
    mut commands: Commands,
    mut inks: ResMut<Assets<InkMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    commands.insert_resource(HudInk(huds.add(HudMaterial::default())));
    commands.insert_resource(Ink(inks.add(InkMaterial::default()), inks.add(InkMaterial { fades: true, ..default() })));
    commands.spawn((
        Sky,
        Mesh3d(meshes.add(Sphere::new(1500.0).mesh().uv(32, 18))),
        MeshMaterial3d(skies.add(SkyMaterial::default())),
        NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.spawn((
        Sun,
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 16.0,
            maximum_distance: 70.0,
            ..default()
        }
        .build(),
        bevy::camera::visibility::RenderLayers::from_layers(&[0, SUN_ONLY]),
        Transform::default(),
    ));
}

/// Checks twice a second whether the biome file was saved. A mistake in it is reported
/// and the last good look stays on screen.
fn reload(time: Res<Time<Real>>, mut wait: Local<f32>, mut file: ResMut<BiomeFile>) {
    *wait += time.delta_secs();
    if *wait < 0.5 {
        return;
    }
    *wait = 0.0;
    let saved = BiomeFile::saved();
    if saved == file.saved {
        return;
    }
    match BiomeFile::load() {
        Ok(new) => *file = new,
        Err(error) => {
            error!("{error}");
            file.bypass_change_detection().saved = saved;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply(
    file: Res<BiomeFile>,
    glows: Res<Glows>,
    (place, regions, wave, air): (Res<Place>, Res<Regions>, Res<Wave>, Res<Air>),
    mut between: Local<(usize, usize)>,
    camera: Single<&Transform, (With<Camera3d>, Without<Sun>)>,
    mut around: Local<Vec<RegionId>>,
    mut seen: Local<i32>,
    mut inks: ResMut<Assets<InkMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut sun: Single<&mut Transform, With<Sun>>,
    mut under: Local<bool>,
) {
    let terrain = place.0.terrain;
    let below = sylva_worldgen::roots::within(camera.translation.xz());
    let turned = std::mem::replace(&mut *under, below) != below;
    // Sent again only when the camera enters another region: it costs a few milliseconds.
    let here = terrain.region(camera.translation.xz());
    let moved = around.first() != Some(&here) || std::mem::replace(&mut *seen, terrain.seed) != terrain.seed;
    if !file.is_changed() && !glows.is_changed() && !regions.is_changed() && !moved && !turned && *between == air.between() {
        return;
    }
    *between = air.between();
    if moved {
        *around = terrain.regions_near(camera.translation.xz(), REGIONS_REACH);
        around.sort_by_key(|id| *id != here);
    }
    let mut land = LandUniform {
        now: file.looks[between.0].clone(),
        then: file.looks[between.1].clone(),
        looks: std::array::from_fn(|_| file.looks[0].clone()),
        hours: file.hours,
        regions: [Vec4::NEG_ONE; REGIONS],
        ..default()
    };
    let heart = terrain.heart(here);
    // Half way to the next one, less the width of the border.
    let next = around.iter().skip(1).map(|id| terrain.heart(*id).distance(heart)).fold(f32::MAX, f32::min);
    land.inside = Vec4::new(next / 2.0 - MINGLE / 2.0 - BENT_MOST, terrain.salt() as f32, MINGLE, 0.0);
    for (i, id) in around.iter().take(REGIONS).enumerate() {
        let (heart, character, planted) = (terrain.heart(*id), terrain.character(*id), regions.planted(*id));
        let turning = if wave.is_in(*id) { 100.0 } else { 0.0 };
        land.looks[2 * i] = file.looks[look_of(character, None)].clone();
        let grown = planted.map_or(-1.0, |seed| {
            land.looks[2 * i + 1] = file.looks[look_of(character, Some(seed))].clone();
            (2 * i + 1) as f32 + turning
        });
        land.regions[i] = Vec4::new(heart.x, heart.y, (2 * i) as f32, grown);
    }
    for (slot, glow) in land.glows.iter_mut().zip(&glows.0) {
        *slot = *glow;
    }
    // Under the ground there is one look, and neither hour nor rain nor region.
    if below {
        let look = file.roots.clone();
        (land.now, land.then) = (look.clone(), look.clone());
        land.looks = std::array::from_fn(|_| look.clone());
        land.regions = [Vec4::NEG_ONE; REGIONS];
        let still = HourUniform {
            light_ink: look.light_ink,
            shadow_ink: look.shadow_ink,
            far_ink: look.far_ink,
            mist: look.mist,
            sky_top: look.sky_top,
            sky_low: look.sky_low,
            sun: look.sun,
        };
        land.hours = HoursUniform { dusk: still, night: still, rain: look.mist.with_w(0.0), wet: Vec4::new(1.0, 1.0, 1.0, 0.0) };
    }
    let middle = glows.0.iter().map(|glow| glow.truncate()).sum::<Vec3>() / glows.0.len().max(1) as f32;
    land.lit = middle.extend(glows.0.iter().map(|glow| glow.truncate().distance(middle) + if glow.w > 64.0 { glow.w - 64.0 + 4.1 } else { glow.w }).fold(0.0, f32::max));
    sun.look_to(-if below { &file.roots } else { &file.looks[0] }.sun_direction.truncate(), Vec3::Y);
    for (_, material) in inks.iter_mut() {
        material.land = land.clone();
    }
    for (_, material) in skies.iter_mut() {
        material.land = land.clone();
    }
    if file.is_changed() || huds.iter().any(|(_, material)| material.look.palette[1] == Vec4::ZERO) {
        for (_, material) in huds.iter_mut() {
            material.look = file.looks[0].clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_worldgen::Mat;

    #[test]
    fn biome_file_matches_the_materials() {
        BiomeFile::load().map(|_| ()).unwrap();
        let text = fs::read_to_string(BiomeFile::path(BIOMES[0])).unwrap();
        let biome: Biome = ron::from_str(&text).unwrap();
        let names: Vec<_> = biome.palette.colors().iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), Mat::ALL.len());
        assert_eq!(names, PALETTE);
        assert!(Mat::ALL.iter().enumerate().all(|(i, mat)| *mat as usize == i + 1));
        for (mat, name) in [(Mat::Moss, "moss"), (Mat::Water, "water"), (Mat::Glow, "glow"), (Mat::ClothLight, "cloth_light")] {
            assert_eq!(names[mat as usize - 1], name);
        }
        // The shader names these by number.
        assert_eq!((Mat::Water as u8, Mat::Glow as u8, Mat::Ember as u8, Mat::Cloud as u8), (13, 18, 25, 31));
        // Whatever people wear or carry looks the same in every biome.
        let looks = BiomeFile::load().unwrap().looks;
        for mat in [Mat::Skin, Mat::Ink, Mat::Cloth, Mat::Hair, Mat::Cinnabar, Mat::CinnabarDark, Mat::Ember] {
            assert_eq!(looks[0].palette[mat as usize], looks[3].palette[mat as usize], "{mat:?}");
        }
    }
}
