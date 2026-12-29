//! Keeps the endless world alive around heroes: the ground they may touch, the enemies and chests
//! close to them, and the heart-trees they have reached.

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Attack, Seeds},
    fight::{ARRIVAL, Fighter, Side, Struck, Vitals},
    finds::{Slain, seal},
    foe::{Brain, Mood, foe, strengthen},
    loot::{Chest, Luck, SETTLED, fill},
    movement::heading,
    region::Regions,
    risk::Beaten,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{FindKind, HOME, RegionId, World, terrain::CLOUD_LEVEL};
use sylva_worldgen::site::{HIGH_CHEST, SIGHT_CHEST};

/// Enemies are there this close to a hero, and gone this far from all of them.
const WAKES: f32 = 88.0;
const LEAVES: f32 = 118.0;
/// How close to a heart-tree one has to come to be able to return there.
pub const GLADE: f32 = 15.0;

/// Which enemy of its region this is, or which chest.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lair {
    pub region: RegionId,
    pub which: usize,
}

/// A hero came to a heart-tree for the first time.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Reached {
    pub by: Entity,
    pub region: RegionId,
}

/// Runs first, so that everyone has ground under their feet.
pub fn follow(mut place: ResMut<Place>, bodies: Query<&Body>) {
    let points: Vec<Vec2> = bodies.iter().map(|body| body.at.xz()).collect();
    if place.0.lacks(&points) {
        place.0.follow(&points);
    }
}

/// Nobody comes by themselves while this is there, to look at a scene undisturbed.
#[derive(Resource)]
pub struct Quiet;

pub fn populate(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut beaten: ResMut<Beaten>,
    heroes: Query<&Body, With<Player>>,
    foes: Query<(Entity, &Lair, &Body, Option<&Brain>, &Vitals, Has<crate::trials::Tried>)>,
    quiet: Option<Res<Quiet>>,
    (slain, regions): (Res<Slain>, Res<Regions>),
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || quiet.is_some() {
        return;
    }
    *wait = 0.4;
    beaten.resting.retain(|_, left| {
        *left -= 0.4;
        *left > 0.0
    });
    let near = |p: Vec2, reach: f32| heroes.iter().any(|hero| hero.at.xz().distance(p) < reach);
    let mut here = Vec::new();
    for (entity, lair, body, brain, vitals, tried) in &foes {
        // The one called for a trial stays for as long as the trial does.
        if !tried && brain.is_none_or(|brain| brain.mood == Mood::Rest) && !near(body.at.xz(), LEAVES) {
            if vitals.is_down() && !beaten.down.contains(lair) {
                beaten.resting.insert(*lair, vitals.returns_in());
            }
            commands.entity(entity).despawn();
        } else {
            here.push(*lair);
        }
    }
    for site in place.0.sites() {
        let far = place.0.terrain.far(site.id);
        for (which, (kind, home)) in site.lairs.iter().enumerate() {
            let lair = Lair { region: site.id, which };
            let won = regions.conquered.contains(&(site.id.x, site.id.y)) && site.great.as_ref().is_some_and(|great| great.garrison.contains(&which));
            if won || !near(home.xz(), WAKES) || here.contains(&lair) || beaten.resting.contains_key(&lair) || beaten.down.contains(&lair) || slain.has(&regions, site, lair) {
                continue;
            }
            // Those around a cart are busy with it, and have their backs to whoever comes.
            let busy = site.finds.iter().find(|find| find.kind == FindKind::Caravan && find.lairs.contains(&which));
            let faces = busy.map_or(site.spawn, |find| find.at);
            let dice = 7919 * (which as u32 + 1) + (site.id.x * 31 + site.id.y * 1009).unsigned_abs();
            let mut foe = commands.spawn((foe(*kind, *home, dice), lair));
            foe.insert(Body { yaw: heading((faces - *home).xz()), ..Body::new(*home) });
            strengthen(&mut foe, *kind, *home, far);
        }
    }
}

/// Chests come with their region.
pub fn furnish(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, mut luck: ResMut<Luck>, heroes: Query<&Arms, With<Player>>, chests: Query<(Entity, &Lair), With<Chest>>) {
    if !place.is_changed() || heroes.is_empty() {
        return;
    }
    for (entity, lair) in &chests {
        if place.0.site(lair.region).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        let high = site.high.iter().map(|chest| (HIGH_CHEST, chest)).chain(site.sight.iter().map(|chest| (SIGHT_CHEST, chest)));
        for (which, (at, yaw)) in site.chests.iter().enumerate().chain(high) {
            let lair = Lair { region: site.id, which };
            if chests.iter().any(|(_, other)| *other == lair) {
                continue;
            }
            let mut chest = Chest::new(*at, *yaw, fill(site, which, place.0.terrain.far(site.id), &mut luck));
            chest.seal = seal(site, which);
            if regions.opened.contains(&lair) {
                chest.was_opened(&heroes);
            }
            commands.spawn((chest, lair));
        }
    }
}

/// Went over the edge, down into the clouds.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fell {
    pub who: Entity,
    pub at: Vec3,
}

/// Health that a fall into the clouds costs a hero. It never kills.
const FALL: f32 = 20.0;
/// How deep in the clouds someone is lost, in metres.
const LOST: f32 = 3.0;

/// The clouds give heroes back to the last firm ground. Enemies do not come back up: whoever threw
/// them down gets what they leave, on the edge.
pub fn fall(place: Res<Place>, mut everyone: Query<(Entity, &mut Body, &mut Vitals, &mut Fighter)>, mut struck: MessageWriter<Struck>, mut news: MessageWriter<Fell>) {
    for (who, mut body, mut vitals, mut fighter) in &mut everyone {
        if vitals.is_down() {
            continue;
        }
        if body.grounded && body.at.y > CLOUD_LEVEL {
            let around = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|way| body.at.xz() + way * 1.1);
            if around.iter().all(|p| (place.0.floor(p.x, p.y, body.at.y) - body.at.y).abs() < 1.3) {
                body.firm = body.at;
            }
        } else if body.at.y < CLOUD_LEVEL - if body.gliding { 0.0 } else { LOST } && place.0.terrain.shape(body.at.x, body.at.z).clouds > 0.55 && place.0.terrain.surface(body.at.x, body.at.z) < CLOUD_LEVEL - LOST {
            news.write(Fell { who, at: body.at });
            let towards = (body.firm - body.at).xz().normalize_or(Vec2::Y);
            // Firm ground may be that of an island, over nothing but clouds.
            let firm = if place.0.floor(body.firm.x, body.firm.z, body.firm.y) > CLOUD_LEVEL { body.firm } else { vitals.returns_to() };
            *body = Body { yaw: body.yaw, ..Body::new(firm) };
            fighter.swing = None;
            if fighter.side == Side::Heroes {
                vitals.health = (vitals.health - FALL).max(1.0);
                vitals.arriving = ARRIVAL;
            } else {
                vitals.health = 0.0;
                struck.write(Struck { by: fighter.hurt_by.unwrap_or(who), victim: who, at: body.at + Vec3::Y, towards, attack: Attack::Push, seeds: Seeds::default(), deadly: true, behind: false });
            }
        }
    }
}

/// Whoever reaches a heart-tree comes back to it after a fall, and can travel there.
pub fn reach(place: Res<Place>, mut regions: ResMut<Regions>, mut heroes: Query<(Entity, &Body, &mut Vitals), With<Player>>, mut news: MessageWriter<Reached>) {
    for (by, body, mut vitals) in &mut heroes {
        let site = place.0.around(body.at);
        if vitals.is_down() || site.heart_tree.xz().distance(body.at.xz()) > GLADE {
            continue;
        }
        if vitals.returns_to() != site.spawn {
            vitals.return_to(site.spawn);
        }
        if !regions.reached.contains(&site.id) {
            regions.reached.insert(site.id);
            news.write(Reached { by, region: site.id });
        }
    }
}

/// A place where walking `way` leads over the edge within a few metres.
pub fn edge(world: &World) -> (Vec3, Vec2) {
    let land = world.terrain;
    let heart = land.heart(RegionId::new(0, -1));
    for i in 0..40_000 {
        let p = heart + Vec2::from_angle(i as f32 * 2.4) * (30.0 + i as f32 * 0.004);
        let way = Vec2::from_angle(i as f32 * 1.7);
        let height = |far: f32| land.surface(p.x + way.x * far, p.y + way.y * far);
        let flat = (0..=16).all(|i| (height(i as f32 * 0.25 - 3.0) - height(0.0)).abs() < 0.4);
        let solid = (-3..=5).any(|i| world.blocked(p + way * i as f32, 1.0));
        if height(0.0) > CLOUD_LEVEL + 2.0 && flat && !solid && (3..7).all(|far| height(far as f32) < 0.0) {
            return (Vec3::new(p.x, height(0.0), p.y), way);
        }
    }
    panic!("no edge");
}

/// Went from one heart-tree to another.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Travelled {
    pub by: Entity,
    pub to: RegionId,
}

/// Whether someone can leave for another heart-tree: from the foot of one, out of a fight.
pub fn may_travel(place: &World, regions: &Regions, body: &Body, vitals: &Vitals) -> bool {
    let site = place.around(body.at);
    regions.reached.contains(&site.id) && site.heart_tree.xz().distance(body.at.xz()) < GLADE && vitals.calm >= SETTLED && !vitals.is_down() && vitals.arriving == 0.0
}

/// Heart-trees that were reached lead to each other.
pub fn travel(mut place: ResMut<Place>, regions: Res<Regions>, mut heroes: Query<(Entity, &mut Body, &mut Intent, &mut Vitals, &mut Fighter), With<Player>>, mut news: MessageWriter<Travelled>) {
    if !heroes.iter().any(|(_, _, intent, ..)| intent.travel.is_some()) { return; }
    let mut points: Vec<_> = heroes.iter().map(|(_, body, ..)| body.at.xz()).collect();
    for (by, mut body, mut intent, mut vitals, mut fighter) in &mut heroes {
        if intent.travel.is_none() {
            continue;
        }
        let Some(to) = intent.travel.take() else { continue };
        if !regions.reached.contains(&to) || place.0.around(body.at).id == to || !may_travel(&place.0, &regions, &body, &vitals) {
            continue;
        }
        // Keep every other hero and earlier arrival on solid ground this tick.
        let heart = place.0.terrain.heart(to);
        points.push(heart);
        place.0.follow(&points);
        let Some(site) = place.0.site(to) else { continue };
        // The first glade starts far from its tree, for now.
        let foot = heart + Vec2::new(1.0, 5.0);
        let at = if to == HOME { Vec3::new(foot.x, place.0.terrain.surface(foot.x, foot.y), foot.y) } else { site.spawn };
        let home = site.spawn;
        *body = Body { yaw: heading(heart - at.xz()), ..Body::new(at) };
        fighter.swing = None;
        vitals.return_to(home);
        vitals.arriving = ARRIVAL;
        news.write(Travelled { by, to });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SimPlugin, arms::{Seed, Weapon}};
    use bevy_app::App;
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::Dweller;

    fn above() -> (App, Entity, Vec3, Vec2) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.follow(&[world.terrain.heart(RegionId::new(0, -1))]);
        let (at, way) = edge(&world);
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        app.update();
        (app, hero, at, way)
    }

    #[test]
    fn a_fall_into_the_clouds_gives_heroes_back() {
        let (mut app, hero, at, way) = above();
        let health = |app: &App| app.world().get::<Vitals>(hero).unwrap().health;
        let full = health(&app);
        for _ in 0..240 {
            app.world_mut().get_mut::<Intent>(hero).unwrap().walk = way;
            app.update();
            if health(&app) < full {
                break;
            }
        }
        assert_eq!(health(&app), full - FALL);
        assert!(app.world().get::<Body>(hero).unwrap().at.distance(at) < 4.0);
    }

    #[test]
    fn enemies_stop_at_the_edge_but_can_be_thrown() {
        let (mut app, hero, at, way) = above();
        let foe = app.world_mut().spawn(crate::foe::foe(Dweller::Crane, at, 3)).remove::<Brain>().id();
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at - Vec3::new(way.x, 0.0, way.y) * 6.0;
        for _ in 0..240 {
            app.world_mut().get_mut::<Intent>(foe).unwrap().walk = way;
            app.update();
        }
        assert!(app.world().get::<Body>(foe).unwrap().at.y > CLOUD_LEVEL, "it walked over the edge");
        let mut thrown = app.world_mut().get_mut::<Body>(foe).unwrap();
        thrown.shove = way * 20.0;
        (0..180).for_each(|_| app.update());
        assert!(app.world().get::<Vitals>(foe).unwrap().is_down());
        let body = app.world().get::<Body>(foe).unwrap();
        assert!(body.at.y > CLOUD_LEVEL, "what it leaves must be in reach: {body:?}, from {at}");
    }

    #[test]
    fn a_gale_seed_goes_through() {
        let (mut app, hero, at, way) = above();
        // Along the edge, over ground that is known to be open: back from it.
        let back = Vec3::new(-way.x, 0.0, -way.y);
        let foes: Vec<Entity> = [1.6, 2.9].map(|far| app.world_mut().spawn(crate::foe::foe(Dweller::Bell, at + back * (3.0 - far), 3)).remove::<Brain>().id()).into();
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + back * 5.4;
        app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(Seed::Gale);
        *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { attack: true, look: Some(way), ..Default::default() };
        (0..70).for_each(|_| app.update());
        for foe in foes {
            let vitals = app.world().get::<Vitals>(foe).unwrap();
            assert!(vitals.health < vitals.health_most, "{vitals:?}");
        }
    }

    #[test]
    fn heart_trees_lead_to_each_other() {
        let (mut app, hero, at, _) = above();
        let (here, home) = (RegionId::new(0, -1), HOME);
        let ask = |app: &mut App| {
            app.world_mut().get_mut::<Intent>(hero).unwrap().travel = Some(home);
            app.update();
            app.world().get::<Body>(hero).unwrap().at
        };
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 9.0;
        app.world_mut().resource_mut::<Regions>().reached.insert(here);
        assert!(ask(&mut app).distance(at) < 1.0, "nobody has been there");
        app.world_mut().resource_mut::<Regions>().reached.insert(home);
        assert!(ask(&mut app).distance(at) < 1.0, "too far from the heart-tree");
        let foot = app.world().resource::<Place>().0.site(here).unwrap().spawn;
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(foot);
        let spawn = app.world().resource::<Place>().0.home().spawn;
        let tree = app.world().resource::<Place>().0.home().heart_tree;
        assert!(ask(&mut app).distance(tree) < 6.0);
        let mut rested = Vitals::hero(tree);
        rested.calm = 9.0;
        assert!(may_travel(&app.world().resource::<Place>().0, app.world().resource::<Regions>(), &Body::new(tree), &rested), "and back");
        assert_eq!(app.world().get::<Vitals>(hero).unwrap().returns_to(), spawn);
    }
}
