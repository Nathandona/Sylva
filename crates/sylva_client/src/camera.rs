//! Third-person camera, and the keys and mouse that drive the hero.

use crate::{hero::Hero, look::{MAX_FLASHES, Sky, flashes}, menu, settings::{Do, Settings}};
use sylva_sim::{Body, fight::{Fighter, Side, Vitals}, gardener::Gardener};
use bevy::{
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    light::ShadowFilteringMethod,
    prelude::*,
    render::view::NoIndirectDrawing,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::f32::consts::{PI, TAU};
use sylva_sim::{Intent, Place, Player};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Orbit>()
            .init_resource::<Lock>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (command_hero, grab_mouse, lock_on, look_around).chain().run_if(menu::closed))
            .add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
    }
}

/// Metres between the camera and the hero, until the player turns the wheel. Far enough that a
/// full screen does not feel too close.
pub const AWAY: f32 = 7.8;
pub const AWAY_RANGE: (f32, f32) = (2.5, 13.0);

/// A colossus this close to the hero is looked at from further back, and so far up.
const COLOSSUS: f32 = 34.0;
const TIPS: f32 = 0.14;

#[derive(Resource)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// Seconds since the player last turned the camera.
    pub untouched: f32,
    /// How hard the camera shakes, 0 to 1.
    pub shake: f32,
    /// 1 when an enemy is locked: the camera steps aside so the hero does not hide it.
    pub aside: f32,
    /// 1 near a colossus: the camera steps back and tips up to take it in.
    pub tall: f32,
}

/// The enemy the camera and the hero keep facing.
#[derive(Resource, Default)]
pub struct Lock(pub Option<Entity>);

impl Default for Orbit {
    fn default() -> Self {
        Self { yaw: 0.12, pitch: -0.12, distance: AWAY, untouched: 0.0, shake: 0.0, aside: 0.0, tall: 0.0 }
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>, mut orbit: ResMut<Orbit>) {
    orbit.distance = settings.away;
    commands.spawn((
        Camera3d::default(),
        // The palette is chosen by eye, so colours reach the screen untouched.
        Tonemapping::None,
        flashes([Vec4::ZERO; MAX_FLASHES], Vec3::ZERO),
        Msaa::Sample4,
        // A few hundred things in view: letting the card sort them out costs more than it saves.
        NoIndirectDrawing,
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
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut cursor) = cursor.single_mut() else { return };
    if buttons.just_pressed(MouseButton::Left) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// A key or the middle button: keep facing the enemy closest to the middle of the view, or let go.
fn lock_on(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    orbit: Res<Orbit>,
    heroes: Query<(&Player, &Body, &Vitals)>,
    foes: Query<(Entity, &Body, &Fighter, &Vitals), Without<Player>>,
    settings: Res<Settings>,
    colossi: Query<(), With<Gardener>>,
    mut lock: ResMut<Lock>,
) {
    let Some((_, hero, alive)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let pressed = settings.just_pressed(&keys, Do::Lock) || buttons.just_pressed(MouseButton::Middle);
    let view = Vec2::new(-orbit.yaw.sin(), -orbit.yaw.cos());
    // A colossus can be locked from across its garden.
    let wide = |foe: Entity| colossi.get(foe).map_or(1.0, |_| 2.2);
    let closest = |reach: f32, least: f32| {
        foes.iter()
            .filter(|(_, _, fighter, vitals)| fighter.side == Side::Foes && !vitals.is_down())
            .map(|(foe, body, ..)| (foe, (body.at - hero.at).xz()))
            .filter(|(foe, gap)| gap.length() < reach * wide(*foe) && gap.normalize_or_zero().dot(view) > least)
            .min_by(|(_, a), (_, b)| {
                let cost = |gap: &Vec2| gap.length() * (2.0 - gap.normalize_or_zero().dot(view));
                cost(a).total_cmp(&cost(b))
            })
            .map(|(foe, _)| foe)
    };
    if let Some(foe) = lock.0 {
        let held = foes.get(foe).ok().map(|(_, body, _, vitals)| (body.at.distance(hero.at), vitals.is_down()));
        match held {
            _ if pressed || alive.is_down() => lock.0 = None,
            Some((away, false)) if away < 20.0 * wide(foe) => {}
            // On to the next one, if it is already part of the fight.
            Some((_, true)) => lock.0 = closest(9.0, -1.0),
            _ => lock.0 = None,
        }
    } else if pressed && !alive.is_down() {
        lock.0 = closest(16.0, 0.2);
    }
}

fn axis(keys: &ButtonInput<KeyCode>, plus: KeyCode, minus: KeyCode) -> f32 {
    keys.pressed(plus) as i32 as f32 - keys.pressed(minus) as i32 as f32
}

fn both(settings: &Settings, keys: &ButtonInput<KeyCode>, plus: Do, minus: Do) -> f32 {
    settings.pressed(keys, plus) as i32 as f32 - settings.pressed(keys, minus) as i32 as f32
}

/// Mouse, or arrow keys: many laptops switch the touchpad off while a key is held.
fn look_around(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    lock: Res<Lock>,
    bodies: Query<(&Body, Option<&Player>)>,
    mut settings: ResMut<Settings>,
    mut orbit: ResMut<Orbit>,
) {
    let dt = time.delta_secs();
    let mut turn = Vec2::new(
        axis(&keys, KeyCode::ArrowLeft, KeyCode::ArrowRight) * 2.4 * dt,
        axis(&keys, KeyCode::ArrowUp, KeyCode::ArrowDown) * 1.4 * dt,
    );
    if cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) {
        turn -= motion.delta * Vec2::new(0.0026, 0.0022 * if settings.flip { -1.0 } else { 1.0 }) * settings.mouse;
    }
    orbit.untouched = if turn == Vec2::ZERO { orbit.untouched + dt } else { 0.0 };
    // Left alone, the camera comes round by itself when the hero walks sideways.
    let hero = bodies.iter().find(|(_, player)| *player == Some(&Player(0)));
    if let (Some(Ok((foe, _))), Some((hero, _))) = (lock.0.map(|foe| bodies.get(foe)), hero) {
        let gap = (foe.at - hero.at).xz();
        if gap.length() > 0.7 {
            // Slightly to the side, so both are seen.
            let off = (-gap.x).atan2(-gap.y) + 0.24 - orbit.yaw;
            // Not too fast: a dash can end right behind them.
            turn.x += (((off + PI).rem_euclid(TAU) - PI) * (1.0 - (-6.0 * dt).exp())).clamp(-3.6 * dt, 3.6 * dt);
        }
    } else if orbit.untouched > 0.8 {
        turn.x += both(&settings, &keys, Do::Left, Do::Right) * 0.9 * dt;
    }
    orbit.yaw += turn.x;
    orbit.pitch = (orbit.pitch + turn.y).clamp(-1.2, 0.6);
    if scroll.delta.y != 0.0 {
        orbit.distance = (orbit.distance * (1.0 - scroll.delta.y.clamp(-3.0, 3.0) * 0.08)).clamp(AWAY_RANGE.0, AWAY_RANGE.1);
        settings.away = orbit.distance;
    }
}

/// The local player only writes an intent, in world space. The simulation does the rest.
/// Keys go by their place, so WASD on QWERTY is ZQSD on AZERTY.
pub(crate) fn command_hero(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    orbit: Res<Orbit>,
    lock: Res<Lock>,
    bodies: Query<&Body>,
    settings: Res<Settings>,
    mut players: Query<(&Player, &Body, &mut Intent)>,
) {
    // The click that takes the mouse is not a blow.
    let mouse = cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None);
    let clicked = |button| mouse && buttons.just_pressed(button);
    let foe = lock.0.and_then(|foe| bodies.get(foe).ok());
    let (ahead, right) = (both(&settings, &keys, Do::Ahead, Do::Back), both(&settings, &keys, Do::Right, Do::Left));
    let (held, now) = (|what| settings.pressed(&keys, what), |what| settings.just_pressed(&keys, what));
    let (sin, cos) = orbit.yaw.sin_cos();
    let walk = Vec2::new(-sin, -cos) * ahead + Vec2::new(cos, -sin) * right;
    for (player, body, mut intent) in &mut players {
        if *player != Player(0) {
            continue;
        }
        intent.walk = walk.clamp_length_max(1.0);
        intent.run = held(Do::Run);
        intent.jump_held = held(Do::Jump);
        intent.jump |= now(Do::Jump);
        intent.attack |= now(Do::Light) || clicked(MouseButton::Left);
        intent.heavy_held = held(Do::Heavy) || (mouse && buttons.pressed(MouseButton::Right));
        intent.look = Some(Vec2::new(-sin, -cos));
        for (slot, what) in Do::SPELLS.into_iter().enumerate() {
            if now(what) {
                intent.cast = Some(slot as u8);
            }
        }
        intent.reach_out |= now(Do::Reach);
        intent.drink |= now(Do::Drink);
        intent.heavy |= now(Do::Heavy) || clicked(MouseButton::Right);
        intent.face = foe.map(|foe| (foe.at - body.at).xz().normalize_or(body.forward()));
        intent.roll |= now(Do::Roll);
    }
}

pub fn follow(
    time: Res<Time>,
    lock: Res<Lock>,
    mut orbit: ResMut<Orbit>,
    place: Res<Place>,
    heroes: Query<(&Player, &Hero, &Fighter)>,
    colossi: Query<(&Body, &Vitals), With<Gardener>>,
    settings: Res<Settings>,
    mut late: Local<(Vec3, Vec3)>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut sky: Single<&mut Transform, (With<Sky>, Without<Camera3d>)>,
) {
    let Some((_, hero, fighter)) = heroes.iter().find(|(player, ..)| **player == Player(0)) else { return };
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    let wanted = lock.0.is_some() as i32 as f32;
    orbit.aside += (wanted - orbit.aside) * (1.0 - (-5.0 * time.delta_secs()).exp());
    // Left behind by a dash, then it catches up.
    let (last, behind) = &mut *late;
    if fighter.dashing() {
        *behind = (*behind - (hero.feet - *last).with_y(0.0) * 0.6).clamp_length_max(4.5);
    }
    *behind *= (-7.0 * time.delta_secs()).exp();
    *last = hero.feet;
    let near = colossi.iter().any(|(body, vitals)| !vitals.is_down() && body.at.distance(hero.feet) < COLOSSUS);
    orbit.tall += (near as i32 as f32 - orbit.tall) * (1.0 - (-1.8 * time.delta_secs()).exp());
    let distance_wanted = orbit.distance * (1.0 + 0.4 * orbit.tall);
    let shoulder = hero.feet.with_y(hero.eye) + *behind + Vec3::Y * (1.75 + orbit.aside * 0.3 + orbit.tall * 0.7) + rotation * Vec3::X * (0.35 + orbit.aside * 0.75);
    let back = rotation * Vec3::Z;

    // Walk backwards from the hero and stop before entering the ground or a trunk.
    let mut distance = 0.6;
    while distance < distance_wanted {
        let p = shoulder + back * (distance + 0.25);
        let buried = place.0.floor(p.x, p.z, p.y) + 0.3 > p.y;
        let in_trunk = place.0.blocked(p.xz(), -0.15);
        if buried || in_trunk {
            break;
        }
        distance += 0.1;
    }
    orbit.shake *= (-9.0 * time.delta_secs()).exp();
    let (t, strength) = (time.elapsed_secs() * 47.0, if settings.shake { orbit.shake * 0.02 } else { 0.0 });
    let shaken = Quat::from_euler(EulerRot::YXZ, t.sin() * strength, (t * 1.31).cos() * strength, (t * 0.83).sin() * strength);
    camera.translation = shoulder + back * distance.min(distance_wanted);
    // Tipped up without moving, so that the head of a colossus stays in the picture.
    camera.rotation = rotation * Quat::from_rotation_x(TIPS * orbit.tall) * shaken;
    sky.translation = camera.translation;
}
