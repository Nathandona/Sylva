//! The root of the heart-tree that keeps the weapon left behind. It opens like a hand, and the
//! weapon floats above it.

use crate::journey::Bound;
use crate::{
    camera::Orbit,
    effects::{Chips, ring, shades, spark},
    hero::ramp,
    hollow::{one, piece},
    letters,
    look::Ink,
    magic::Shines,
    meshing::mesh_of,
    settings::{Do, Labels, Settings},
    wanderer::shown,
    words,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    trials::may_be_tried,
    fight::Vitals,
    risk::{Flasks, HELP_REACH},
    Body, Place, Player, SimSystems,
    arms::{Arms, Gear, Weapon},
    finds::{Lantern, Seal},
    loot::{CHEST_REACH, Chest, Fallen, Near, REST_REACH, in_reach},
    region::Regions,
};
use sylva_worldgen::{Assembly, Mat, Part, RegionId, VoxelModel, noise::hash};

pub struct RestPlugin;

impl Plugin for RestPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, grow).add_systems(Update, (take_root, show, swapped, hint).after(SimSystems));
    }
}

const PRONGS: usize = 5;

/// Five fingers of root around a bed of light. The one nearest the path is short, to let a hand in.
fn root() -> Mesh {
    let size = [46, 26, 46];
    let middle = Vec2::splat(22.5);
    mesh_of(&one(piece(size, [23.0, 3.0, 23.0], Quat::IDENTITY, |p| {
        let flat = Vec2::new(p.x as f32, p.z as f32) - middle;
        let y = p.y as f32 - 3.0;
        for k in 0..PRONGS {
            let tall = if k == 0 { 9.0 } else { 15.0 + hash(k as i32, 1, 3) * 7.0 };
            let t = (y / tall).max(0.0);
            if t > 1.0 {
                continue;
            }
            // Comes in from far along the ground, swells, then closes at the top.
            let along = 6.5 + (t * 2.6).sin() * 3.0 + (1.0 - t).powi(6) * 9.0 - t * t * 1.5;
            let turn = TAU * k as f32 / PRONGS as f32 + TAU / 4.0 + (t * 3.0 + k as f32).sin() * 0.16;
            let thick = 2.5 * (1.0 - t * 0.75) + 0.3;
            let off = flat - Vec2::from_angle(turn) * along;
            if off.length() < thick {
                return Some(match hash(p.x + p.z * 3, p.y / 4, k as i32) {
                    _ if t > 0.84 => Mat::Sprout,
                    v if off.dot(flat) > 0.0 && t < 0.5 && v > 0.45 => Mat::Moss,
                    v if v > 0.7 => Mat::Earth,
                    v if v < 0.2 => Mat::BarkDark,
                    _ => Mat::Bark,
                });
            }
            // The end of it that runs over the ground.
            let way = Vec2::from_angle(turn);
            let (far, across) = (flat.dot(way), flat.perp_dot(way) + (far_wave(flat, k)));
            if y < 2.0 && (9.0..22.0).contains(&far) && Vec2::new(across, y).length() < (23.0 - far) * 0.2 + 0.4 {
                return Some(if hash(p.x / 3, p.z / 3, 8) > 0.5 { Mat::Moss } else { Mat::Bark });
            }
        }
        let r = flat.length() + hash(p.x, p.z, 5) * 1.2;
        match () {
            _ if y < 1.0 && r < 4.0 => Some(Mat::Glow),
            _ if y < 1.0 && r < 8.5 => Some(Mat::MossDark),
            _ => None,
        }
    })))
}

fn far_wave(flat: Vec2, k: usize) -> f32 {
    (flat.length() * 0.45 + k as f32 * 2.0).sin() * 0.9
}

/// The key to press, on a round cap as wide as its name, and a strip of lacquer beside it that says
/// what for.
fn key(label: &str, verb: &str, color: Mat) -> Mesh {
    const VOXEL: f32 = 0.02;
    let long = letters::width(label);
    let (wide, high) = (long.max(7) + 10, 17);
    let slice = VoxelModel::from_fn(IVec3::new(wide, high, 2), |p| {
        // Round ends.
        let x = (p.x - p.x.clamp(8, wide - 9)) as f32;
        let r = Vec2::new(x, (p.y - 8) as f32).length();
        match () {
            _ if r > 8.4 => None,
            _ if r > 7.0 => Some(Mat::Malachite),
            _ => (p.z == 1).then_some(Mat::Silk),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(slice, Vec3::new(wide as f32 / 2.0, 8.5, 1.0), Vec3::ZERO, Quat::IDENTITY, VOXEL));
    let place = Transform::from_xyz(-long as f32 / 2.0 * VOXEL, -3.5 * VOXEL, VOXEL).with_scale(Vec3::splat(VOXEL)).compute_affine();
    for mut part in letters::line(label, Mat::Ink).parts {
        part.transform = place * part.transform;
        out.push(part);
    }
    let plank = VoxelModel::from_fn(IVec3::new(letters::width(verb) + 14, 13, 2), |p| {
        let last = letters::width(verb) + 13;
        let rim = p.y == 0 || p.y == 12 || p.x == last;
        let corner = p.x == last && (p.y == 0 || p.y == 12);
        (!corner).then_some(if rim { color } else { Mat::Lacquer }).filter(|_| rim || p.z == 0)
    });
    // It starts behind the slice.
    let start = wide as f32 / 2.0 - 3.0;
    out.push(Part::new(plank, Vec3::new(0.0, 6.5, 2.0), Vec3::new(start * VOXEL, 0.0, 0.0), Quat::IDENTITY, VOXEL));
    let place = Transform::from_xyz((start + 8.0) * VOXEL, -3.5 * VOXEL, 0.0).with_scale(Vec3::splat(VOXEL)).compute_affine();
    for mut part in letters::line(verb, Mat::Silk).parts {
        part.transform = place * part.transform;
        out.push(part);
    }
    mesh_of(&out)
}

/// The weapon drawn, and how much of it is there.
#[derive(Component)]
struct Kept(Option<Gear>, f32);

/// What is written on it.
#[derive(Component)]
pub struct Hint(String);

/// Height of the middle of a weapon.
const HELD: f32 = 1.35;

pub fn grow(mut commands: Commands, place: Res<Place>, ink: Res<Ink>) {
    let ink = || MeshMaterial3d(ink.0.clone());
    commands.spawn((Bound, Kept(None, 0.0), Mesh3d::default(), ink(), Transform::from_translation(place.0.home().rest + Vec3::Y * HELD), Shines(0.0)));
    commands.spawn((Bound, Hint(String::new()), Mesh3d::default(), ink(), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
}

/// The root of each heart-tree that is close.
#[derive(Component)]
struct Root(RegionId);

fn take_root(mut commands: Commands, place: Res<Place>, roots: Query<(Entity, &Root)>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, mut shape: Local<Option<Handle<Mesh>>>) {
    if !place.is_changed() {
        return;
    }
    for (entity, _) in roots.iter().filter(|(_, root)| place.0.site(root.0).is_none()) {
        commands.entity(entity).despawn();
    }
    for site in place.0.sites().filter(|site| !roots.iter().any(|(_, root)| root.0 == site.id)) {
        let shape = shape.get_or_insert_with(|| meshes.add(root())).clone();
        commands.spawn((Root(site.id), Mesh3d(shape), MeshMaterial3d(ink.0.clone()), Transform::from_translation(site.rest)));
    }
}

fn own<'a>(me: Player, heroes: &'a Query<(&Player, &Body, &Arms)>) -> Option<(&'a Body, &'a Arms)> {
    heroes.iter().find(|(player, ..)| **player == me).map(|(_, body, arms)| (body, arms))
}

fn show(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut kept: Query<(&mut Kept, &mut Mesh3d, &mut Transform, &mut Shines)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    let Some((body, arms)) = own(me.0, &heroes) else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let near = 1.0 - ramp(REST_REACH, REST_REACH + 2.5, body.at.distance(place.0.around(body.at).rest));
    for (mut kept, mut mesh, mut drawn, mut shines) in &mut kept {
        let waits = arms.other().map(|which| arms.bag[which]);
        // The old one goes before the new one comes.
        let wanted = (kept.0.is_some() && kept.0 == waits) as i32 as f32;
        kept.1 += (wanted - kept.1) * (1.0 - (-14.0 * dt).exp());
        if kept.0 != waits && kept.1 < 0.05 {
            kept.0 = waits;
            if let Some(gear) = waits {
                mesh.0 = meshes.add(mesh_of(&shown(&gear)));
            }
        }
        drawn.translation = place.0.around(body.at).rest + Vec3::Y * (HELD + (t * 1.6).sin() * 0.05 + near * 0.08);
        drawn.rotation = Quat::from_rotation_y(t * 0.6);
        drawn.scale = Vec3::splat(kept.1.max(0.001));
        shines.0 = kept.1 * (2.2 + near * 1.4 + (t * 2.3).sin() * 0.2);
    }
    *wait += dt;
    if *wait > 0.16 && body.at.distance(place.0.around(body.at).rest) < 25.0 {
        *wait = 0.0;
        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 87);
        let around = Vec2::from_angle(dice(1) * TAU) * (0.1 + dice(2) * 0.3);
        let at = place.0.around(body.at).rest + Vec3::new(around.x, 0.15, around.y);
        let mat = if *count % 2 == 0 { Mat::Glow } else { Mat::Sprout };
        spark(&mut commands, &chips, &ink, mat, at, Vec3::Y * (0.5 + dice(3) * 0.6), 0.0, 1.4, 0.035 + dice(4) * 0.02);
    }
}

/// One weapon goes, the other comes: light leaves the root and closes on the hero.
fn swapped(
    me: Res<crate::Me>,
    mut commands: Commands,
    place: Res<Place>,
    heroes: Query<(&Player, &Body, &Arms)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut last: Local<Option<Weapon>>,
) {
    let Some((body, arms)) = own(me.0, &heroes) else { return };
    let changed = last.replace(arms.weapon()).is_some_and(|last| last != arms.weapon());
    if !changed || body.at.distance(place.0.around(body.at).rest) > REST_REACH + 1.0 {
        return;
    }
    let shades = shades(arms.seeds);
    let above = place.0.around(body.at).rest + Vec3::Y * HELD;
    ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], above, Vec3::Y, 18, 4.0, 0.4, 0.34);
    ring(&mut commands, &chips, &ink, &[shades[0], Mat::Flower], body.at + Vec3::Y * 0.2, Vec3::Y, 22, 4.5, 0.45, 0.3);
    for i in 0..46 {
        let dice = |salt: i32| hash(i, salt, 61);
        let high = i as f32 / 46.0;
        let out = Vec2::from_angle(high * TAU * 2.5);
        let from = body.at + Vec3::new(out.x * 0.6, 0.1 + high * 1.7, out.y * 0.6);
        let speed = Vec3::new(-out.y, 0.5 + dice(1), out.x) * 1.5;
        spark(&mut commands, &chips, &ink, [shades[0], Mat::Flower, shades[shades.len() - 1]][i as usize % 3], from, speed, 0.3, 0.45 + dice(2) * 0.5, 0.05 + dice(3) * 0.05);
    }
    orbit.shake = orbit.shake.max(0.25);
}

/// Beside whatever the hero can reach: a chest that is still closed, or the root.
#[allow(clippy::too_many_arguments)]
fn hint(
    me: Res<crate::Me>,
    time: Res<Time>,
    place: Res<Place>,
    orbit: Res<Orbit>,
    settings: Res<Settings>,
    labels: Res<Labels>,
    heroes: Query<(&Player, &Body, &Arms)>,
    regions: Res<Regions>,
    (chests, lanterns): (Query<(Entity, &Chest)>, Query<(Entity, &Lantern)>),
    friends: Query<(&Player, &Body, &Vitals, &Flasks)>,
    fallen: Query<(Entity, &Fallen)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hint: Single<(&mut Hint, &mut Mesh3d, &mut Transform)>,
    camera: Query<&Transform, (With<Camera3d>, Without<Hint>)>,
    mut shown: Local<f32>,
    (mines, shrines): (Query<&sylva_sim::places::mine::Lamps>, Query<&sylva_sim::shrine::Shrine>),
) {
    let Some((body, arms)) = own(me.0, &heroes) else { return };
    let facing = Quat::from_rotation_y(orbit.yaw);
    // Not under the hero's hat, whatever lies at their feet.
    let left = facing * Vec3::X * 0.35;
    let reached = in_reach(body.at, place.0.around(body.at).rest, Some(place.0.around(body.at).heart_tree), chests.iter(), fallen.iter().filter(|(_, gift)| gift.for_player(me.0)), lanterns.iter()).and_then(|near| match near {
        Near::Chest(chest) => chests.get(chest).ok().map(|(_, chest)| {
            let (says, color) = match chest.seal {
                None => ("Open", Mat::Malachite),
                Some(Seal::Guards) => ("Sealed: beat all who keep it", Mat::CinnabarDark),
                Some(Seal::Lanterns) => ("Sealed: light the four gourds together", Mat::CinnabarDark),
                // Never offered: nobody reaches the chest of a beast that stands (`in_reach`).
                Some(Seal::Beast) => ("", Mat::Malachite),
            };
            (chest.at + Vec3::Y * 1.15 - left, says.to_string(), color)
        }),
        Near::Gift(gift) => fallen.get(gift).ok().map(|(_, fallen)| (fallen.at + Vec3::Y * 1.75 - left, words::sign(fallen.gift, arms), words::light(fallen.gift))),
        Near::Lantern(lantern) => lanterns.get(lantern).ok().map(|(_, lantern)| (lantern.at + Vec3::Y * 1.75 - left, "Light".to_string(), Mat::Ochre)),
        // On the right of the weapon, as seen from the camera.
        Near::Root => {
            let says = if arms.other().is_some() { "Rest, weapons" } else { "Rest" };
            Some((place.0.around(body.at).rest + Vec3::Y * 1.5 + facing * Vec3::new(0.75, 0.0, 0.2), says.into(), Mat::Malachite))
        }
        Near::Tree => {
            let says = if regions.may_give(me.0, place.0.around(body.at).id) { "Rest and give a seed" } else if regions.awaits(arms, place.0.around(body.at)).is_some() { "Rest and plant the heart-seed" } else if may_be_tried(&regions, place.0.around(body.at)) { "Rest, trials" } else { "Rest" };
            Some((body.at + Vec3::Y * 1.5 + facing * Vec3::new(0.7, 0.0, 0.2), says.into(), Mat::Sprout))
        }
    });
    let wheel = place.0.around(body.at).great.as_deref().filter(|great| sylva_sim::places::temple::wheel_in_reach(great, body.at).is_some());
    let reached = wheel.map(|_| (body.at + Vec3::Y * 1.5 + facing * Vec3::new(0.7, 0.0, 0.2), "Turn the wheel".to_string(), Mat::Malachite)).or(reached);
    let lamp = mines.iter().any(|lamps| place.0.site(lamps.region).and_then(|site| site.great.as_deref()).is_some_and(|great| sylva_sim::places::mine::lamp_in_reach(great, lamps, body.at).is_some()));
    let reached = lamp.then(|| (body.at + Vec3::Y * 1.5 + facing * Vec3::new(0.7, 0.0, 0.2), "Light".to_string(), Mat::Ochre)).or(reached);
    let post = sylva_sim::places::bridge::post_in_reach(&place.0, &regions, body.at);
    let reached = post.map(|_| (body.at + Vec3::Y * 1.5 + facing * Vec3::new(0.7, 0.0, 0.2), "Let down the bridge".to_string(), Mat::Malachite)).or(reached);
    let asked = shrines.iter().find_map(|shrine| sylva_sim::shrine::asks(shrine, body.at).map(|ask| (shrine, ask)));
    // What lies there to be taken comes first.
    let reached = asked.filter(|_| !fallen.iter().any(|(_, gift)| gift.for_player(me.0) && gift.at.distance(body.at) < CHEST_REACH)).map(|(shrine, ask)| {
        use sylva_sim::shrine::Ask;
        let downed = friends.iter().any(|(player, other, vitals, _)| *player != me.0 && vitals.is_down() && shrine.within(other.at));
        let (says, color) = match ask {
            _ if downed && matches!(ask, Ask::Light(_) | Ask::Open) => ("Sealed: help your friend up first".to_string(), Mat::CinnabarDark),
            Ask::Light(bowl) => (format!("Light: {}", words::curse(sylva_sim::shrine::curses(&place.0, shrine.region)[bowl])), Mat::Ochre),
            Ask::Open => ("Open the chest, and end it".to_string(), Mat::Malachite),
            Ask::Shut => ("Sealed: light a bowl first".to_string(), Mat::CinnabarDark),
            Ask::Asleep => ("Sealed: it sleeps until morning".to_string(), Mat::CinnabarDark),
        };
        (body.at + Vec3::Y * 1.5 + facing * Vec3::new(0.7, 0.0, 0.2), says, color)
    }).or(reached);
    // A friend who is down comes before all the rest.
    let down = friends.iter().find(|(player, other, vitals, _)| **player != me.0 && vitals.is_down() && body.at.distance(other.at) < HELP_REACH);
    let reached = down.map(|(_, other, ..)| (other.at + Vec3::Y * 1.4 - left, "Help up".to_string(), Mat::Sprout)).or(reached);
    let t = time.elapsed_secs();
    let (hint, mesh, drawn) = &mut *hint;
    if let Some((_, verb, color)) = &reached {
        // Nothing to press for what is sealed.
        let label = if verb.starts_with("Sealed") { "!".into() } else { labels.of(settings.key(Do::Reach)) };
        let says = format!("{label} {verb}");
        if hint.0 != says {
            mesh.0 = meshes.add(key(&label, verb, *color));
            hint.0 = says;
        }
    }
    *shown += (reached.is_some() as i32 as f32 - *shown) * (1.0 - (-12.0 * time.delta_secs()).exp());
    let mut near = 1.0;
    if let Some((at, verb, _)) = &reached {
        let mut at = *at + Vec3::Y * (t * 2.0).sin() * 0.03;
        // A temple is all walls: the words of its wheel are drawn near the eye, as large to look
        // at, so that no wall cuts them.
        if let (true, Ok(eye)) = (verb == "Turn the wheel", camera.single()) {
            near = (2.0 / eye.translation.distance(at)).min(1.0);
            at = eye.translation.lerp(at, near);
        }
        drawn.translation = at;
    }
    drawn.rotation = facing;
    drawn.scale = Vec3::splat((*shown * near).max(0.001));
}
