//! The biome's look: colours read from a file, handed to every shader, reloaded on save.

use bevy::{
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use serde::Deserialize;
use std::{fs, path::PathBuf, time::SystemTime};
use sylva_sim::{Place, arms::Seed, region::Region};

/// Wild, then as frost and bloom make it.
const BIOMES: [&str; 3] = ["biomes/old_forest.ron", "biomes/old_forest_frost.ron", "biomes/old_forest_bloom.ron"];
pub const MAX_GLOWS: usize = 8;
pub const MAX_FLASHES: usize = 3;
/// Render layer seen by the sun but not by the camera.
pub const SUN_ONLY: usize = 1;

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
        .add_systems(Update, (reload, apply).chain());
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
    /// The stream is ice.
    frozen: bool,
}

macro_rules! palette {
    ($($name:ident),* $(,)?) => {
        /// One colour per `sylva_worldgen::Mat`, in the same order.
        #[derive(Deserialize)]
        struct Palette { $($name: String),* }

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
    hair, cloth_light, ember, sprout, ice, petal, flame,
);

#[derive(Clone, Default, ShaderType, Debug)]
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
    glows: [Vec4; MAX_GLOWS],
    palette: [Vec4; 32],
    cover: Vec4,
    crown: Vec4,
    growth: Vec4,
}

fn color(name: &str, hex: &str) -> Result<Vec4, String> {
    let color = Srgba::hex(hex).map_err(|e| format!("{name} is not a colour ({hex}): {e}"))?;
    Ok(LinearRgba::from(color).to_vec4())
}

impl Biome {
    fn uniform(&self) -> Result<LookUniform, String> {
        let mut palette = [Vec4::ZERO; 32];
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
            glows: [Vec4::ZERO; MAX_GLOWS],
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

#[derive(Resource)]
pub struct BiomeFile {
    looks: [LookUniform; BIOMES.len()],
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
        BIOMES.iter().filter_map(|biome| fs::metadata(Self::path(biome)).and_then(|m| m.modified()).ok()).max().unwrap_or(SystemTime::UNIX_EPOCH)
    }

    fn load() -> Result<Self, String> {
        let saved = Self::saved();
        let read = |name: &str| {
            let text = fs::read_to_string(Self::path(name)).map_err(|e| format!("{name}: {e}"))?;
            let biome: Biome = ron::from_str(&text).map_err(|e| format!("{name}: {e}"))?;
            biome.uniform().map_err(|e| format!("{name}: {e}"))
        };
        Ok(Self { looks: [read(BIOMES[0])?, read(BIOMES[1])?, read(BIOMES[2])?], saved })
    }
}

/// Lights in the world: position, and reach in metres.
#[derive(Resource, Default)]
pub struct Glows(pub Vec<Vec4>);

/// The same for magic, which changes every frame. Changing the material would send it again for
/// each of the thousands of things that share it (7 ms a frame), so these lights travel in the
/// camera's fog settings, which Sylva has no other use for. `ink.wesl` unpacks them.
///
/// `wave` travels with them: how far from the heart-tree a planted seed has changed the world, in
/// metres, and how much the sky and the light have followed, 0 to 1.
pub fn flashes(lights: [Vec4; MAX_FLASHES], wave: Vec2) -> DistanceFog {
    let [a, b, c] = lights;
    let raw = |v: Vec4| Color::LinearRgba(LinearRgba::from_vec4(v));
    DistanceFog {
        color: raw(a),
        directional_light_color: raw(b),
        directional_light_exponent: c.w,
        falloff: FogFalloff::Atmospheric { extinction: c.truncate(), inscattering: wave.extend(0.0) },
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct InkMaterial {
    #[uniform(0)]
    look: LookUniform,
    /// What the seed planted in the region turns it into.
    #[uniform(1)]
    next: LookUniform,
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
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct SkyMaterial {
    #[uniform(0)]
    look: LookUniform,
    #[uniform(1)]
    next: LookUniform,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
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

/// For bars and marks, which light must not change.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct HudMaterial {
    #[uniform(0)]
    look: LookUniform,
    /// How much of it has gone, 0 to 1, in the first number. Boards come and go this way.
    #[uniform(1)]
    pub gone: Vec4,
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
pub struct Ink(pub Handle<InkMaterial>);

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
    commands.insert_resource(Ink(inks.add(InkMaterial::default())));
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

fn apply(
    file: Res<BiomeFile>,
    glows: Res<Glows>,
    (place, region): (Res<Place>, Res<Region>),
    mut inks: ResMut<Assets<InkMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut huds: ResMut<Assets<HudMaterial>>,
    mut sun: Single<&mut Transform, With<Sun>>,
) {
    if !file.is_changed() && !glows.is_changed() && !region.is_changed() {
        return;
    }
    let mut look = file.looks[0].clone();
    for (slot, glow) in look.glows.iter_mut().zip(&glows.0) {
        *slot = *glow;
    }
    // Where the change starts from.
    let tree = place.0.heart_tree;
    (look.mist_height.z, look.mist_height.w) = (tree.x, tree.z);
    let next = match region.planted {
        Some(Seed::Frost) => file.looks[1].clone(),
        Some(Seed::Bloom) => file.looks[2].clone(),
        _ => look.clone(),
    };
    sun.look_to(-look.sun_direction.truncate(), Vec3::Y);
    for (_, material) in inks.iter_mut() {
        (material.look, material.next) = (look.clone(), next.clone());
    }
    for (_, material) in skies.iter_mut() {
        (material.look, material.next) = (look.clone(), next.clone());
    }
    for (_, material) in huds.iter_mut() {
        material.look = look.clone();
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
        assert!(Mat::ALL.iter().enumerate().all(|(i, mat)| *mat as usize == i + 1));
        for (mat, name) in [(Mat::Moss, "moss"), (Mat::Water, "water"), (Mat::Glow, "glow"), (Mat::ClothLight, "cloth_light")] {
            assert_eq!(names[mat as usize - 1], name);
        }
        // The shader names these by number.
        assert_eq!((Mat::Water as u8, Mat::Glow as u8, Mat::Ember as u8), (13, 18, 25));
    }
}
