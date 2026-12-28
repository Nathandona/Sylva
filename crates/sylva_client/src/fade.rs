//! One level of detail passes into the next over half a second, point by point, or an eye would
//! catch every tree and hill that changes shape as one walks. What is new wears the fading ink until
//! it is whole, and what it replaces keeps standing as a copy that goes at the same pace, each point
//! of the screen showing one or the other. When each began travels in its `MeshTag`: nothing is sent
//! to the graphics card while it lasts.

use crate::{
    look::{Ink, InkMaterial},
    stream::Triangles,
};
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, mesh::MeshTag, prelude::*};

/// Seconds it takes. The same as in `ink.wesl`.
const TAKES: f32 = 0.5;
/// In a tag, says that it goes. The rest are milliseconds.
const GOES: u32 = 1 << 31;

/// Wears the fading ink until then, in seconds.
#[derive(Component)]
pub struct Coming(f32);

/// A copy of what was there before, until then.
#[derive(Component)]
pub struct Going(f32);

/// What a system needs to fade things.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Fades<'w> {
    time: Res<'w, Time>,
    ink: Res<'w, Ink>,
}

impl Fades<'_> {
    fn tag(&self, goes: bool) -> MeshTag {
        MeshTag::new((self.time.elapsed_secs_wrapped() * 1000.0) as u32 | if goes { GOES } else { 0 })
    }

    fn ends(&self) -> f32 {
        // A frame more, so that it is whole before it takes its own ink again.
        self.time.elapsed_secs() + TAKES + 0.04
    }

    /// This one is new here.
    pub fn come(&self, thing: &mut EntityCommands) {
        thing.insert((MeshMaterial3d(self.ink.1.clone()), self.tag(false), Coming(self.ends())));
    }

    /// Something that looked like this has just left.
    pub fn go(&self, commands: &mut Commands, mesh: Mesh3d, count: Triangles, at: Transform) {
        commands.spawn((mesh, count, at, MeshMaterial3d(self.ink.1.clone()), self.tag(true), Going(self.ends()), NotShadowCaster));
    }
}

pub fn end(mut commands: Commands, time: Res<Time>, ink: Res<Ink>, coming: Query<(Entity, &Coming)>, going: Query<(Entity, &Going)>) {
    let now = time.elapsed_secs();
    for (entity, _) in coming.iter().filter(|(_, coming)| coming.0 < now) {
        commands.entity(entity).insert(MeshMaterial3d::<InkMaterial>(ink.0.clone())).remove::<(Coming, MeshTag)>();
    }
    for (entity, _) in going.iter().filter(|(_, going)| going.0 < now) {
        commands.entity(entity).despawn();
    }
}

/// The graphics card learns to draw the fading ink before it is needed, on something too small to be
/// seen, or the first thing to fade would be missing while it learns.
pub fn learn(commands: &mut Commands, ink: &Ink, (mesh, count): (Handle<Mesh>, Triangles)) {
    let nothing = Transform::from_scale(Vec3::splat(1e-6));
    commands.spawn((Mesh3d(mesh), count, nothing, MeshMaterial3d(ink.1.clone()), MeshTag::new(0), NoFrustumCulling, NotShadowCaster));
}
