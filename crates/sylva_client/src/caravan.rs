//! A caravan under attack: a cart on its side with its goods around it, and the two porters who
//! cower behind it until those who stopped it are beaten. The porters are only drawn: no blow and
//! no spell knows of them, and all they do is read from the chest of the cart.

use crate::{
    effects::{Chips, spark},
    look::Ink,
    magic::Shines,
    meshing::{Strokes, mesh_of, standing},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use sylva_sim::{Body, Place, Player, SimSystems, loot::Chest, wild::Lair};
use sylva_worldgen::{Assembly, Find, FindKind, Mat, Part, RegionId, VoxelModel, detours::turned, noise::hash};

pub struct CaravanPlugin;

impl Plugin for CaravanPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (stand, struggle, porters).chain().after(SimSystems));
    }
}

const VOXEL: f32 = 0.065;
const FINE: f32 = 0.05;
/// A hero this close to the cart, and those around it have better to do than to shake it.
const BUSY: f32 = 15.0;

/// Part of a caravan, which goes with its region.
#[derive(Component)]
struct Stands(RegionId);

#[derive(Component)]
struct Cart {
    chest: Lair,
    turn: Quat,
}

#[derive(Component)]
struct Wheel;

#[derive(Component)]
struct Pennant(Quat);

#[derive(Component)]
struct Porter {
    chest: Lair,
    /// Where it faces while it cowers.
    yaw: f32,
    at: Vec3,
    which: usize,
    /// From cowering (0) to standing (1).
    up: f32,
}

#[derive(Component)]
struct Trunk;

#[derive(Component)]
struct Head;

/// An arm, to the left (-1) or to the right (1).
#[derive(Component)]
struct Arm(f32);

fn put(out: &mut Assembly, size: [i32; 3], pivot: [f32; 3], at: Vec3, turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) {
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), at, turn, voxel));
}

fn wood(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 4, p.y / 2 + p.z * 5, salt) {
        v if v > 0.7 => Mat::Earth,
        v if v < 0.25 => Mat::BarkDark,
        _ => Mat::Bark,
    }
}

/// The bed of the cart, standing on its long side, with its underside to the road (-z).
fn bed() -> Assembly {
    let mut out = Assembly::default();
    // Planks, with a gap between them, and three braces across.
    put(&mut out, [40, 22, 3], [20.0, 0.0, 1.5], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let brace = p.x % 16 >= 3 && p.x % 16 < 6;
        let plank = p.y % 5;
        (brace || plank != 4 && !(p.y > 17 && p.x > 33 - (p.y - 17) * 2)).then(|| if brace { Mat::BarkDark } else { wood(p.with_y(p.y / 5 * 3), 11) })
    });
    // Its sides reach back from the edge on the ground and the one in the air.
    for (y, keep) in [(0.0f32, 40), (20.0 * VOXEL, 27)] {
        put(&mut out, [40, 2, 10], [20.0, 0.0, 0.0], Vec3::new(0.0, y, 0.05), Quat::IDENTITY, VOXEL, |p| {
            let post = p.x % 13 < 2;
            (p.x < keep && (post || p.z > 6 || p.z < 3)).then(|| if post { Mat::BarkDark } else { wood(p, 12) })
        });
    }
    // Iron at the corners.
    for x in [-19.0f32, 19.0] {
        for y in [1.0f32, 20.0] {
            put(&mut out, [3, 3, 4], [1.5, 1.5, 2.0], Vec3::new(x, y, 0.0) * VOXEL, Quat::IDENTITY, VOXEL, |_| Some(Mat::Ink));
        }
    }
    // The axle that sticks out under it.
    put(&mut out, [4, 4, 9], [2.0, 2.0, 8.0], Vec3::new(0.0, 11.0 * VOXEL, -0.05), Quat::IDENTITY, VOXEL, |p| Some(if p.z < 1 { Mat::Ink } else { Mat::BarkDark }));
    // One shaft still whole, down to the ground, and the other snapped off short.
    let shaft = |out: &mut Assembly, from: Vec3, to: Vec3, salt: i32| {
        let long = (from.distance(to) / VOXEL) as i32;
        let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
        put(out, [3, long, 3], [1.5, 0.0, 1.5], from, turn, VOXEL, |p| {
            let splintered = salt > 0 && p.y > long - 4 && hash(p.x, p.y, p.z + salt) > 0.45;
            (!splintered).then_some(if splintered || salt > 0 && p.y > long - 6 { Mat::Path } else { wood(p, 14) })
        });
    };
    shaft(&mut out, Vec3::new(-1.25, 1.1, 0.1), Vec3::new(-2.55, 0.05, -0.35), 0);
    shaft(&mut out, Vec3::new(-1.25, 0.25, 0.3), Vec3::new(-1.85, 0.15, 0.55), 3);
    shaft(&mut out, Vec3::new(-2.15, 0.07, 1.0), Vec3::new(-2.9, 0.07, 0.35), 5);
    // The canvas, torn off its hoops and thrown over the upper side.
    for (z, hang, salt) in [(-0.14f32, 9, 21), (0.62, 17, 22)] {
        put(&mut out, [26, hang, 1], [13.0, hang as f32, 0.5], Vec3::new(0.2, 1.48, z), Quat::from_rotation_x(-z.signum() * 0.12) * Quat::from_rotation_z(0.04), VOXEL, |p| {
            let torn = (hash(p.x / 2, salt, 3) * 7.0) as i32;
            (p.y >= torn).then_some(if (p.x + 2) % 9 < 3 { Mat::Ochre } else { Mat::ClothLight })
        });
    }
    put(&mut out, [26, 2, 14], [13.0, 0.0, 0.0], Vec3::new(0.2, 1.42, -0.18), Quat::IDENTITY, VOXEL, |p| {
        (p.y == 1 || p.z == 0 || p.z == 13).then_some(if (p.x + 2) % 9 < 3 { Mat::Ochre } else { Mat::ClothLight })
    });
    // The hoop that is left.
    put(&mut out, [2, 17, 16], [1.0, 0.0, 0.0], Vec3::new(1.2, 0.0, 0.05), Quat::from_rotation_y(0.12), VOXEL, |p| {
        let q = Vec2::new(p.y as f32 - 0.5, p.z as f32 - 0.5) / Vec2::new(16.0, 15.0);
        let r = q.length();
        (r > 0.86 && r <= 1.02).then_some(Mat::Bamboo)
    });
    out
}

/// A wheel of eight spokes around its middle, facing z. `broken` has lost a part of its rim.
fn wheel(broken: bool) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [25, 25, 3], [12.5, 12.5, 1.5], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let q = p.xy().as_vec2() - 12.0;
        let (r, turn) = (q.length(), q.y.atan2(q.x));
        if broken && turn > 0.3 && turn < 1.7 && r > 4.0 + hash(p.x, p.y, 8) * 4.0 {
            return None;
        }
        let spoke = (turn / (TAU / 8.0)).round() * TAU / 8.0;
        let near = q.perp_dot(Vec2::from_angle(spoke)).abs() < 1.0;
        match () {
            _ if r > 12.3 => None,
            _ if r > 10.9 => Some(Mat::Ink),
            _ if r > 8.8 => Some(if p.z == 1 || hash(p.x / 3, p.y / 3, 4) > 0.5 { Mat::Bark } else { Mat::Earth }),
            _ if r < 3.2 => Some(if r < 1.5 { Mat::Ink } else { Mat::BarkDark }),
            _ => (near && p.z == 1).then_some(Mat::Bamboo),
        }
    });
    out
}

/// A bundle of goods, roped.
fn bale(salt: i32) -> Assembly {
    let mut out = Assembly::default();
    let cloth = [Mat::Ochre, Mat::ClothLight, Mat::Path, Mat::Cloth][salt as usize % 4];
    put(&mut out, [13, 9, 10], [6.5, 0.0, 5.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let q = (p.as_vec3() - Vec3::new(6.0, 4.0, 4.5)) / Vec3::new(6.8, 5.0, 5.4);
        let round = q.x.abs().powi(4) + q.y.abs().powi(4) + q.z.abs().powi(4) < 1.0;
        let rope = p.x == 3 || p.x == 9 || p.z == 4;
        round.then_some(if rope { Mat::BarkDark } else if hash(p.x / 3, p.y / 2, p.z / 3 + salt) > 0.78 { Mat::Earth } else { cloth })
    });
    out
}

/// Jars and a gourd that rolled out.
fn pots(salt: i32) -> Assembly {
    let mut out = Assembly::default();
    for i in 0..3 {
        let dice = |n: i32| hash(i, n + salt, 33);
        let lies = dice(1) > 0.45;
        let at = Vec3::new(dice(2) - 0.5, if lies { 0.13 } else { 0.0 }, dice(3) - 0.5) * Vec3::new(1.0, 1.0, 1.0);
        let turn = Quat::from_rotation_y(dice(4) * TAU) * if lies { Quat::from_rotation_z(FRAC_PI_2) } else { Quat::IDENTITY };
        put(&mut out, [7, 9, 7], [3.5, if lies { 4.5 } else { 0.0 }, 3.5], at, turn, FINE, |p| {
            let r = Vec2::new(p.x as f32 - 3.0, p.z as f32 - 3.0).length();
            let wide = [2.2, 2.9, 3.4, 3.4, 3.1, 2.4, 1.6, 1.5, 2.1][p.y as usize];
            (r < wide).then_some(if p.y == 6 { Mat::BarkDark } else if p.y == 3 { Mat::Path } else if salt % 2 == 0 { Mat::Earth } else { Mat::RockDark })
        });
    }
    out
}

/// A bamboo pole with a long pennant, stuck out of the wreck: seen from the road above the grass.
fn pole() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [2, 34, 2], [1.0, 0.0, 1.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| Some(if p.y % 9 == 0 { Mat::Earth } else { Mat::Bamboo }));
    out
}

fn pennant() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [22, 10, 1], [0.0, 10.0, 0.5], Vec3::ZERO, Quat::IDENTITY, VOXEL, |p| {
        let t = p.x as f32 / 22.0;
        let (low, high) = (4.0 * t, 10.0 - 2.0 * t);
        let torn = p.x > 16 && (p.y as f32 - 5.0).abs() < (p.x - 16) as f32 * 0.6;
        (!torn && (p.y as f32) >= low && (p.y as f32) < high).then_some(if (p.y as f32 - low) < 2.0 { Mat::ClothLight } else { Mat::Ochre })
    });
    out
}

/// A paper lamp that fell off and still burns.
fn lamp() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [7, 9, 7], [3.5, 0.0, 3.5], Vec3::ZERO, Quat::from_rotation_z(0.5), FINE, |p| {
        let r = Vec2::new(p.x as f32 - 3.0, p.z as f32 - 3.0).length();
        (r < if p.y == 0 || p.y == 8 { 2.0 } else { 3.3 }).then_some(if p.y == 0 || p.y == 8 || p.x == 3 || p.z == 3 { Mat::BarkDark } else { Mat::Glow })
    });
    out
}

/// The pieces of a porter: trunk with its pack, head, arm and leg. It looks towards -z.
fn porter_trunk(which: usize) -> Assembly {
    let mut out = Assembly::default();
    let robe = if which == 0 { Mat::ClothLight } else { Mat::Ochre };
    put(&mut out, [9, 10, 7], [4.5, 0.0, 3.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let q = (p.xz().as_vec2() - Vec2::new(4.0, 3.0)) / Vec2::new(4.6 - p.y as f32 * 0.14, 3.6);
        (q.length() < 1.0).then_some(if p.y == 2 { Mat::BarkDark } else if p.x == 4 && p.z < 2 && p.y > 4 { Mat::Cloth } else { robe })
    });
    // The pack, taller than who carries it.
    let back = Vec3::new(0.0, 0.02, 0.33);
    put(&mut out, [14, 17, 9], [7.0, 0.0, 4.5], back, Quat::IDENTITY, FINE, |p| {
        let q = (p.as_vec3() - Vec3::new(6.5, 8.0, 4.0)) / Vec3::new(7.4, 9.4, 5.0);
        let inside = q.x.abs().powi(4) + q.y.abs().powi(4) + q.z.abs().powi(4) < 1.0;
        let weave = (p.x / 2 + p.y / 2) % 2 == 0;
        inside.then_some(match () {
            _ if p.x == 3 || p.x == 10 || p.y == 11 => Mat::BarkDark,
            _ if p.y > 11 => if which == 0 { Mat::Cloth } else { Mat::ClothLight },
            _ if weave => Mat::Bamboo,
            _ => Mat::Earth,
        })
    });
    // A mat rolled on top, and a pot that swings from the side.
    put(&mut out, [17, 5, 5], [8.5, 0.0, 2.5], back + Vec3::Y * 16.0 * FINE, Quat::IDENTITY, FINE, |p| {
        let r = Vec2::new(p.y as f32 - 2.0, p.z as f32 - 2.0).length();
        (r < 2.7).then_some(if p.x == 3 || p.x == 13 { Mat::BarkDark } else if r < 1.0 { Mat::Path } else if which == 0 { Mat::Ochre } else { Mat::Cloth })
    });
    put(&mut out, [5, 6, 5], [2.5, 6.0, 2.5], back + Vec3::new(if which == 0 { 0.42 } else { -0.42 }, 0.34, 0.0), Quat::from_rotation_z(0.15), FINE, |p| {
        let r = Vec2::new(p.x as f32 - 2.0, p.z as f32 - 2.0).length();
        (r < [2.0, 2.7, 2.7, 2.0, 1.0, 1.4][p.y as usize]).then_some(Mat::Earth)
    });
    out
}

fn porter_head(which: usize) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [8, 7, 8], [4.0, 0.0, 4.0], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        let q = p.as_vec3() - Vec3::new(3.5, 3.0, 3.5);
        let eye = p.z == 0 && p.y == 3 && (p.x == 2 || p.x == 5);
        (q.abs().max_element() < 4.0 && q.length() < 4.6).then_some(match () {
            _ if eye => Mat::Ink,
            _ if p.z > 4 || p.y > 4 => Mat::Hair,
            _ => Mat::Skin,
        })
    });
    // A wide hat.
    put(&mut out, [15, 4, 15], [7.5, 0.0, 7.5], Vec3::Y * 5.5 * FINE, Quat::from_rotation_x(0.1), FINE, |p| {
        let r = Vec2::new(p.x as f32 - 7.0, p.z as f32 - 7.0).length();
        (r < 7.6 - p.y as f32 * 2.1).then_some(if p.y == 0 && r > 6.0 { Mat::BarkDark } else if which == 0 { Mat::Path } else { Mat::Bamboo })
    });
    out
}

fn porter_arm(which: usize) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [3, 8, 3], [1.5, 7.5, 1.5], Vec3::ZERO, Quat::IDENTITY, FINE, |p| {
        Some(if p.y < 2 { Mat::Skin } else if which == 0 { Mat::ClothLight } else { Mat::Ochre })
    });
    out
}

fn porter_legs() -> Assembly {
    let mut out = Assembly::default();
    for x in [-0.11f32, 0.11] {
        put(&mut out, [3, 7, 4], [1.5, 0.0, 2.5], Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, FINE, |p| {
            (p.z > 0 || p.y < 2).then_some(if p.y < 2 { Mat::BarkDark } else { Mat::Cloth })
        });
    }
    out
}

/// Where the hips of a porter are over the ground.
const HIPS: f32 = 0.34;

#[allow(clippy::too_many_arguments)]
fn stand(mut commands: Commands, place: Res<Place>, old: Query<(Entity, &Stands)>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in old.iter().filter(|(_, stands)| place.0.site(stands.0).is_none()) {
        commands.entity(entity).despawn();
    }
    for site in place.0.sites().filter(|site| !old.iter().any(|(_, stands)| stands.0 == site.id)) {
        for find in site.finds.iter().filter(|find| find.kind == FindKind::Caravan) {
            raise(&mut commands, &place, site.id, find, &ink, &mut meshes);
        }
    }
}

fn raise(commands: &mut Commands, place: &Place, region: RegionId, find: &Find, ink: &Ink, meshes: &mut Assets<Mesh>) {
    let Some(chest) = find.chest.map(|which| Lair { region, which }) else { return };
    let ink = || MeshMaterial3d(ink.0.clone());
    let turn = Quat::from_rotation_y(find.yaw);
    let salt = (find.at.x * 5.0) as i32;
    // A spot of its own, on its own ground.
    let ground = |x: f32, z: f32| {
        let p = find.at.xz() + turned(find.yaw, Vec2::new(x, z));
        Vec3::new(p.x, place.0.terrain.surface(p.x, p.y), p.y)
    };
    commands
        .spawn((Stands(region), Cart { chest, turn }, Mesh3d(meshes.add(standing(&bed(), Strokes::Short).build())), ink(), Transform::from_translation(find.at).with_rotation(turn)))
        .with_children(|cart| {
            cart.spawn((Wheel, Mesh3d(meshes.add(mesh_of(&wheel(false)))), ink(), Transform::from_xyz(0.0, 11.0 * VOXEL, -0.62)));
            let lean = Quat::from_rotation_z(-0.42) * Quat::from_rotation_x(0.1);
            let foot = Vec3::new(1.15, 0.9, 0.2);
            cart.spawn((Mesh3d(meshes.add(mesh_of(&pole()))), ink(), Transform::from_translation(foot).with_rotation(lean)));
            let top = foot + lean * Vec3::Y * 33.0 * VOXEL;
            let flies = Quat::from_rotation_z(-0.1);
            cart.spawn((Pennant(flies), Mesh3d(meshes.add(mesh_of(&pennant()))), ink(), Transform::from_translation(top).with_rotation(flies)));
        });
    // The other wheel lies flat where it came down.
    let lies = Quat::from_rotation_y(hash(salt, 1, 5) * TAU) * Quat::from_rotation_x(FRAC_PI_2 - 0.12);
    commands.spawn((Stands(region), Mesh3d(meshes.add(mesh_of(&wheel(true)))), ink(), Transform::from_translation(ground(1.9, -1.9) + Vec3::Y * 0.16).with_rotation(lies)));
    for (i, mark) in find.marks.iter().skip(2).enumerate() {
        let dice = |n: i32| hash(salt + i as i32, n, 6);
        let turn = Quat::from_rotation_y(dice(1) * TAU) * Quat::from_rotation_z((dice(2) - 0.5) * 0.3);
        let mesh = Mesh3d(meshes.add(mesh_of(&bale(salt + i as i32))));
        commands.spawn((Stands(region), mesh.clone(), ink(), Transform::from_translation(*mark - Vec3::Y * 0.04).with_rotation(turn)));
        // Two of them came down on one another.
        if i % 2 == 0 {
            let on = Vec3::new(dice(3) * 0.2 - 0.1, 0.5, dice(4) * 0.2 - 0.1);
            commands.spawn((Stands(region), mesh, ink(), Transform::from_translation(*mark + on).with_rotation(turn * Quat::from_rotation_y(1.2) * Quat::from_rotation_x(0.2)).with_scale(Vec3::splat(0.8))));
        }
    }
    for (i, (x, z)) in [(0.0, -1.5), (-2.3, 0.9), (2.9, 0.2)].into_iter().enumerate() {
        commands.spawn((Stands(region), Mesh3d(meshes.add(mesh_of(&pots(salt + i as i32)))), ink(), Transform::from_translation(ground(x, z))));
    }
    commands.spawn((Stands(region), Shines(1.6), Mesh3d(meshes.add(mesh_of(&lamp()))), ink(), Transform::from_translation(ground(1.7, -1.1) + Vec3::Y * 0.08), NotShadowCaster));
    let legs = meshes.add(mesh_of(&porter_legs()));
    for (which, mark) in find.marks.iter().take(2).enumerate() {
        // Their packs against the cart, peering out behind.
        let yaw = find.yaw + PI + if which == 0 { -0.45 } else { 0.35 };
        let porter = Porter { chest, yaw, at: *mark, which, up: 0.0 };
        let trunk = meshes.add(mesh_of(&porter_trunk(which)));
        let head = meshes.add(mesh_of(&porter_head(which)));
        let arm = meshes.add(mesh_of(&porter_arm(which)));
        commands.spawn((Stands(region), porter, Transform::from_translation(*mark), Visibility::default())).with_children(|on| {
            on.spawn((Mesh3d(legs.clone()), ink(), Transform::default()));
            on.spawn((Trunk, Mesh3d(trunk), ink(), Transform::from_xyz(0.0, HIPS, 0.0))).with_children(|on| {
                on.spawn((Head, Mesh3d(head), ink(), Transform::from_xyz(0.0, 0.49, -0.02)));
                for side in [-1.0, 1.0] {
                    on.spawn((Arm(side), Mesh3d(arm.clone()), ink(), Transform::from_xyz(side * 0.24, 0.43, 0.0)));
                }
            });
        });
    }
}

/// Whether the chest of this cart is still shut in by those around it.
fn held(chests: &Query<(&Lair, &Chest)>, chest: Lair) -> bool {
    chests.iter().find(|(lair, _)| **lair == chest).is_none_or(|(_, chest)| chest.seal.is_some())
}

/// The cart is pulled at until a hero comes, and its wheel still turns.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn struggle(
    mut commands: Commands,
    time: Res<Time>,
    heroes: Query<&Body, With<Player>>,
    chests: Query<(&Lair, &Chest)>,
    mut carts: Query<(&Cart, &mut Transform)>,
    mut wheels: Query<&mut Transform, (With<Wheel>, Without<Cart>)>,
    mut flags: Query<(&Pennant, &mut Transform), (Without<Cart>, Without<Wheel>)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for mut wheel in &mut wheels {
        // It was spinning, and is slow to stop.
        wheel.rotation = Quat::from_rotation_z(t * 0.35);
    }
    for (flag, mut drawn) in &mut flags {
        drawn.rotation = Quat::from_rotation_y((t * 2.3).sin() * 0.3 + (t * 5.1).sin() * 0.08) * flag.0;
    }
    for (cart, mut drawn) in &mut carts {
        let near = heroes.iter().any(|hero| hero.at.distance(drawn.translation) < BUSY);
        // A tug every second and a half.
        let beat = (t + drawn.translation.x).rem_euclid(1.6);
        let pull = if held(&chests, cart.chest) && !near && beat < 0.35 { (beat / 0.35 * PI).sin() } else { 0.0 };
        drawn.rotation = cart.turn * Quat::from_rotation_x(pull * 0.07) * Quat::from_rotation_z(pull * (t * 31.0).sin() * 0.012);
        if pull > 0.9 && (beat - dt) < 0.175 && beat >= 0.175 && heroes.iter().any(|hero| hero.at.distance(drawn.translation) < 70.0) {
            for i in 0..8 {
                *count = (*count + 1) % 100_000;
                let dice = |n: i32| hash(*count, n + i, 29);
                let at = drawn.translation + cart.turn * Vec3::new(dice(1) * 2.4 - 1.2, 0.4 + dice(2), -0.2);
                spark(&mut commands, &chips, &ink, if dice(3) > 0.5 { Mat::Bark } else { Mat::Path }, at, Vec3::new(dice(4) - 0.5, 1.0 + dice(5) * 1.5, dice(6) - 0.5) * 1.6, 9.0, 0.7, 0.06);
            }
        }
    }
}

/// Huddled and shaking behind the cart, then up on their feet with their eyes on whoever helped.
#[allow(clippy::type_complexity)]
fn porters(
    time: Res<Time>,
    heroes: Query<&Body, With<Player>>,
    chests: Query<(&Lair, &Chest)>,
    mut porters: Query<(&mut Porter, &mut Transform, &Children)>,
    mut trunks: Query<(&mut Transform, &Children), (With<Trunk>, Without<Porter>)>,
    mut heads: Query<&mut Transform, (With<Head>, Without<Porter>, Without<Trunk>)>,
    mut arms: Query<(&Arm, &mut Transform), (Without<Porter>, Without<Trunk>, Without<Head>)>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (mut porter, mut drawn, parts) in &mut porters {
        let free = !held(&chests, porter.chest);
        porter.up += ((free as i32 as f32) - porter.up) * (1.0 - (-3.0 * dt).exp());
        let (up, down) = (porter.up, 1.0 - porter.up);
        let shake = (t * 27.0 + porter.which as f32 * 2.0).sin() * 0.012 * down * (0.5 + 0.5 * (t * 2.3 + porter.which as f32).sin());
        let closest = heroes.iter().map(|hero| hero.at).min_by(|a, b| a.distance(porter.at).total_cmp(&b.distance(porter.at)));
        let towards = closest.map(|at| (at - porter.at).xz()).filter(|way| way.length() < 40.0).map_or(porter.yaw, |way| (-way.x).atan2(-way.y));
        let yaw = if free { towards } else { porter.yaw };
        drawn.translation = porter.at + Vec3::new(shake, -0.23 * down, 0.0);
        drawn.rotation = drawn.rotation.slerp(Quat::from_rotation_y(yaw), 1.0 - (-4.0 * dt).exp());
        for child in parts.iter() {
            let Ok((mut trunk, limbs)) = trunks.get_mut(child) else { continue };
            // Bent over forwards, then straight.
            trunk.rotation = Quat::from_rotation_x(-0.32 * down + shake * 2.0);
            for limb in limbs.iter() {
                if let Ok(mut head) = heads.get_mut(limb) {
                    // Peeks now and then, while it is bad.
                    let peek = if (t * 0.6 + porter.which as f32 * 1.7).rem_euclid(3.0) < 0.7 { 0.5 } else { 0.0 };
                    head.rotation = Quat::from_rotation_x((-0.2 + peek) * down) * Quat::from_rotation_y((t * 0.7 + porter.which as f32 * 3.0).sin() * 0.25 * up);
                } else if let Ok((arm, mut held)) = arms.get_mut(limb) {
                    // Over the head, then down the sides.
                    held.rotation = Quat::from_rotation_z(arm.0 * (0.12 * up + 0.55 * down)) * Quat::from_rotation_x(2.5 * down);
                }
            }
        }
    }
}
