//! How the Gardener is announced and followed: its name across the screen as it wakes, then a
//! wide bar at the top with its health, a notch where each phase ends and its balance beneath.
//! It is the one enemy too large to wear its bars over its head.

use crate::{hud::view_size, letters, look::HudInk, menu::Menu, meshing::mesh_of};
use bevy::{light::NotShadowCaster, prelude::*};
use sylva_sim::{
    SimSystems,
    balance::{FALLEN, FULL},
    fight::{Fighter, Vitals},
    gardener::{Gardener, INTRO},
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel};

pub struct BossBarPlugin;

impl Plugin for BossBarPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(Update, show.after(SimSystems));
    }
}

const NAME: &str = "The Gardener";
/// Distance from the camera, and width of one voxel there, as for the bars of the hero.
const AWAY: f32 = 0.5;
const VOXEL: f32 = 0.0021;
/// Length of the bar in voxels, and the height of health and of balance.
const LONG: i32 = 150;
const HIGH: i32 = 6;
const THIN: i32 = 2;
/// How long the name stands across the screen, from this moment of its waking.
const CALLED: (f32, f32) = (0.8, 3.8);
/// From this moment of its waking the bar comes up.
const COMES: f32 = INTRO * 0.6;
/// Voxels from the top of the view to the top of the name, and how high the whole is: the foot of
/// the view belongs to the hero, and notices hang under this.
const UNDER: f32 = 5.0;
const TALL: f32 = (HIGH + THIN + 4 + PLATE.y) as f32;

/// Fraction of the view occupied by the bar and its name.
pub(crate) fn depth(view: Vec2) -> f32 {
    (UNDER + TALL) * VOXEL / (2.0 * view.y * AWAY)
}

/// Whether the bar of this keeper is in the view.
pub(crate) fn shown(keeper: &Gardener, vitals: &Vitals) -> bool {
    keeper.awake > COMES && !vitals.is_down()
}

/// The pieces of the bar, hung in front of the camera.
#[derive(Component, Clone, Copy, PartialEq)]
enum Piece {
    Frame,
    Lost,
    Health,
    Balance,
    Name,
    /// A strip of lacquer behind it: pale letters are lost on pale gravel.
    NamePlate,
    /// The name across the screen, and its shadow.
    Title,
    Shadow,
}

fn carved(size: [i32; 3], f: impl FnMut(IVec3) -> Option<Mat>) -> Assembly {
    let mut out = Assembly::default();
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

/// Two hollows in a strip of the lacquer of the boards, with a red cord tied where each phase ends.
fn frame() -> Assembly {
    let (wide, tall) = (LONG + 6, HIGH + THIN + 5);
    carved([wide, tall, 3], |p| {
        let (x, y) = (p.x - 3, p.y);
        let health = (0..LONG).contains(&x) && (THIN + 3..THIN + 3 + HIGH).contains(&y);
        let balance = (0..LONG).contains(&x) && (1..1 + THIN).contains(&y);
        let notch = [LONG / 3, LONG * 2 / 3].iter().any(|at| (x - at).abs() < 1) && y > THIN + 1;
        let edge = p.x == 0 || p.x == wide - 1 || p.y == 0 || p.y == tall - 1;
        match () {
            _ if notch && p.z == 2 => Some(Mat::CinnabarDark),
            _ if health || balance => (p.z == 0).then_some(Mat::LacquerLit),
            _ if p.z < 2 => Some(if edge { Mat::Malachite } else { Mat::Lacquer }),
            _ => None,
        }
    })
}

/// The size of what is behind the name, and how far above its foot the letters stand.
const PLATE: IVec2 = IVec2::new(80, 15);
const PLATE_UNDER: f32 = 4.0;

fn plate() -> Assembly {
    carved([PLATE.x, PLATE.y, 1], |p| Some(if p.x == 0 || p.x == PLATE.x - 1 || p.y == 0 || p.y == PLATE.y - 1 { Mat::Malachite } else { Mat::Lacquer }))
}

fn bar(tall: i32, top: Mat, under: Mat) -> Assembly {
    carved([LONG, tall, 1], |p| Some(if p.y == 0 { under } else { top }))
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, ink: Res<HudInk>, mut meshes: ResMut<Assets<Mesh>>) {
    let shapes = [
        (Piece::Frame, frame()),
        (Piece::Lost, bar(HIGH, Mat::Flower, Mat::Flower)),
        (Piece::Health, bar(HIGH, Mat::Cinnabar, Mat::CinnabarDark)),
        (Piece::Balance, bar(THIN, Mat::Glow, Mat::Ochre)),
        (Piece::Name, letters::line(NAME, Mat::Silk)),
        (Piece::NamePlate, plate()),
        (Piece::Title, letters::line(NAME, Mat::Silk)),
        (Piece::Shadow, letters::line(NAME, Mat::Ink)),
    ];
    for (piece, shape) in shapes {
        let entity = commands.spawn((piece, Mesh3d(meshes.add(mesh_of(&shape))), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster)).id();
        commands.entity(*camera).add_child(entity);
    }
}

fn show(
    time: Res<Time>,
    projection: Single<&Projection, With<Camera3d>>,
    keepers: Query<(&Gardener, &Fighter, &Vitals)>,
    mut pieces: Query<(&Piece, &mut Transform, &mut Visibility)>,
    menu: Res<Menu>,
    // What the bar showed a moment ago.
    mut lost: Local<f32>,
) {
    let keeper = keepers.iter().next();
    let (health, balance, awake, standing) = keeper.map_or((1.0, 0.0, 0.0, false), |(keeper, fighter, vitals)| {
        let balance = fighter.balance;
        let full = if balance.down > 0.0 { balance.down / FALLEN } else { balance.fill / FULL };
        (vitals.health / vitals.health_most, full.min(1.0), keeper.awake, !vitals.is_down())
    });
    if health > *lost || !standing {
        *lost = health;
    } else {
        *lost += (health - *lost) * (1.0 - (-3.0 * time.delta_secs()).exp());
    }
    let view = view_size(*projection) * AWAY;
    let low = view.y - (UNDER + TALL) * VOXEL;
    let at = |x: f32, y: f32, z: f32| Vec3::new(x * VOXEL, low + y * VOXEL, -AWAY + z * VOXEL * 0.5);
    let left = -(LONG as f32) / 2.0;
    let called = standing && (CALLED.0..CALLED.1).contains(&awake);
    // It comes up as the bowed head does, not all at once.
    let rises = if standing { ((awake - COMES) * 2.5).clamp(0.0, 1.0) } else { 0.0 };
    for (piece, mut drawn, mut shown) in &mut pieces {
        let (visible, place, scale) = match piece {
            Piece::Frame => (rises > 0.0, at(left - 3.0, 0.0, 0.0), Vec3::new(1.0, rises, 1.0)),
            Piece::Lost => (rises >= 1.0, at(left, (THIN + 3) as f32, 1.0), Vec3::new(lost.max(0.001), 1.0, 1.0)),
            Piece::Health => (rises >= 1.0, at(left, (THIN + 3) as f32, 3.0), Vec3::new(health.max(0.001), 1.0, 1.0)),
            Piece::Balance => (rises >= 1.0 && balance > 0.0, at(left, 1.0, 3.0), Vec3::new(balance.max(0.001), 1.0, 1.0)),
            Piece::Name => (rises >= 1.0, at(-letters::width(NAME) as f32 / 2.0, (HIGH + THIN + 4) as f32 + PLATE_UNDER, 3.0), Vec3::ONE),
            Piece::NamePlate => (rises >= 1.0, at(-PLATE.x as f32 / 2.0, (HIGH + THIN + 4) as f32, 0.0), Vec3::ONE),
            Piece::Title | Piece::Shadow => {
                // Measured from the foot of the view, not from the bar.
                let large = 4.0 * (0.85 + 0.15 * ((awake - CALLED.0) * 5.0).clamp(0.0, 1.0));
                let out = if *piece == Piece::Shadow { Vec2::new(0.9, -0.9) } else { Vec2::ZERO };
                let x = (-letters::width(NAME) as f32 / 2.0 + out.x) * large;
                // High enough to leave the mask in sight.
                let y = view.y / VOXEL * 1.5 + out.y * large - (low + view.y) / VOXEL;
                (called, at(x, y, if *piece == Piece::Shadow { 1.0 } else { 3.0 }), Vec3::splat(large))
            }
        };
        *shown = if visible && !menu.is_open() { Visibility::Inherited } else { Visibility::Hidden };
        *drawn = Transform::from_translation(place).with_scale(scale * VOXEL);
    }
}
