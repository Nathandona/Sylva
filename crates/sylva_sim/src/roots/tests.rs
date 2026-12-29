use super::*;
use crate::{Intent, SimPlugin, SimSystems, arms::Weapon, wild::Quiet};
use bevy_app::{App, FixedUpdate};
use bevy_ecs::message::message_update_system;
use bevy_time::TimePlugin;
use sylva_worldgen::World;
use std::collections::HashSet;

/// A game where the way down is open, with heroes standing at it.
fn game(heroes: u8) -> (App, Vec<Entity>) {
    let world = World::new(7);
    let at = mouth_of(&world.terrain);
    let first = world.terrain.first_tree();
    let mut app = App::new();
    app.insert_resource(Place(world)).insert_resource(Quiet).add_plugins((TimePlugin, SimPlugin));
    app.add_systems(FixedUpdate, message_update_system.before(SimSystems));
    app.world_mut().resource_mut::<Regions>().tamed.insert(first);
    let party = (0..heroes)
        .map(|i| app.world_mut().spawn((Player(i), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at), Flasks::default())).id())
        .collect();
    (app, party)
}

fn ticks(app: &mut App, many: u32) {
    (0..many).for_each(|_| crate::bout::tick(app));
}

fn ask(app: &mut App, who: Entity, ask: Ask) {
    app.world_mut().get_mut::<Intent>(who).unwrap().roots = Some(ask);
    ticks(app, 2);
}

fn run(app: &App) -> Option<Run> {
    app.world().resource::<Delve>().run.clone()
}

/// Ends the room: everything in it falls.
fn win(app: &mut App) {
    for _ in 0..600 {
        if run(app).is_none_or(|run| !matches!(run.stage, Stage::Fight)) {
            return;
        }
        let world = app.world_mut();
        let mut foes = world.query_filtered::<&mut Vitals, With<Deep>>();
        foes.iter_mut(world).for_each(|mut vitals| vitals.health = 0.0);
        let goal = run(app).map(|run| run.room());
        if let (Some(room), Some(run)) = (goal, run(app)) {
            // Whoever stands there fills the ring, crosses, or waits it out.
            let at = roots::at(room.goal(), room.floor(room.goal()));
            let world = app.world_mut();
            let mut heroes = world.query_filtered::<&mut Body, With<Delver>>();
            if matches!(run.task, Task::Hold { .. } | Task::Cross) {
                heroes.iter_mut(world).for_each(|mut body| *body = Body::new(at));
            }
        }
        ticks(app, 6);
    }
    panic!("the room never ended: {:?}", run(app));
}

/// Takes a gift for each and goes on to the next room.
fn onwards(app: &mut App, party: &[Entity]) {
    party.iter().for_each(|who| ask(app, *who, Ask::Pick(0)));
    ticks(app, (DESCEND * 60.0) as u32 + 2);
}

#[test]
fn the_way_down_opens_only_once_the_gardener_fell() {
    let (mut app, party) = game(1);
    app.world_mut().resource_mut::<Regions>().tamed.clear();
    ask(&mut app, party[0], Ask::Enter(5));
    assert!(run(&app).is_none());
}

#[test]
fn all_who_are_near_go_down_together_and_a_late_one_between_two_rooms() {
    let (mut app, party) = game(3);
    let far = app.world().get::<Body>(party[2]).unwrap().at + Vec3::X * 60.0;
    *app.world_mut().get_mut::<Body>(party[2]).unwrap() = Body::new(far);
    ask(&mut app, party[0], Ask::Enter(5));
    ticks(&mut app, 2);
    let below = run(&app).expect("a run");
    assert_eq!((below.number, below.depth, below.heroes.len()), (5, 1, 2));
    assert!(roots::within(app.world().get::<Body>(party[1]).unwrap().at.xz()));
    assert!(!roots::within(app.world().get::<Body>(party[2]).unwrap().at.xz()));
    // The late one comes to the way in, asks, and joins at the next room.
    let mouth = mouth_of(&app.world().resource::<Place>().0.terrain);
    *app.world_mut().get_mut::<Body>(party[2]).unwrap() = Body::new(mouth);
    ask(&mut app, party[2], Ask::Join);
    assert_eq!(run(&app).unwrap().heroes.len(), 2);
    win(&mut app);
    onwards(&mut app, &party[..2]);
    let below = run(&app).unwrap();
    assert_eq!((below.depth, below.heroes.len()), (2, 3));
    assert!(app.world().get::<Delver>(party[2]).is_some());
}

#[test]
fn each_takes_one_of_three_and_nobody_waits_for_ever() {
    let (mut app, party) = game(2);
    ask(&mut app, party[0], Ask::Enter(11));
    win(&mut app);
    let offer = app.world().get::<Delver>(party[0]).unwrap().offer.expect("three gifts");
    assert_eq!(offer.iter().collect::<HashSet<_>>().len(), 3);
    ask(&mut app, party[0], Ask::Pick(1));
    let delver = app.world().get::<Delver>(party[0]).unwrap();
    assert!(delver.offer.is_none() && delver.has(offer[1]));
    assert!(matches!(run(&app).unwrap().stage, Stage::Choose(_)));
    // The other never chooses: one is taken for them.
    ticks(&mut app, (CHOOSE * 60.0) as u32 + 2);
    let other = app.world().get::<Delver>(party[1]).unwrap();
    assert!(other.offer.is_none() && other.taken().count() == 1);
    assert!(!matches!(run(&app).unwrap().stage, Stage::Choose(_)));
}

#[test]
fn a_guardian_waits_at_every_fifth_room_and_pays() {
    let (mut app, party) = game(1);
    ask(&mut app, party[0], Ask::Enter(3));
    for depth in 1..=5 {
        assert_eq!(run(&app).unwrap().depth, depth);
        ticks(&mut app, 90);
        if depth == 5 {
            assert_eq!(run(&app).unwrap().task, Task::Guardian);
            let world = app.world_mut();
            assert!(world.query::<&Foe>().iter(world).any(|foe| foe.0.guards()));
        }
        win(&mut app);
        if depth < 5 {
            assert!(!run(&app).unwrap().may_leave());
            onwards(&mut app, &party);
        }
    }
    let arms = app.world().get::<Arms>(party[0]).unwrap();
    assert_eq!(app.world().get::<Delver>(party[0]).unwrap().row.found, 1);
    assert_eq!(arms.bag.len() + arms.clothes().count(), 1);
    // Leaving after it takes what was found home, and nothing of the run.
    ask(&mut app, party[0], Ask::Leave);
    ticks(&mut app, 2);
    assert!(run(&app).is_none());
    assert!(app.world().get::<Delver>(party[0]).is_none());
    assert_eq!(app.world().get::<Deepest>(party[0]).unwrap().0, 5);
    assert_eq!(app.world().resource::<Regions>().deepest, 5);
    assert!(!roots::within(app.world().get::<Body>(party[0]).unwrap().at.xz()));
}

#[test]
fn when_all_lie_down_the_run_is_over_and_the_heroes_are_home_whole() {
    let (mut app, party) = game(2);
    app.world_mut().get_mut::<Flasks>(party[0]).unwrap().used = 2;
    ask(&mut app, party[0], Ask::Enter(3));
    for who in &party {
        let mut vitals = app.world_mut().get_mut::<Vitals>(*who).unwrap();
        (vitals.health, vitals.down) = (0.0, 1.0);
    }
    ticks(&mut app, (LOST_AFTER * 60.0) as u32 + 30);
    assert!(run(&app).is_none());
    for who in &party {
        let vitals = app.world().get::<Vitals>(*who).unwrap();
        assert!(!vitals.is_down() && vitals.health == vitals.health_most);
        assert!(app.world().get::<Delver>(*who).is_none());
    }
    assert_eq!(app.world().get::<Flasks>(party[0]).unwrap().used, 2);
    // Nothing of the rooms stays.
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<(), With<Deep>>().iter(world).count(), 0);
}

#[test]
fn the_same_number_gives_the_same_rooms_and_gifts() {
    let take = |number| {
        let (mut app, party) = game(1);
        ask(&mut app, party[0], Ask::Enter(number));
        ticks(&mut app, 30);
        let world = app.world_mut();
        let mut foes: Vec<(String, i32, i32)> = world.query::<(&Foe, &Body)>().iter(world).map(|(foe, body)| (format!("{:?}", foe.0), body.firm.x as i32, body.firm.z as i32)).collect();
        foes.sort();
        win(&mut app);
        (run(&app).unwrap().task, foes, app.world().get::<Delver>(party[0]).unwrap().offer)
    };
    assert_eq!(take(42), take(42));
    assert!((1..6).any(|number| take(number) != take(42)));
}

#[test]
fn a_gift_stacks_only_so_far_and_is_not_offered_past_that() {
    let mut delver = Delver::default();
    for boon in Boon::ALL {
        for _ in 0..boon.most().min(3) {
            delver.take(boon);
        }
    }
    let open: HashSet<Boon> = (0..200).flat_map(|depth| gifts::offer(1, depth, 0, &delver)).collect();
    assert!(open.iter().all(|boon| delver.count(*boon) < boon.most()));
}

/// The hero of a friend who lost the line, and who comes again as they left: at the way in.
fn come_back(app: &mut App, gone: Entity) -> Entity {
    let seat = *app.world().get::<Player>(gone).unwrap();
    app.world_mut().despawn(gone);
    ticks(app, 2);
    let at = mouth_of(&app.world().resource::<Place>().0.terrain);
    app.world_mut().spawn((seat, Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at), Flasks::default())).id()
}

#[test]
fn a_friend_who_lost_the_line_comes_back_into_the_run_with_their_gifts() {
    let (mut app, party) = game(2);
    ask(&mut app, party[0], Ask::Enter(5));
    win(&mut app);
    onwards(&mut app, &party);
    let had = app.world().get::<Delver>(party[1]).unwrap().boons;
    let back = come_back(&mut app, party[1]);
    ticks(&mut app, 4);
    assert!(roots::within(app.world().get::<Body>(back).unwrap().at.xz()));
    assert_eq!(app.world().get::<Delver>(back).unwrap().boons, had);
}

#[test]
fn a_friend_who_comes_back_once_the_run_is_over_is_at_the_way_in() {
    let (mut app, party) = game(2);
    ask(&mut app, party[0], Ask::Enter(5));
    party.iter().for_each(|who| app.world_mut().get_mut::<Vitals>(*who).unwrap().health = 0.0);
    ticks(&mut app, (LOST_AFTER * 60.0) as u32 + 30);
    assert!(run(&app).is_none());
    let back = come_back(&mut app, party[1]);
    ticks(&mut app, 4);
    assert!(!roots::within(app.world().get::<Body>(back).unwrap().at.xz()));
    assert!(app.world().get::<Delver>(back).is_none());
}

#[test]
fn seats_past_the_fourth_keep_their_own_gifts() {
    let (mut app, party) = game(2);
    // A seat is kept for good: the fifth who ever came can play beside the first.
    app.world_mut().entity_mut(party[1]).insert(Player(4));
    ask(&mut app, party[0], Ask::Enter(5));
    for (who, boon) in [(party[0], Boon::ALL[0]), (party[1], Boon::ALL[1])] {
        app.world_mut().get_mut::<Delver>(who).unwrap().take(boon);
    }
    ticks(&mut app, 2);
    let had = party.iter().map(|who| app.world().get::<Delver>(*who).unwrap().boons).collect::<Vec<_>>();
    assert_ne!(had[0], had[1]);
    for (who, had) in party.iter().zip(had) {
        let back = come_back(&mut app, *who);
        ticks(&mut app, 4);
        assert_eq!(app.world().get::<Delver>(back).unwrap().boons, had);
    }
}

#[test]
fn an_ice_statue_is_neither_an_enemy_to_the_gifts_nor_a_friend_to_the_lotus() {
    use crate::{Gait, arms::Attack, fight::Struck, spell::{Dodged, Field, Kind}, spells::double::Double};
    let (mut app, party) = game(1);
    let hero = party[0];
    ask(&mut app, hero, Ask::Enter(5));
    for boon in [Boon::Forked, Boon::Afterimage] {
        app.world_mut().get_mut::<Delver>(hero).unwrap().take(boon);
    }
    ticks(&mut app, 2);
    let foe = app.world_mut().query_filtered::<Entity, With<Deep>>().iter(app.world()).next().expect("a room has foes");
    let at = app.world().get::<Body>(hero).unwrap().at;
    *app.world_mut().get_mut::<Body>(foe).unwrap() = Body::new(at + Vec3::X * 2.0);
    let mut fighter = Fighter::new(Side::Heroes);
    fighter.decoy = true;
    let gait = Gait { walk: 0.0, run: 0.0, turn: 0.0, radius: 0.35 };
    let statue = app.world_mut().spawn((Double { by: hero, left: 100.0 }, Body::new(at + Vec3::X * 2.2), gait, fighter, Vitals::decoy(60.0, at))).id();
    ticks(&mut app, 1);
    app.world_mut().get_mut::<Vitals>(foe).unwrap().health -= 20.0;
    app.world_mut().write_message(Struck { by: hero, victim: foe, at, towards: Vec2::X, attack: Attack::Bolt, seeds: Default::default(), deadly: false, behind: false });
    app.world_mut().write_message(Dodged { by: hero, at, whom: foe });
    ticks(&mut app, 3);
    let health = app.world().get::<Vitals>(statue).unwrap().health;
    let fighter = app.world().get::<Fighter>(statue).unwrap();
    assert_eq!((health, fighter.held, fighter.marks.frozen), (60.0, 0.0, 0.0));
    app.world_mut().get_mut::<Vitals>(statue).unwrap().health = 30.0;
    let flower = app.world_mut().spawn(Field { half: 3.0, left: 100.0, ..Field::new(Kind::Lotus, hero, at + Vec3::X * 2.2, 10.0, 1.0) }).id();
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = app.world().get::<Vitals>(hero).unwrap().health_most;
    ticks(&mut app, 60);
    assert_eq!((app.world().get::<Vitals>(statue).unwrap().health, app.world().get::<Field>(flower).unwrap().left), (30.0, 100.0));
}

#[test]
fn a_seat_far_up_comes_home_beside_the_mouth() {
    let (mut app, party) = game(2);
    app.world_mut().entity_mut(party[1]).insert(Player(200));
    ask(&mut app, party[0], Ask::Enter(5));
    party.iter().for_each(|who| app.world_mut().get_mut::<Vitals>(*who).unwrap().health = 0.0);
    ticks(&mut app, (LOST_AFTER * 60.0) as u32 + 30);
    let mouth = mouth_of(&app.world().resource::<Place>().0.terrain);
    let at = app.world().get::<Body>(party[1]).unwrap().at;
    assert!(at.distance(mouth) < 12.0, "{at} from {mouth}");
}

#[test]
fn friends_who_left_take_no_row_on_the_end_board() {
    let (mut app, party) = game(6);
    ask(&mut app, party[0], Ask::Enter(5));
    // Four of them leave the line, and the last is still there with the first.
    for who in &party[1..5] {
        app.world_mut().despawn(*who);
    }
    ticks(&mut app, 2);
    for who in [party[0], party[5]] {
        app.world_mut().get_mut::<Vitals>(who).unwrap().health = 0.0;
    }
    let mut rows = None;
    for _ in 0..(LOST_AFTER * 60.0) as u32 + 30 {
        ticks(&mut app, 1);
        let mut ended = app.world_mut().resource_mut::<bevy_ecs::message::Messages<Ended>>();
        rows = ended.drain().map(|told| told.rows).next().or(rows);
    }
    let seats: Vec<u8> = rows.expect("the run is over").iter().flatten().map(|row| row.seat).collect();
    assert_eq!(seats, [0, 5]);
}

#[test]
fn a_guardians_prize_that_does_not_fit_waits_with_the_world() {
    let (mut app, party) = game(1);
    {
        let mut arms = app.world_mut().get_mut::<Arms>(party[0]).unwrap();
        while arms.has_room(Weapon::Staff) {
            arms.bag.push(crate::arms::Gear::worn(Weapon::Staff));
        }
        let room = arms.room();
        while arms.folded.len() < room {
            arms.folded.push(crate::wear::Piece::plain(crate::wear::Wear::SilkHat));
        }
    }
    ask(&mut app, party[0], Ask::Enter(5));
    for _ in 0..GUARDIAN_EVERY {
        win(&mut app);
        if app.world().resource::<Regions>().owed.len() == 1 {
            break;
        }
        onwards(&mut app, &party);
    }
    assert_eq!(app.world().resource::<Regions>().owed.len(), 1);
}
