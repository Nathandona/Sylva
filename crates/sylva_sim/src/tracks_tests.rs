//! The tracks, played: the whole way walked, a hero who freezes and one who only runs, and all that
//! must leave the beast alone.

use super::*;
use crate::{SimPlugin, arms::{Arms, Weapon}, fight::{Fighter, Side}, finds::Seal, wild::Quiet};
use bevy_app::App;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::{collections::VecDeque, time::Duration};

const DT: f32 = 1.0 / 60.0;

/// A world with the closest tracks of the old forest, or whatever land comes, already there.
fn land(seed: i32) -> (World, RegionId) {
    let mut world = World::new(seed);
    let mut near: Vec<RegionId> = (-3..=3).flat_map(|x| (-3..=3).map(move |y| RegionId::new(x, y))).filter(|id| world.terrain.tracked(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    for id in near {
        let heart = world.terrain.heart(id);
        world.follow(&[heart]);
        if tracks_of(&world, id).is_some() {
            return (world, id);
        }
    }
    panic!("no tracks in {seed}");
}

struct Game {
    app: App,
    region: RegionId,
    tracks: Tracks,
    hero: Entity,
}

impl Game {
    /// A hero on the last stretch, `back` points before its end.
    fn new(world: World, region: RegionId, back: usize) -> Self {
        let tracks = tracks_of(&world, region).unwrap().clone();
        let start = tracks.stretches[2][tracks.stretches[2].len().saturating_sub(back)];
        let at = Vec3::new(start.x, world.terrain.surface(start.x, start.y), start.y);
        let mut app = App::new();
        app.insert_resource(Place(world))
            .insert_resource(Quiet)
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        (0..5).for_each(|_| app.update());
        Self { app, region, tracks, hero }
    }

    fn beast(&mut self) -> Beast {
        let world = self.app.world_mut();
        *world.query::<&Beast>().iter(world).find(|beast| beast.region == self.region).expect("it is there")
    }

    fn at(&self) -> Vec2 {
        self.app.world().get::<Body>(self.hero).unwrap().at.xz()
    }

    fn walk(&mut self, way: Vec2) {
        self.app.world_mut().get_mut::<Intent>(self.hero).unwrap().walk = way;
    }

    fn chest(&mut self) -> (Option<Seal>, bool, Vec3) {
        let region = self.region;
        let which = self.app.world().resource::<Place>().0.site(region).unwrap().finds.iter().find(|find| find.kind == FindKind::Tracks).unwrap().chest.unwrap();
        let world = self.app.world_mut();
        world.query::<(&Lair, &Chest)>().iter(world).find(|(lair, _)| **lair == Lair { region, which }).map(|(_, chest)| (chest.seal, chest.open, chest.at)).unwrap()
    }

    /// Where the beast is now.
    fn middle(&mut self) -> Vec2 {
        let beast = self.beast();
        let along = flight(&self.tracks, beast.rest.min(1)) * beast.gone as f32 / 255.0;
        pose(&self.tracks, &beast, along).0
    }
}

/// Steers along a line of points, around what stands in the way.
struct Follower {
    way: VecDeque<Vec2>,
    stuck: u32,
    last: Vec2,
    round: i32,
    tries: u32,
}

impl Follower {
    fn new(way: impl IntoIterator<Item = Vec2>, at: Vec2) -> Self {
        Self { way: way.into_iter().collect(), stuck: 0, last: at, round: 0, tries: 0 }
    }

    /// Which way to go from here, and whether to jump.
    fn steer(&mut self, at: Vec2) -> Option<(Vec2, bool)> {
        while self.way.front().is_some_and(|next| next.distance(at) < 1.4) {
            self.way.pop_front();
        }
        let next = *self.way.front()?;
        self.stuck = if at.distance(self.last) < 0.03 { self.stuck + 1 } else { 0 };
        self.last = at;
        let mut way = (next - at).normalize_or_zero();
        if self.stuck > 20 {
            // One side, then the other, further each time.
            self.tries += 1;
            self.round = (25 + 10 * self.tries.min(8) as i32) * if self.tries % 2 == 0 { 1 } else { -1 };
            self.stuck = 0;
        }
        if self.round != 0 {
            way = way.perp() * self.round.signum() as f32 * 0.9 + way * 0.2;
            self.round -= self.round.signum();
        }
        Some((way.normalize_or_zero(), self.stuck > 6))
    }
}

/// The trail and both flights, for a hundred worlds, with no more than a plain step or jump.
#[test]
fn the_whole_trail_is_walked() {
    use std::sync::atomic::{AtomicU32, Ordering};
    let (next, walked) = (AtomicU32::new(0), AtomicU32::new(0));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed) as i32;
                if seed >= 100 {
                    break;
                }
                let (world, region) = land(seed);
                let tracks = tracks_of(&world, region).unwrap().clone();
                let start = tracks.stretches[0][0];
                let way = tracks.stretches.iter().chain(&tracks.flights).flatten().copied();
                let mut follow = Follower::new(way, start);
                let mut body = Body::new(Vec3::new(start.x, world.terrain.surface(start.x, start.y), start.y));
                let mut intent = Intent::default();
                let gait = crate::Gait::default();
                for _ in 0..60 * 150 {
                    let Some((way, jump)) = follow.steer(body.at.xz()) else { break };
                    (intent.walk, intent.jump, intent.jump_held) = (way, jump, jump);
                    crate::movement::advance(&mut body, &intent, &gait, &world, false, DT);
                }
                assert!(follow.way.is_empty(), "seed {seed}, {region}: stopped at {} going to {:?}, {} points left", body.at, follow.way.front(), follow.way.len());
                walked.fetch_add(1, Ordering::Relaxed);
            });
        }
    });
    assert_eq!(walked.load(Ordering::Relaxed), 100);
}

/// Plays a hero who comes to it and stands still while it gets ready to look and while it looks,
/// seeing and pressing that many ticks late.
fn careful(seed: i32, sees_late: usize, keys_late: usize) -> (Game, u32) {
    let (world, region) = land(seed);
    let mut game = Game::new(world, region, 30);
    let mut follow = Follower::new(game.tracks.stretches[2].iter().skip(game.tracks.stretches[2].len().saturating_sub(29)).copied().chain([game.tracks.rests[0].at.xz()]), game.at());
    let mut seen = VecDeque::from(vec![Doing::Dozes; sees_late]);
    let mut keys = VecDeque::from(vec![Vec2::ZERO; keys_late]);
    let mut looks = 0;
    let mut before = Doing::Dozes;
    for _ in 0..60 * 90 {
        let beast = game.beast();
        looks += (beast.doing == Doing::Looks && before != Doing::Looks) as u32;
        before = beast.doing;
        if beast.doing == Doing::Kneels {
            break;
        }
        assert_eq!((beast.rest, beast.doing != Doing::Rises), (0, true), "seed {seed}: seen");
        seen.push_back(beast.doing);
        let told = seen.pop_front().unwrap();
        let mut way = if matches!(told, Doing::Stirs | Doing::Looks) { Vec2::ZERO } else { follow.steer(game.at()).map_or_else(|| (game.tracks.rests[0].at.xz() - game.at()).normalize_or_zero(), |(way, _)| way) };
        keys.push_back(way);
        way = keys.pop_front().unwrap();
        game.walk(way);
        game.app.update();
    }
    (game, looks)
}

#[test]
fn a_hero_who_freezes_reaches_it_where_it_first_dozes() {
    for seed in [7, 2024, 3] {
        let (mut game, looks) = careful(seed, 0, 0);
        let beast = game.beast();
        assert_eq!((beast.doing, beast.rest), (Doing::Kneels, 0), "seed {seed}");
        assert!(looks >= 1, "seed {seed}: it never looked");
        assert_eq!(game.app.world().resource::<Regions>().tracks[&(game.region.x, game.region.y)], (0, true));
        // And on a slow link: 100 ms to see it, 100 ms for the keys to come.
        let (mut game, _) = careful(seed, 6, 6);
        assert_eq!((game.beast().doing, game.beast().rest), (Doing::Kneels, 0), "seed {seed}, late");
    }
}

#[test]
fn one_who_only_runs_reaches_it_at_the_third() {
    for seed in [7, 2024, 3] {
        let (world, region) = land(seed);
        let mut game = Game::new(world, region, 30);
        let way = game.tracks.stretches[2].iter().skip(game.tracks.stretches[2].len().saturating_sub(29)).chain(game.tracks.flights.iter().flatten()).copied().collect::<Vec<_>>();
        let mut follow = Follower::new(way, game.at());
        let mut rests = vec![0];
        for _ in 0..60 * 90 {
            let beast = game.beast();
            if beast.doing == Doing::Kneels {
                break;
            }
            if rests.last() != Some(&beast.rest) {
                rests.push(beast.rest);
            }
            // Down the trail while it flees, straight at it once it lies.
            let at = game.at();
            let middle = game.middle();
            let way = if at.distance(middle) < 14.0 && beast.doing != Doing::Trots { (middle - at).normalize_or_zero() } else { follow.steer(at).map_or((middle - at).normalize_or_zero(), |(way, _)| way) };
            game.walk(way);
            game.app.update();
        }
        assert_eq!((game.beast().doing, game.beast().rest), (Doing::Kneels, 2), "seed {seed}");
        assert_eq!(rests, [0, 1, 2], "seed {seed}");
    }
}

#[test]
fn its_chest_is_opened_from_its_side() {
    let (mut game, _) = careful(7, 0, 0);
    game.walk(Vec2::ZERO);
    (0..10).for_each(|_| game.app.update());
    let (seal, open, at) = game.chest();
    assert_eq!((seal, open), (None, false));
    let y = game.app.world().get::<Body>(game.hero).unwrap().at.y;
    // Beside it, where the chest is taken from, without climbing on anything.
    *game.app.world_mut().get_mut::<Body>(game.hero).unwrap() = Body::new(at.with_y(y.max(at.y)) + Vec3::Y * 0.1);
    (0..10).for_each(|_| game.app.update());
    let body = game.app.world().get::<Body>(game.hero).unwrap().at;
    assert!(body.distance(at) < crate::loot::CHEST_REACH, "{body} by {at}");
    game.app.world_mut().get_mut::<Intent>(game.hero).unwrap().reach_out = true;
    (0..5).for_each(|_| game.app.update());
    assert!(game.chest().1, "it did not open");
}

#[test]
fn a_chest_stays_shut_while_it_stands() {
    let (world, region) = land(7);
    let mut game = Game::new(world, region, 30);
    let (seal, open, at) = game.chest();
    assert_eq!((seal, open), (Some(Seal::Beast), false));
    *game.app.world_mut().get_mut::<Body>(game.hero).unwrap() = Body::new(at);
    game.app.world_mut().get_mut::<Intent>(game.hero).unwrap().reach_out = true;
    game.app.update();
    assert!(!game.chest().1);
}

#[test]
fn blows_and_spells_leave_it_alone() {
    let (world, region) = land(7);
    let mut game = Game::new(world, region, 9);
    let middle = game.tracks.rests[0].at.xz();
    for tick in 0..60 * 30 {
        let way = (middle - game.at()).normalize_or_zero();
        let mut intent = game.app.world_mut().get_mut::<Intent>(game.hero).unwrap();
        (intent.walk, intent.face, intent.look) = (Vec2::ZERO, Some(way), Some(way));
        intent.attack = tick % 40 == 0;
        intent.heavy = tick % 300 == 10;
        intent.cast = (tick % 200 == 20).then_some(0);
        game.app.update();
    }
    let beast = game.beast();
    assert_eq!(beast.rest, 0);
    assert!(beast.doing != Doing::Rises && beast.doing != Doing::Trots, "{beast:?}");
    // Nothing that a blow could know of.
    let world = game.app.world_mut();
    assert!(world.query_filtered::<(), (With<Beast>, Or<(With<Body>, With<Vitals>, With<Fighter>)>)>().iter(world).next().is_none());
}

#[test]
fn a_fight_with_those_who_wait_never_wakes_it() {
    for seed in [7, 2024, 3, 11, 12] {
        let (world, region) = land(seed);
        let tracks = tracks_of(&world, region).unwrap().clone();
        let lairs = world.site(region).unwrap().lairs[tracks.ambush.clone()].to_vec();
        let mut game = Game::new(world, region, 9);
        let camp = lairs[0].1;
        *game.app.world_mut().get_mut::<Body>(game.hero).unwrap() = Body::new(camp);
        // It ends what it was doing for a hero who stood close a moment ago.
        (0..60 * 6).for_each(|_| game.app.update());
        for tick in 0..60 * 20 {
            // Running about them.
            let turn = tick as f32 * 0.03;
            let around = camp.xz() + Vec2::from_angle(turn) * 6.0;
            let way = (around - game.at()).normalize_or_zero();
            game.walk(way);
            game.app.update();
            assert_eq!(game.beast().doing, Doing::Dozes, "seed {seed}");
        }
    }
}

#[test]
fn a_world_left_is_found_where_it_was() {
    for (kept, expect) in [((1, false), (1, Doing::Dozes)), ((2, false), (2, Doing::Dozes)), ((1, true), (1, Doing::Kneels))] {
        let (world, region) = land(7);
        let tracks = tracks_of(&world, region).unwrap().clone();
        let mut app = App::new();
        app.insert_resource(Place(world)).insert_resource(Quiet).add_plugins((TimePlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        app.world_mut().resource_mut::<Regions>().tracks.insert((region.x, region.y), kept);
        let start = tracks.stretches[0][0];
        app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(Vec3::new(start.x, tracks.rests[0].at.y, start.y))));
        (0..5).for_each(|_| app.update());
        let world = app.world_mut();
        let beast = *world.query::<&Beast>().iter(world).find(|beast| beast.region == region).unwrap();
        assert_eq!((beast.rest, beast.doing), expect);
    }
}
