//! The strip at the top of the view: where north is, the heart-trees, friends, and the place where
//! the hero was last beaten. What is behind waits at the ends.

use crate::{
    board::{Carved, Fade, hung, view_of},
    camera::Orbit,
    chart::{Chart, Known, Sign, Spot, drawn, places, trees},
    effects::Chips,
    letters,
    look::HudMaterial,
    menu::Menu,
    meshing::mesh_of,
    notice::Notices,
    seeds::seed_shape,
    settings::Settings,
    words,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use sylva_sim::{
    ending::progress,Body, Place, Player, arms::Seed, region::Regions};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

pub struct CompassPlugin;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CompassSystems;

impl Plugin for CompassPlugin {
    fn build(&self, app: &mut App) {
        // After the camera has turned.
        app.add_systems(PostStartup, spawn).add_systems(PostUpdate, turn.in_set(CompassSystems).before(TransformSystems::Propagate));
    }
}

/// Size in points, and how much of the way around it shows on each side.
const WIDE: f32 = 236.0;
const TALL: i32 = 15;
const SPAN: f32 = 1.35;
/// Heart-trees already reached are shown up to here, in metres.
const REACH: f32 = 950.0;
const SIGNS: usize = 11;
/// Places are shown up to here.
const CLOSE: f32 = 140.0;

#[derive(Component, Default)]
struct Compass {
    fade: Fade,
    ink: Handle<HudMaterial>,
    marks: Vec<Mark>,
    wait: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Sign(Sign),
    Seed(Seed),
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: Vec2,
    shape: Shape,
    /// What to call it when it is looked at.
    name: &'static str,
}

/// A direction cut in the wood, in radians to the right of north, and its size.
#[derive(Component)]
struct Notch(f32);

#[derive(Component)]
struct Pin(usize, Option<Shape>);

/// What is straight ahead, and how far.
#[derive(Component, Default)]
struct Tag {
    says: String,
    shown: f32,
}

#[derive(Component)]
struct Words;

/// A split branch, pale inside.
fn strip() -> Assembly {
    let wide = WIDE as i32;
    let model = VoxelModel::from_fn(IVec3::new(wide, TALL, 3), |p| {
        let end = p.x.min(wide - 1 - p.x);
        let half = (TALL as f32 / 2.0 * (end as f32 / 16.0).min(1.0).sqrt()).ceil();
        let off = (p.y as f32 - (TALL - 1) as f32 / 2.0).abs();
        if off > half {
            return None;
        }
        if off > half - 2.0 + (hash(p.x / 6, p.y, 3) > 0.7) as i32 as f32 * 0.6 || end < 4 {
            return Some(match hash(p.x / 5, p.y / 2, 6) {
                v if v > 0.86 => Mat::MossDark,
                v if v > 0.5 => Mat::Bark,
                _ => Mat::BarkDark,
            });
        }
        (p.z == 0).then_some(Mat::Path)
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(WIDE / 2.0, TALL as f32 / 2.0, 0.0), Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

fn spawn(mut commands: Commands, camera: Single<Entity, With<Camera3d>>, mut huds: ResMut<Assets<HudMaterial>>, mut meshes: ResMut<Assets<Mesh>>, chips: Res<Chips>) {
    let ink = huds.add(HudMaterial::default());
    let drawn = |mesh: Mesh3d| (mesh, MeshMaterial3d(ink.clone()), NotShadowCaster);
    let gone = Transform::from_scale(Vec3::ZERO);
    let strip = Mesh3d(meshes.add(mesh_of(&strip())));
    let names = ["N", "E", "S", "W"].map(|name| Mesh3d(meshes.add(mesh_of(&letters::line(name, Mat::Ink)))));
    commands.spawn((Compass { ink: ink.clone(), ..default() }, gone, Visibility::default(), ChildOf(*camera))).with_children(|compass| {
        compass.spawn((drawn(strip), Transform::default()));
        for (i, name) in names.into_iter().enumerate() {
            compass.spawn((Notch(i as f32 * FRAC_PI_2), drawn(name), gone));
        }
        for i in (0..24).filter(|i| i % 6 != 0) {
            compass.spawn((Notch(i as f32 * TAU / 24.0), drawn(chips.of(if i % 3 == 0 { Mat::BarkDark } else { Mat::Earth })), gone));
        }
        // Where the player looks.
        for (y, high) in [(6.0, 3.0), (-6.0, 3.0)] {
            compass.spawn((drawn(chips.of(Mat::Ink)), Transform::from_xyz(0.0, y, 3.4).with_scale(Vec3::new(1.0, high, 1.0))));
        }
        for i in 0..SIGNS {
            compass.spawn((Pin(i, None), drawn(chips.of(Mat::Path)), gone));
        }
        compass.spawn((Tag::default(), gone, Visibility::default())).with_children(|tag| {
            tag.spawn((drawn(chips.of(Mat::BarkDark)), gone));
            tag.spawn((drawn(chips.of(Mat::Path)), gone));
            tag.spawn((Words, drawn(chips.of(Mat::Path)), gone));
        });
    });
}

/// How far to the right of where one looks, from -PI to PI.
fn aside(yaw: f32, way: Vec2) -> f32 {
    // North is -z, and yaw turns to the left.
    let right = way.x.atan2(-way.y) + yaw;
    (right + PI).rem_euclid(TAU) - PI
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn turn(
    time: Res<Time<Real>>,
    (settings, menu, notices, orbit): (Res<Settings>, Res<Menu>, Res<Notices>, Res<Orbit>),
    (place, regions, chart): (Res<Place>, Res<Regions>, Res<Chart>),
    heroes: Query<(&Player, &Body)>,
    projection: Single<&Projection, With<Camera3d>>,
    mut compass: Single<(&mut Compass, &mut Transform)>,
    mut notches: Query<(&Notch, &mut Transform), Without<Compass>>,
    mut pins: Query<(&mut Pin, &mut Mesh3d, &mut Transform), (Without<Compass>, Without<Notch>)>,
    mut tag: Single<(&mut Tag, &mut Transform, &Children), (Without<Compass>, Without<Notch>, Without<Pin>)>,
    mut words: Single<&mut Mesh3d, (With<Words>, Without<Pin>)>,
    mut slabs: Query<&mut Transform, (Without<Compass>, Without<Notch>, Without<Pin>, Without<Tag>)>,
    mut carved: ResMut<Carved>,
    (mut meshes, mut huds): (ResMut<Assets<Mesh>>, ResMut<Assets<HudMaterial>>),
) {
    let (compass, drawn_at) = &mut *compass;
    let dt = time.delta_secs().min(0.05);
    // Notices hang in the same place.
    compass.fade.go(!menu.is_open() && !notices.up, settings.lively, dt);
    compass.fade.paint(&compass.ink, &mut huds);
    if compass.fade.shown == 0.0 {
        drawn_at.scale = Vec3::ZERO;
        return;
    }
    let Some((_, body)) = heroes.iter().find(|(player, _)| **player == Player(0)) else { return };
    let at = body.at.xz();
    **drawn_at = hung(view_of(&projection), Vec2::new(0.0, 180.0 - 17.0), WIDE + 20.0);
    drawn_at.scale *= compass.fade.size() * Vec3::new(1.0, 1.0, 0.5);

    compass.wait -= dt;
    if compass.wait <= 0.0 {
        compass.wait = 0.25;
        compass.marks = chart.fell.map(|fell| Mark { at: fell.xz(), shape: Shape::Sign(Sign::Fell), name: "You fell here" }).into_iter().collect();
        // Once the first planting has told where it lies, the First Tree is always on it.
        let first = place.0.terrain.first_tree();
        if progress(&regions, first).planted > 0 && !regions.tamed.contains(&first) {
            compass.marks.push(Mark { at: place.0.terrain.heart(first), shape: Shape::Sign(Sign::Tree), name: "The First Tree" });
        }
        let known = trees(&place.0.terrain, &regions, &chart, at, REACH).into_iter().filter(|(id, ..)| *id != first || regions.tamed.contains(&first)).map(|(id, heart, known)| Mark {
            at: heart,
            shape: match known {
                Known::Afar => Shape::Sign(Sign::Afar),
                Known::Reached => Shape::Sign(Sign::Tree),
                Known::Planted(seed) => Shape::Seed(seed),
            },
            name: words::biome(place.0.terrain.biome(id)),
        });
        compass.marks.extend(known.take(SIGNS - 6));
        // A waystone that was read has nothing more to say.
        let read = |spot: &Spot| spot.sign == Sign::Waystone && regions.read.contains(&place.0.terrain.region(spot.at.xz()));
        let near = places(&place.0.terrain, &regions, &chart, at, CLOSE).into_iter().filter(|spot| !read(spot));
        compass.marks.extend(near.take(4).map(|spot| Mark { at: spot.at.xz(), shape: Shape::Sign(spot.sign), name: spot.name() }));
    }
    let friends = heroes.iter().filter(|(player, _)| **player != Player(0)).map(|(_, friend)| Mark { at: friend.at.xz(), shape: Shape::Sign(Sign::Friend), name: "Friend" });
    let marks: Vec<Mark> = friends.chain(compass.marks.iter().copied()).collect();

    let half = WIDE / 2.0 - 14.0;
    for (Notch(way), mut drawn) in &mut notches {
        let off = (way + orbit.yaw + PI).rem_euclid(TAU) - PI;
        let named = way.rem_euclid(FRAC_PI_2).min(FRAC_PI_2 - way.rem_euclid(FRAC_PI_2)) < 0.01;
        // Shrinks into the bark at both ends.
        let size = ((SPAN - off.abs()) / 0.12).clamp(0.0, 1.0);
        let x = off / SPAN * half;
        *drawn = if named {
            Transform::from_xyz(x - 2.0 * size, -3.5 * size, 1.2).with_scale(Vec3::splat(size))
        } else {
            Transform::from_xyz(x, -3.0, 1.2).with_scale(Vec3::new(1.0, 3.0, 1.0) * size)
        };
    }
    // Close to what the player looks at, and the closest to that.
    let mut ahead: Option<(f32, &Mark)> = None;
    for (mut pin, mut mesh, mut drawn) in &mut pins {
        let Some(mark) = marks.get(pin.0) else {
            drawn.scale = Vec3::ZERO;
            continue;
        };
        if pin.1 != Some(mark.shape) {
            pin.1 = Some(mark.shape);
            mesh.0 = match mark.shape {
                Shape::Sign(sign) => carved.cut(format!("sign {sign:?}"), &mut meshes, || self::drawn(sign)),
                Shape::Seed(seed) => carved.cut(format!("seed {seed:?}"), &mut meshes, || seed_shape(seed, 1.0)),
            };
        }
        let off = aside(orbit.yaw, mark.at - at);
        let gap = mark.at.distance(at);
        if off.abs() < 0.2 && ahead.is_none_or(|(other, _)| off.abs() < other) && gap > 6.0 {
            ahead = Some((off.abs(), mark));
        }
        let behind = off.abs() > SPAN;
        // What is close stands out from what is far.
        let size = (1.25 - gap / 1400.0).clamp(0.75, 1.2) * if behind { 0.7 } else { 1.0 };
        let size = if matches!(mark.shape, Shape::Seed(_)) { size * 0.62 } else { size };
        let x = off.clamp(-SPAN, SPAN) / SPAN * (half + 6.0);
        // The first ones on top.
        *drawn = Transform::from_xyz(x, 0.0, 8.0 - pin.0 as f32 * 0.4).with_scale(Vec3::new(size, size, 0.4));
    }

    let (tag, drawn, parts) = &mut *tag;
    if let Some((_, mark)) = ahead {
        let gap = mark.at.distance(at);
        let far = if gap < 100.0 { (gap / 5.0).round() * 5.0 } else { (gap / 10.0).round() * 10.0 };
        let says = format!("{}, {far:.0} m", mark.name);
        if tag.says != says {
            words.0 = carved.cut(format!("{:?} {says}", Mat::Ink), &mut meshes, || letters::line(&says, Mat::Ink));
            tag.says = says;
        }
    }
    tag.shown = (tag.shown + dt * if ahead.is_some() { 8.0 } else { -6.0 }).clamp(0.0, 1.0);
    **drawn = Transform::from_xyz(0.0, -19.0 + 3.0 * (1.0 - tag.shown), 0.0).with_scale(Vec3::splat(if tag.shown == 0.0 { 0.0 } else { 0.7 + 0.3 * tag.shown }));
    let long = letters::width(&tag.says) as f32;
    let sizes = [
        Transform::from_scale(Vec3::new(long + 13.0, 14.0, 1.0)),
        Transform::from_xyz(0.0, 0.0, 0.6).with_scale(Vec3::new(long + 11.0, 12.0, 1.0)),
        Transform::from_xyz((-long / 2.0).round(), -3.5, 1.8),
    ];
    for (part, place) in parts.iter().zip(sizes) {
        if let Ok(mut slab) = slabs.get_mut(part) {
            *slab = place;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_to_the_right_is_shown_to_the_right() {
        // Looking north, east is a quarter to the right.
        assert!((aside(0.0, Vec2::X) - FRAC_PI_2).abs() < 1e-4);
        // Turned to the left, towards the west: north is now to the right.
        assert!((aside(FRAC_PI_2, Vec2::NEG_Y) - FRAC_PI_2).abs() < 1e-4);
        assert!(aside(FRAC_PI_2, Vec2::NEG_X).abs() < 1e-4);
    }
}
