//! Third-person camera, and the keys and mouse that drive the hero.

use crate::{hero::Hero, look::Sky};
use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    light::ShadowFilteringMethod,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use sylva_sim::{Intent, Place, Player};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Orbit>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (grab_mouse, look_around, command_hero).chain())
            .add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
    }
}

#[derive(Resource)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// Seconds since the player last turned the camera.
    pub untouched: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self { yaw: 0.12, pitch: -0.12, distance: 6.2, untouched: 0.0 }
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // The palette is chosen by eye, so colours reach the screen untouched.
        Tonemapping::None,
        Msaa::Sample4,
        // Crisp edges suit flat light, and they are the cheapest.
        ShadowFilteringMethod::Hardware2x2,
        DebandDither::Disabled,
        Projection::Perspective(PerspectiveProjection {
            fov: 58f32.to_radians(),
            near: 0.1,
            far: 2500.0,
            ..default()
        }),
    ));
}

fn grab_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut cursor) = cursor.single_mut() else { return };
    if buttons.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    } else if keys.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

fn axis(keys: &ButtonInput<KeyCode>, plus: KeyCode, minus: KeyCode) -> f32 {
    keys.pressed(plus) as i32 as f32 - keys.pressed(minus) as i32 as f32
}

/// Mouse, or arrow keys: many laptops switch the touchpad off while a key is held.
fn look_around(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    mut orbit: ResMut<Orbit>,
) {
    let dt = time.delta_secs();
    let mut turn = Vec2::new(
        axis(&keys, KeyCode::ArrowLeft, KeyCode::ArrowRight) * 2.4 * dt,
        axis(&keys, KeyCode::ArrowUp, KeyCode::ArrowDown) * 1.4 * dt,
    );
    if cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) {
        turn -= motion.delta * Vec2::new(0.0026, 0.0022);
    }
    orbit.untouched = if turn == Vec2::ZERO { orbit.untouched + dt } else { 0.0 };
    // Left alone, the camera comes round by itself when the hero walks sideways.
    if orbit.untouched > 0.8 {
        turn.x += axis(&keys, KeyCode::KeyA, KeyCode::KeyD) * 0.9 * dt;
    }
    orbit.yaw += turn.x;
    orbit.pitch = (orbit.pitch + turn.y).clamp(-1.2, 0.6);
    orbit.distance = (orbit.distance * (1.0 - scroll.delta.y.clamp(-3.0, 3.0) * 0.08)).clamp(2.5, 13.0);
}

/// The local player only writes an intent, in world space. The simulation does the rest.
/// Reads physical key positions, so WASD on QWERTY is ZQSD on AZERTY.
fn command_hero(keys: Res<ButtonInput<KeyCode>>, orbit: Res<Orbit>, mut players: Query<(&Player, &mut Intent)>) {
    let (ahead, right) = (axis(&keys, KeyCode::KeyW, KeyCode::KeyS), axis(&keys, KeyCode::KeyD, KeyCode::KeyA));
    let (sin, cos) = orbit.yaw.sin_cos();
    let walk = Vec2::new(-sin, -cos) * ahead + Vec2::new(cos, -sin) * right;
    for (player, mut intent) in &mut players {
        if *player != Player(0) {
            continue;
        }
        intent.walk = walk.clamp_length_max(1.0);
        intent.run = keys.pressed(KeyCode::ShiftLeft);
        intent.jump_held = keys.pressed(KeyCode::Space);
        intent.jump |= keys.just_pressed(KeyCode::Space);
        intent.roll |= keys.just_pressed(KeyCode::ControlLeft) || keys.just_pressed(KeyCode::KeyC);
    }
}

fn follow(
    orbit: Res<Orbit>,
    place: Res<Place>,
    heroes: Query<(&Player, &Hero)>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<Camera3d>)>,
) {
    let Some((_, hero)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    let shoulder = hero.feet.with_y(hero.eye) + Vec3::Y * 1.75 + rotation * Vec3::X * 0.35;
    let back = rotation * Vec3::Z;

    // Walk backwards from the hero and stop before entering the ground or a trunk.
    let mut distance = 0.6;
    while distance < orbit.distance {
        let p = shoulder + back * (distance + 0.25);
        let buried = place.0.floor(p.x, p.z, p.y) + 0.3 > p.y;
        let in_trunk = place.0.solids.iter().any(|s| s.at.distance(Vec2::new(p.x, p.z)) < s.radius * 0.8);
        if buried || in_trunk {
            break;
        }
        distance += 0.1;
    }
    camera.translation = shoulder + back * distance.min(orbit.distance);
    camera.rotation = rotation;
    sky.translation = camera.translation;
}
