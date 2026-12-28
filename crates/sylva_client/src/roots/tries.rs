//! Getting to the Roots without playing to the end: `--try roots` puts a hero who has beaten the
//! Gardener at the way down, and `--capture <folder> roots [shot...]` draws it, its board, every
//! shape of room, the gifts and the end of a run. Nothing here is saved.

use crate::{
    camera::Orbit,
    capture::Capture,
    endtry::{arm, plant},
    menu::{Menu, Page},
    notice::Notices,
    roots::Last,
    stream::{Stream, Triangles},
};
use bevy::{
    camera::visibility::VisibleEntities,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::{
    any::TypeId,
    time::{Duration, Instant},
};
use sylva_sim::{
    Body, Intent, Place, Player,
    arms::Arms,
    fight::Vitals,
    region::Regions,
    roots::{Boon, CHOOSE, Deep, Delve, Delver, Ended, Row, Run, Stage, mouth_of},
};
use sylva_worldgen::{Terrain, roots::Shape};

/// A hero at the way down of a world whose Gardener is beaten.
fn open_the_way(regions: &mut Regions, land: &Terrain) {
    plant(regions, land, 5);
    regions.tamed.insert(land.first_tree());
}

/// Stands so far before the way down, looking at it.
fn stand(land: &Terrain, back: f32) -> (Body, f32) {
    let axis = land.last().axis;
    let at = mouth_of(land).xz() + axis * back;
    let mut body = Body::new(Vec3::new(at.x, land.surface(at.x, at.y), at.y));
    body.yaw = axis.x.atan2(axis.y);
    let yaw = body.yaw;
    (body, yaw)
}

/// What `--try roots` does once the hero is there.
pub fn try_out(mut regions: ResMut<Regions>, place: Res<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    let land = place.0.terrain;
    open_the_way(&mut regions, &land);
    for (mut body, mut arms, mut vitals) in &mut heroes {
        arm(&mut arms, &mut vitals);
        let yaw;
        (*body, yaw) = stand(&land, 4.0);
        vitals.return_to(body.at);
        orbit.yaw = yaw;
    }
}

/// The first number whose room at this depth has this shape.
fn number_of(shape: Shape, depth: u32) -> u32 {
    (1..10_000).find(|number| Shape::of(*number, depth) == shape).unwrap_or(1)
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// The way down, from outside.
    Mouth,
    /// Its board.
    Enter,
    Room(Shape, u32),
    /// The three gifts after the room of this depth.
    Gifts(u32),
    End,
}

struct Shot {
    name: &'static str,
    what: What,
    /// Turned, tipped and how far behind.
    view: (f32, f32, f32),
}

const fn shot(name: &'static str, what: What, view: (f32, f32, f32)) -> Shot {
    Shot { name, what, view }
}

#[rustfmt::skip]
const SHOTS: &[Shot] = &[
    shot("r-mouth", What::Mouth, (0.35, -0.3, 9.0)),
    shot("r-enter", What::Enter, (0.0, -0.34, 9.0)),
    shot("r-nest", What::Room(Shape::Nest, 2), (0.0, -0.32, 8.0)),
    shot("r-nest-high", What::Room(Shape::Nest, 2), (0.0, -0.9, 30.0)),
    shot("r-flood", What::Room(Shape::Flood, 2), (0.0, -0.32, 8.0)),
    shot("r-flood-high", What::Room(Shape::Flood, 2), (0.0, -0.9, 30.0)),
    shot("r-shaft", What::Room(Shape::Shaft, 3), (0.0, -0.1, 8.0)),
    shot("r-shaft-high", What::Room(Shape::Shaft, 3), (0.0, -0.9, 30.0)),
    shot("r-bridge", What::Room(Shape::Bridge, 3), (0.0, -0.3, 8.0)),
    shot("r-bridge-high", What::Room(Shape::Bridge, 3), (0.0, -0.9, 34.0)),
    shot("r-hollow", What::Room(Shape::Hollow, 3), (0.0, -0.25, 8.0)),
    shot("r-hollow-high", What::Room(Shape::Hollow, 3), (0.0, -0.9, 34.0)),
    shot("r-hall", What::Room(Shape::Hall, 5), (0.0, -0.25, 9.0)),
    shot("r-hall-high", What::Room(Shape::Hall, 5), (0.0, -0.9, 30.0)),
    shot("r-deep", What::Room(Shape::Nest, 18), (0.0, -0.32, 9.0)),
    shot("r-gifts", What::Gifts(3), (0.0, -0.3, 8.0)),
    shot("r-gifts-leave", What::Gifts(10), (0.0, -0.3, 8.0)),
    shot("r-end", What::End, (0.0, -0.2, 6.0)),
];

/// Frames before a picture, and more for the first one, which waits for shaders.
const WAIT: u32 = 150;
const FIRST: u32 = 300;

#[derive(Resource)]
struct Album {
    only: Vec<String>,
    next: usize,
    frame: u32,
    /// When the frames that are timed began. The game's clock is stepped by hand here.
    since: Instant,
}

pub fn install(app: &mut App, only: Vec<String>) {
    app.insert_resource(Album { only, next: 0, frame: 0, since: Instant::now() })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)))
        .add_systems(Update, take.after(crate::camera::command_hero));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take(
    mut commands: Commands,
    capture: Res<Capture>,
    mut album: ResMut<Album>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(Entity, &mut Body, &mut Intent, &mut Vitals, &mut Arms, Option<&mut Delver>), With<Player>>,
    (mut menu, mut notices, mut regions, mut delve, mut last): (ResMut<Menu>, ResMut<Notices>, ResMut<Regions>, ResMut<Delve>, ResMut<Last>),
    (place, stream): (Res<Place>, Res<Stream>),
    deep: Query<Entity, With<Deep>>,
    seen: Single<&VisibleEntities>,
    meshes: Query<(&Mesh3d, Option<&Triangles>)>,
    shapes: Res<Assets<Mesh>>,
    mut exit: MessageWriter<AppExit>,
) {
    let shots: Vec<&Shot> = SHOTS.iter().filter(|shot| album.only.is_empty() || album.only.iter().any(|name| shot.name == name)).collect();
    let frame = album.frame;
    album.frame += 1;
    let Some(shot) = shots.get(album.next) else {
        if frame == 20 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let land = place.0.terrain;
    let (who, body, intent, vitals, arms, delver) = &mut *hero;
    **intent = Intent::default();
    notices.waiting.clear();
    if frame == 0 {
        open_the_way(&mut regions, &land);
        arm(arms, vitals);
        // Nothing of the picture before.
        delve.run = None;
        last.0 = None;
        menu.page = None;
        deep.iter().for_each(|entity| commands.entity(entity).despawn());
        commands.entity(*who).remove::<Delver>();
    }
    if frame == 2 {
        let (stood, yaw) = stand(&land, if matches!(shot.what, What::Mouth | What::Enter | What::End) { 7.0 } else { 3.5 });
        **body = stood;
        vitals.return_to(stood.at);
        let depth = match shot.what {
            What::Room(shape, depth) => Some((number_of(shape, depth), depth)),
            What::Gifts(depth) => Some((7, depth)),
            _ => None,
        };
        delve.run = depth.map(|(number, depth)| Run::before(number, depth, vec![0]));
        // Down in a room one looks along it.
        let yaw = if depth.is_some() { 0.0 } else { yaw };
        *orbit = Orbit { yaw: yaw + shot.view.0, pitch: shot.view.1, distance: shot.view.2, ..default() };
    }
    let settle = if album.next == 0 { FIRST } else { WAIT };
    match shot.what {
        What::Enter if frame == 30 => {
            menu.number = 482_113;
            menu.go(Some(Page::Roots));
            menu.focus = 2;
        }
        // Once the hero has been put together: an open board stops a lone game.
        What::Gifts(_) if frame == 120 => {
            if let (Some(run), Some(delver)) = (delve.run.as_mut(), delver.as_mut()) {
                run.stage = Stage::Choose(CHOOSE);
                delver.offer = Some([Boon::Forked, Boon::Afterimage, Boon::Sapstorm]);
                for boon in [Boon::Edge, Boon::Edge, Boon::Kindling, Boon::Swift] {
                    delver.take(boon);
                    delver.offer = Some([Boon::Forked, Boon::Afterimage, Boon::Sapstorm]);
                }
            }
        }
        What::End if frame == 30 => {
            let row = |seat, kills, dealt, helped, falls, found| Some(Row { seat, kills, dealt, helped, falls, found });
            last.0 = Some(Ended { who: *who, number: 482_113, depth: 13, seconds: 1534.0, lost: true, rows: [row(0, 41, 9214, 2, 1, 2), row(1, 33, 7650, 0, 2, 2), row(2, 28, 11020, 1, 0, 2), row(3, 19, 4380, 4, 3, 2)] });
        }
        _ => {}
    }
    // The hero is never hurt in a picture.
    (vitals.health, vitals.down) = (vitals.health_most, 0.0);
    // Nothing is judged before all of the land stands.
    if frame == 5 && matches!(shot.what, What::Mouth | What::Enter) && !stream.is_ready() {
        album.frame = 5;
        return;
    }
    // Frames are timed over the last half second before the picture.
    if frame + 30 == settle {
        album.since = Instant::now();
    }
    if frame == settle {
        let triangles = |(mesh, known): (&Mesh3d, Option<&Triangles>)| known.map_or_else(|| shapes.get(&mesh.0).and_then(|mesh| mesh.try_indices().ok()).map_or(0, |i| i.len() / 3), |known| known.0);
        let drawn = seen.get(TypeId::of::<Mesh3d>());
        println!(
            "{}: {} objects in view, {} thousand triangles, {:.1} ms per frame",
            shot.name,
            drawn.len(),
            meshes.iter_many(drawn).flatten().map(triangles).sum::<usize>() / 1000,
            album.since.elapsed().as_secs_f64() / 30.0 * 1000.0,
        );
        let path = capture.folder.join(format!("{}.png", shot.name));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    } else if frame == settle + 10 {
        album.next += 1;
        album.frame = 0;
    }
}
