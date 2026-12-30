//! The cursed shrine, played: rounds won one after the other, falls, a walk away, another day and
//! a friend.

use super::*;
use crate::{SimPlugin, arms::{Arms, Weapon}, fight::Side, hours::DAY, loot::Picked, risk::Remnants, wild::Quiet};
use bevy_app::App;
use bevy_ecs::message::Messages;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::time::Duration;
use sylva_worldgen::World;

/// The closest region around the start whose shrine found room.
fn closest(world: &mut World) -> (RegionId, Vec3, f32) {
    let mut near: Vec<RegionId> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| world.terrain.shrine(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    for id in near {
        let heart = world.terrain.heart(id);
        world.follow(&[heart]);
        if let Some(find) = world.site(id).and_then(|site| site.finds.iter().find(|find| find.kind == FindKind::Shrine)) {
            return (id, find.at, find.yaw);
        }
    }
    panic!("no shrine anywhere");
}

struct Game {
    app: App,
    region: RegionId,
    hero: Entity,
}

impl Game {
    fn new() -> Self {
        let mut world = World::new(7);
        let (region, at, _) = closest(&mut world);
        let mut app = App::new();
        app.insert_resource(Place(world))
            .insert_resource(Quiet)
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = Self::join(&mut app, 0, at);
        let mut game = Self { app, region, hero };
        game.run(0.2);
        game
    }

    fn join(app: &mut App, player: u8, at: Vec3) -> Entity {
        app.world_mut().spawn((Player(player), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
    }

    fn run(&mut self, seconds: f64) {
        (0..(seconds * 60.0).ceil() as usize).for_each(|_| self.app.update());
    }

    fn shrine(&mut self) -> Shrine {
        let world = self.app.world_mut();
        world.query::<&Shrine>().iter(world).find(|shrine| shrine.region == self.region).expect("its shrine").clone()
    }

    fn stand(&mut self, who: Entity, local: Vec2) {
        let shrine = self.shrine();
        let p = shrine.spot(local);
        let y = self.app.world().resource::<Place>().0.floor(p.x, p.y, shrine.at.y + 1.0);
        *self.app.world_mut().get_mut::<Body>(who).unwrap() = Body::new(Vec3::new(p.x, y, p.y));
        self.run(0.05);
    }

    fn press(&mut self, who: Entity) {
        self.app.world_mut().get_mut::<Intent>(who).unwrap().reach_out = true;
        self.run(0.05);
    }

    fn light(&mut self, who: Entity) {
        let lit = self.shrine().lit as usize;
        self.stand(who, BOWLS[lit] + Vec2::new(0.0, -0.9));
        self.press(who);
    }

    fn open(&mut self, who: Entity) {
        self.stand(who, CHEST);
        self.press(who);
    }

    fn cursed(&mut self) -> Vec<Entity> {
        let world = self.app.world_mut();
        world.query_filtered::<(Entity, &Vitals), With<Cursed>>().iter(world).filter(|(_, vitals)| !vitals.is_down()).map(|(foe, _)| foe).collect()
    }

    /// Beats all who climb out, and keeps the heroes whole meanwhile.
    fn win(&mut self) {
        for _ in 0..600 {
            for foe in self.cursed() {
                self.app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
            }
            let world = self.app.world_mut();
            world.query_filtered::<&mut Vitals, With<Player>>().iter_mut(world).filter(|vitals| !vitals.is_down()).for_each(|mut vitals| vitals.health = vitals.health_most);
            self.run(0.1);
            if self.shrine().stage == Stage::Calm {
                return;
            }
        }
        panic!("never won: {:?}", self.shrine());
    }

    fn owed(&self, player: u8) -> Vec<Gift> {
        self.app.world().resource::<Regions>().owed.iter().filter(|((_, _, owner, _), _)| *owner == Some(player)).map(|(_, (gift, _))| *gift).collect()
    }
}

#[test]
fn three_rounds_one_after_the_other_and_a_rare_piece_on_top() {
    let mut game = Game::new();
    let hero = game.hero;
    assert_eq!(game.shrine().stage, Stage::Ready);
    for bowl in 1..=3u8 {
        game.light(hero);
        let shrine = game.shrine();
        assert_eq!((shrine.stage, shrine.lit), (Stage::Fighting, bowl));
        assert_eq!(shrine.rising.len(), RISE[bowl as usize - 1]);
        // Never under the hero.
        let at = game.app.world().get::<Body>(hero).unwrap().at;
        assert!(shrine.rising.iter().all(|one| one.at.xz().distance(at.xz()) > 1.6 && shrine.within(one.at)), "{:?}", shrine.rising);
        game.run(WARNS + 3.0);
        assert!(game.shrine().rising.is_empty());
        assert_eq!(game.cursed().len(), RISE[bowl as usize - 1]);
        // The curses of the bowls that burn, and no more.
        let under = game.app.world().get::<crate::laws::Under>(hero).unwrap().0;
        let curses = curses(&game.app.world().resource::<Place>().0, game.region);
        assert!(curses.iter().take(bowl as usize).all(|law| under.has(*law)), "{under:?} at {bowl}");
        assert_eq!(under.len(), bowl as usize);
        game.win();
        game.run(0.2);
        assert!(game.app.world().get::<crate::laws::Under>(hero).unwrap().0.is_empty(), "calm lifts them");
        assert_eq!(game.shrine().shares, vec![Share { player: 0, rounds: bowl, now: false }]);
    }
    // After the third there is only the chest.
    game.stand(hero, BOWLS[2] + Vec2::new(0.0, -0.9));
    let at = game.app.world().get::<Body>(hero).unwrap().at;
    assert_eq!(asks(&game.shrine(), at), None);
    game.open(hero);
    assert_eq!(game.shrine().stage, Stage::Spent);
    assert_eq!(game.owed(0).len(), 3);
    assert!(game.owed(0).iter().any(|gift| matches!(gift, Gift::Gear(gear) if gear.rank == crate::arms::Rank::Rare)));
    // It waits until taken, and the chest opens once in a world.
    let lying: Vec<Entity> = game.app.world_mut().query_filtered::<Entity, With<Fallen>>().iter(game.app.world()).collect();
    assert_eq!(lying.len(), 3);
    game.run(1.5);
    for gift in lying {
        game.app.world_mut().get_mut::<Fallen>(gift).unwrap().called_by = Some(hero);
    }
    game.run(1.0);
    assert!(game.owed(0).is_empty());
    game.run(DAY);
    assert_eq!(game.shrine().stage, Stage::Spent);
}

#[test]
fn one_round_gives_one_thing_and_two_clearly_better() {
    for rounds in [1u8, 2] {
        let mut game = Game::new();
        let hero = game.hero;
        for _ in 0..rounds {
            game.light(hero);
            game.win();
        }
        game.open(hero);
        assert_eq!(game.owed(0).len(), rounds as usize, "after {rounds}");
        assert!(game.app.world().resource::<Regions>().opened.iter().any(|lair| lair.which == SHRINE_CHEST));
    }
}

#[test]
fn a_fall_costs_nothing_and_it_sleeps_until_the_morning() {
    let mut game = Game::new();
    let hero = game.hero;
    game.app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
    game.app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 40.0;
    game.light(hero);
    game.win();
    game.light(hero);
    game.run(2.5);
    game.app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
    game.run(6.0);
    let shrine = game.shrine();
    assert_eq!((shrine.stage, shrine.lit, shrine.shares.len()), (Stage::Asleep, 0, 0));
    assert!(game.cursed().is_empty());
    let world = game.app.world();
    assert!(!world.get::<Vitals>(hero).unwrap().is_down());
    assert_eq!((world.get::<Arms>(hero).unwrap().hearts, world.get::<Vitals>(hero).unwrap().sap), (1, 40.0));
    assert!(world.resource::<Remnants>().0.is_empty(), "no light");
    assert!(game.owed(0).is_empty());
    // It does not answer until the sun comes up again.
    game.light(hero);
    assert_eq!(game.shrine().stage, Stage::Asleep);
    game.app.world_mut().resource_mut::<Clock>().played += DAY;
    game.run(0.2);
    assert_eq!(game.shrine().stage, Stage::Ready);
    game.light(hero);
    assert_eq!((game.shrine().stage, game.shrine().lit), (Stage::Fighting, 1), "from the first bowl");
}

#[test]
fn walking_away_puts_it_out_after_a_few_seconds() {
    for calm in [false, true] {
        let mut game = Game::new();
        let hero = game.hero;
        game.light(hero);
        if calm {
            game.win();
        }
        game.stand(hero, Vec2::new(0.0, -14.0));
        game.run(EMPTY - 1.0);
        assert!(matches!(game.shrine().stage, Stage::Fighting | Stage::Calm));
        game.run(2.0);
        assert_eq!(game.shrine().stage, Stage::Asleep);
        assert!(game.cursed().is_empty());
        assert!(game.owed(0).is_empty());
    }
}

#[test]
fn a_friend_down_is_helped_up_first_and_each_is_owed_what_they_were_there_for() {
    let mut game = Game::new();
    let hero = game.hero;
    let at = game.shrine().at;
    let friend = Game::join(&mut game.app, 1, at + Vec3::X * 40.0);
    game.light(hero);
    assert_eq!(game.shrine().rising.len(), RISE[0], "the friend is far");
    game.win();
    // The friend comes for the second, and there are more to climb out.
    game.stand(friend, Vec2::new(-1.0, -3.0));
    game.light(friend);
    assert_eq!(game.shrine().rising.len(), RISE[1] + RISE[1] * 2 / 3);
    game.win();
    assert_eq!(game.shrine().shares.iter().map(|share| (share.player, share.rounds)).collect::<Vec<_>>(), vec![(0, 2), (1, 1)]);
    game.app.world_mut().get_mut::<Vitals>(friend).unwrap().health = 0.0;
    game.run(0.2);
    game.open(hero);
    assert_eq!(game.shrine().stage, Stage::Calm, "not while a friend is down");
    game.light(hero);
    assert_eq!(game.shrine().lit, 2);
    game.app.world_mut().get_mut::<Vitals>(friend).unwrap().health = 50.0;
    game.open(hero);
    assert_eq!(game.shrine().stage, Stage::Spent);
    assert_eq!((game.owed(0).len(), game.owed(1).len()), (2, 1));
}

/// One whose line was cut: their hero is gone from the world.
#[test]
fn a_guest_cut_off_keeps_their_share() {
    let mut game = Game::new();
    let hero = game.hero;
    let at = game.shrine().at;
    let friend = Game::join(&mut game.app, 1, at);
    game.stand(friend, Vec2::new(-1.0, -3.0));
    game.light(hero);
    game.win();
    game.app.world_mut().despawn(friend);
    game.run(1.0);
    game.open(hero);
    assert_eq!((game.owed(0).len(), game.owed(1).len()), (1, 1));
}

#[test]
fn alone_and_cut_off_it_waits_for_them() {
    let mut game = Game::new();
    let hero = game.hero;
    game.light(hero);
    game.win();
    game.app.world_mut().despawn(hero);
    game.run(20.0);
    assert_eq!(game.shrine().stage, Stage::Calm);
    game.run(20.0);
    assert_eq!(game.shrine().stage, Stage::Asleep);
}

#[test]
fn nothing_is_left_by_those_who_climb_out() {
    let mut game = Game::new();
    let hero = game.hero;
    game.light(hero);
    game.run(WARNS + 2.0);
    for foe in game.cursed() {
        game.app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
        let at = game.shrine().at;
        game.app.world_mut().write_message(crate::fight::Struck { by: hero, victim: foe, at, towards: Vec2::X, attack: crate::arms::Attack::Bolt, seeds: Default::default(), deadly: true, behind: false });
        game.run(0.05);
    }
    game.run(1.0);
    assert_eq!(game.app.world_mut().query::<&Fallen>().iter(game.app.world()).count(), 0);
    assert!(game.app.world().resource::<Messages<Picked>>().is_empty());
}
