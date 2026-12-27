//! Getting to the end without playing there: `--try ending` puts a hero who has planted five
//! regions at the way in, `--try gardener` in the arena, and `--capture <folder> ending` draws the
//! First Tree, its last place, the three phases of its keeper and the end. Nothing here is saved.

use crate::{
    camera::Orbit,
    capture::Capture,
    finale::Finale,
    menu::{Menu, Page},
    notice::{Notice, Notices},
    stream::{Stream, Triangles},
};
use bevy::{
    camera::visibility::VisibleEntities,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::{any::TypeId, time::Duration};
use sylva_sim::{
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Knack, Rank, SLOTS_LIMIT, Seed, Weapon},
    fight::Vitals,
    fight::Fighter,
    foe::Foe,
    gardener::{Gardener, Hex, Stroke, Work},
    region::Regions,
    spell::SAP_MOST,
};
use sylva_worldgen::{
    Dweller, RegionId, Site, Terrain,
    first_tree::{ARENA_AT, AVENUE_END, CHAMBERS_AT, WAY_IN, ground_at},
};

/// The five regions, close to the start, and what grows in each. The latest last.
const PLANTED: [((i32, i32), Seed); 5] = [((1, 0), Seed::Frost), ((0, 1), Seed::Ember), ((-1, 0), Seed::Gale), ((1, 1), Seed::Frost), ((0, -1), Seed::Ember)];

/// The first `count` of them, as if the hero had freed and planted each.
pub fn plant(regions: &mut Regions, land: &Terrain, count: usize) {
    for ((x, z), _) in PLANTED {
        regions.forget(RegionId::new(x, z));
    }
    regions.forget(land.first_tree());
    regions.tamed.remove(&land.first_tree());
    for ((x, z), seed) in PLANTED.into_iter().take(count) {
        let id = RegionId::new(x, z);
        regions.plant(id, seed);
        regions.reached.insert(id);
        regions.tamed.insert(id);
    }
}

/// A rare staff with three seeds in it, rare daggers, every seed, and health for a long fight.
pub fn arm(arms: &mut Arms, vitals: &mut Vitals) {
    let rare = |kind, knack| Gear { kind, rank: Rank::Rare, power: 16, slots: SLOTS_LIMIT, knack: Some(knack), temper: None };
    arms.gear = rare(Weapon::Staff, Knack::Spring);
    arms.bag = vec![rare(Weapon::Daggers, Knack::Breath)];
    for seed in Seed::ALL {
        if !arms.found.has(seed) {
            arms.found.toggle(seed);
        }
        if arms.seeds.has(seed) {
            arms.seeds.toggle(seed);
        }
    }
    [Seed::Frost, Seed::Ember, Seed::Gale].into_iter().for_each(|seed| arms.plant(seed));
    (vitals.health_most, vitals.health, vitals.sap) = (160.0, 160.0, SAP_MOST);
}

/// Stands so far out along the way in, looking at the tree.
fn stand(land: &Terrain, out: f32, aside: f32) -> (Body, f32) {
    let last = land.last();
    let at = last.at(out, aside);
    let yaw = last.axis.x.atan2(last.axis.y);
    let mut body = Body::new(Vec3::new(at.x, land.surface(at.x, at.y), at.y));
    body.yaw = yaw;
    (body, yaw)
}

/// What `--try ending` and `--try gardener` do once the hero is there.
pub fn try_out(arena: bool) -> impl Fn(ResMut<Regions>, Res<Place>, ResMut<Orbit>, Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    move |mut regions, place, mut orbit, mut heroes| {
        let land = place.0.terrain;
        plant(&mut regions, &land, PLANTED.len());
        for (mut body, mut arms, mut vitals) in &mut heroes {
            arm(&mut arms, &mut vitals);
            let yaw;
            (*body, yaw) = stand(&land, if arena { ARENA_AT + 13.0 } else { WAY_IN + 2.0 }, 0.0);
            vitals.return_to(Site::new(land, land.first_tree()).spawn);
            orbit.yaw = yaw;
        }
    }
}

/// One picture: where the hero stands and looks, how many regions are planted, and what else.
struct Shot {
    name: &'static str,
    /// Metres out along the way in, and aside.
    at: (f32, f32),
    /// Turned from the tree, and tipped, and how far behind.
    view: (f32, f32, f32),
    planted: usize,
    /// Ticks before the picture.
    wait: u32,
    what: What,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Look,
    /// The Gardener, taken to this phase.
    Phase(usize),
    /// One of its strokes, so many seconds after it was told.
    Blow(Work, f32),
    /// Its balance broken.
    Kneels,
    /// Beaten, so many seconds ago.
    Beaten(f32),
    /// The end, so long after it began.
    End(f32),
    Grow,
    Map,
    Told,
}

const fn shot(name: &'static str, at: (f32, f32), view: (f32, f32, f32), planted: usize, wait: u32, what: What) -> Shot {
    Shot { name, at, view, planted, wait, what }
}

#[rustfmt::skip]
const SHOTS: &[Shot] = &[
    shot("e1-tree-far", (520.0, 0.0), (0.0, 0.04, 6.0), 1, 90, What::Look),
    shot("e2-tree-road", (AVENUE_END + 25.0, 6.0), (0.0, 0.2, 7.0), 1, 60, What::Look),
    shot("e2-avenue", (AVENUE_END - 5.0, 0.0), (0.0, -0.1, 8.0), 0, 60, What::Look),
    shot("e3-way-shut", (WAY_IN + 3.0, 0.0), (0.0, -0.08, 8.0), 0, 45, What::Look),
    shot("e4-way-three", (WAY_IN + 2.0, 0.0), (0.0, -0.12, 7.0), 3, 45, What::Look),
    shot("e5-way-open", (WAY_IN + 2.0, 0.0), (0.0, -0.12, 7.0), 5, 45, What::Look),
    shot("e6-chamber", (CHAMBERS_AT[0] + 8.0, 0.0), (0.0, -0.32, 8.0), 5, 45, What::Look),
    shot("e7-chamber-last", (CHAMBERS_AT[2] + 9.0, 0.0), (0.0, -0.3, 8.0), 5, 45, What::Look),
    shot("g1-arena", (ARENA_AT + 24.0, 0.0), (0.0, -0.3, 10.0), 5, 60, What::Look),
    shot("g2-name", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 150, What::Phase(0)),
    shot("g2-colossus", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 330, What::Phase(0)),
    shot("g2-side", (ARENA_AT + 11.0, 4.0), (0.95, -0.14, 10.0), 5, 330, What::Phase(0)),
    shot("g3-shear", (ARENA_AT + 8.0, 0.0), (0.0, -0.36, 10.0), 5, 320, What::Blow(Work::Shear, 0.95)),
    shot("g3-snap", (ARENA_AT + 8.0, 0.0), (0.0, -0.4, 10.0), 5, 320, What::Blow(Work::Snap, 1.0)),
    shot("g3-stab", (ARENA_AT + 8.0, 0.0), (0.3, -0.3, 10.0), 5, 320, What::Blow(Work::Stab, 1.45)),
    shot("g3-stuck", (ARENA_AT + 8.0, 0.0), (0.4, -0.3, 10.0), 5, 340, What::Blow(Work::Stab, 2.4)),
    shot("g3-flare", (ARENA_AT + 6.0, 0.0), (0.0, -0.4, 10.0), 5, 320, What::Blow(Work::Flare, 0.85)),
    shot("g3-stamp", (ARENA_AT + 10.0, 0.0), (0.0, -0.36, 10.0), 5, 320, What::Blow(Work::Stamp, 1.4)),
    shot("g3-rake", (ARENA_AT + 10.0, 0.0), (0.0, -0.42, 11.0), 5, 320, What::Blow(Work::Rake, 1.35)),
    shot("g3-grab", (ARENA_AT + 13.0, 0.0), (0.35, -0.36, 10.0), 5, 320, What::Blow(Work::Grab, 1.2)),
    shot("g3-topiary", (ARENA_AT + 12.0, 0.0), (0.25, -0.3, 10.0), 5, 320, What::Blow(Work::Topiary, 1.35)),
    shot("g3-lamp", (ARENA_AT + 9.0, 0.0), (0.0, -0.4, 11.0), 5, 320, What::Blow(Work::Lamp, 1.15)),
    shot("g4-phase2", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 620, What::Phase(1)),
    shot("g5-phase3", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 680, What::Phase(2)),
    shot("g6-maskdown", (ARENA_AT + 9.0, 1.5), (0.35, -0.3, 8.0), 5, 420, What::Kneels),
    shot("g7-death", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 900, What::Beaten(3.9)),
    shot("g8-tree", (ARENA_AT + 11.0, 0.0), (0.0, -0.12, 9.0), 5, 1100, What::Beaten(9.0)),
    shot("e12-grow", (15.0, 0.0), (0.0, -0.1, 6.0), 5, 30, What::Grow),
    shot("e13-end-tree", (16.0, 0.0), (0.0, 0.0, 6.0), 5, 40, What::End(3.0)),
    shot("e14-end-rise", (16.0, 0.0), (0.0, 0.0, 6.0), 5, 90, What::End(12.0)),
    shot("e15-end-lands", (16.0, 0.0), (0.0, 0.0, 6.0), 5, 150, What::End(22.0)),
    shot("e16-end-name", (16.0, 0.0), (0.0, 0.0, 6.0), 5, 90, What::End(31.0)),
    shot("e17-map", (WAY_IN + 300.0, 0.0), (0.0, -0.1, 6.0), 1, 90, What::Map),
    shot("e18-root", (WAY_IN + 2.0, 0.0), (0.0, -0.1, 6.0), 2, 60, What::Told),
];

#[derive(Resource)]
struct Album {
    only: Vec<String>,
    next: usize,
    frame: u32,
    /// Frames timed, and when the first of them was.
    since: f64,
}

pub fn install(app: &mut App, only: Vec<String>) {
    app.insert_resource(Album { only, next: 0, frame: 0, since: 0.0 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)))
        .add_systems(Update, take.after(crate::camera::command_hero));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take(
    mut commands: Commands,
    capture: Res<Capture>,
    mut album: ResMut<Album>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(&mut Body, &mut Intent, &mut Vitals, &mut Arms), With<Player>>,
    (mut menu, mut notices, mut regions): (ResMut<Menu>, ResMut<Notices>, ResMut<Regions>),
    (place, stream, time): (Res<Place>, Res<Stream>, Res<Time<Real>>),
    mut keepers: Query<(Entity, &Body, &mut Fighter, &mut Vitals, &mut Gardener), Without<Player>>,
    told: Query<Entity, Or<(With<Stroke>, With<Hex>)>>,
    foes: Query<(Entity, &Foe), Without<Player>>,
    finale: Option<ResMut<Finale>>,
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
    let (body, intent, vitals, arms) = &mut *hero;
    **intent = Intent::default();
    // No word of what the picture's own setting brings about.
    if !matches!(shot.what, What::Told) {
        notices.waiting.clear();
    }
    if frame == 0 {
        plant(&mut regions, &land, shot.planted);
        arm(arms, vitals);
        let yaw;
        (**body, yaw) = stand(&land, shot.at.0, shot.at.1);
        if shot.name == "e1-tree-far" {
            // From the highest ground on the way that is about this far.
            let last = land.last();
            let way = land.way_to(land.first_tree(), 2.0);
            let spot = way.into_iter().filter(|p| (shot.at.0 - 90.0..shot.at.0 + 90.0).contains(&p.distance(last.tree))).max_by(|a, b| land.surface(a.x, a.y).total_cmp(&land.surface(b.x, b.y)));
            if let Some(p) = spot {
                body.at = Vec3::new(p.x, land.surface(p.x, p.y), p.y);
                body.before = body.at;
                let towards = last.tree - p;
                body.yaw = (-towards.x).atan2(-towards.y);
            }
        }
        let yaw = if shot.name == "e1-tree-far" { body.yaw } else { yaw };
        *orbit = Orbit { yaw: yaw + shot.view.0, pitch: shot.view.1, distance: shot.view.2, ..default() };
        vitals.return_to(Site::new(land, land.first_tree()).spawn);
        menu.page = None;
        notices.waiting.clear();
        commands.remove_resource::<Finale>();
        // Each begins with nobody left from the one before.
        foes.iter().filter(|(_, foe)| foe.0 == Dweller::Gardener || matches!(shot.what, What::Look)).for_each(|(foe, _)| commands.entity(foe).despawn());
    }
    // Nothing is judged before all of it stands.
    if frame == 5 && !stream.is_ready() {
        album.frame = 5;
        return;
    }
    // The hero is never hurt in a picture.
    vitals.health = vitals.health_most;
    match shot.what {
        What::Phase(_) | What::Blow(..) | What::Kneels | What::Beaten(_) => {
            let settle = shot.wait;
            let phase = match shot.what {
                What::Phase(phase) => phase,
                What::Beaten(_) => 2,
                _ => 0,
            };
            for (me, own_body, mut fighter, mut own, mut keeper) in &mut keepers {
                keeper.hush(100.0);
                if keeper.phase < phase && keeper.pause == 0.0 {
                    own.health = own.floor;
                }
                match shot.what {
                    What::Blow(work, after) if frame + (after * 60.0) as u32 == settle => {
                        told.iter().for_each(|entity| commands.entity(entity).despawn());
                        let from = own_body.at;
                        let way = (body.at.xz() - from.xz()).normalize_or(Vec2::Y);
                        let at = match work {
                            Work::Shear | Work::Flare | Work::Stamp | Work::Lamp => from,
                            Work::Topiary => ground_at(&land, from.xz() + way * 3.5),
                            _ => body.at,
                        };
                        commands.spawn(Stroke::new(work, me, from, at, way));
                    }
                    What::Kneels if frame + 90 == settle => fighter.balance.add(100.0),
                    What::Beaten(after) if frame + (after * 60.0) as u32 == settle => own.health = 0.0,
                    _ => {}
                }
            }
        }
        What::End(t) => match finale {
            Some(mut finale) if frame > 5 => finale.0 = t,
            _ => commands.insert_resource(Finale(t)),
        },
        What::Grow if frame == 6 => {
            arms.hearts = 1;
            regions.tamed.insert(land.first_tree());
            (menu.page, menu.focus, menu.sure) = (Some(Page::Grow), 3, Some(Seed::Frost));
            menu.last = true;
        }
        What::Map if frame == 6 => menu.page = Some(Page::Map),
        What::Told if frame == 6 => notices.waiting = [Notice::Root(2, 2, "north-west")].into(),
        _ => {}
    }
    let settle = if album.next == 0 { shot.wait.max(240) } else { shot.wait };
    // Frames are timed over the last half second before the picture.
    if frame + 30 == settle {
        album.since = time.elapsed_secs_f64();
    }
    if frame == settle {
        let triangles = |(mesh, known): (&Mesh3d, Option<&Triangles>)| known.map_or_else(|| shapes.get(&mesh.0).and_then(|mesh| mesh.try_indices().ok()).map_or(0, |i| i.len() / 3), |known| known.0);
        let drawn = seen.get(TypeId::of::<Mesh3d>());
        println!(
            "{}: {} objects in view, {} thousand triangles, {:.1} ms per frame",
            shot.name,
            drawn.len(),
            meshes.iter_many(drawn).flatten().map(triangles).sum::<usize>() / 1000,
            (time.elapsed_secs_f64() - album.since) / 30.0 * 1000.0,
        );
        let path = capture.folder.join(format!("{}.png", shot.name));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    } else if frame == settle + 10 {
        album.next += 1;
        album.frame = 0;
    }
}
