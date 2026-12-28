//! Runs of the Roots played by the player made of numbers, to measure how deep they get. The bot
//! fights as it does anywhere. What it cannot know by itself (the knots, the ring, the way across
//! and the gifts) is steered here. `cargo run -p sylva_sim --example duel -- roots` prints it.

use super::{Ask, Delve, Delver, HOLD_REACH, Knot, Stage, Task, mouth_of};
use crate::{
    Body, Intent, Place, Player as Hero, SimPlugin, SimSystems,
    arms::Arms,
    bot::{Player, Seen, Skill},
    bout::{Eyes, Kit, help_up, tick},
    fight::{Fighter, Side, Vitals},
    region::Regions,
    risk::Flasks,
    wild::Quiet,
};
use bevy_app::{App, FixedUpdate};
use bevy_ecs::{message::message_update_system, prelude::*, schedule::SingleThreadedExecutor};
use bevy_math::{Vec2, Vec3Swizzles};
use bevy_time::TimePlugin;
use sylva_worldgen::{World, noise::hash, roots::{self, PIT, Room}};

/// The kind of world it is played in. The rooms only need the number of the run.
const SEED: i32 = 7;
/// Seconds in one room after which a run is given up.
const GIVES_UP: f32 = 240.0;
/// No run is followed further.
pub const DEEPEST: u32 = 40;
/// The bot walks to where it is wanted while nothing is this close.
const BUSY: f32 = 5.0;

/// What is this close is fought whatever the room asks.
const ON_TOP: f32 = 3.0;
/// Seconds nothing is hurt after which it stops thinking and goes for the closest.
const IDLE: f32 = 12.0;
/// And to an enemy farther than this, which it might wait for for ever.
const FAR: f32 = 9.0;

/// How one run went.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Went {
    /// The room it ended in: all those before it were won.
    pub depth: u32,
    pub seconds: f32,
    /// Given up: a room that did not end.
    pub stuck: bool,
    /// What the last room asked for.
    pub task: Option<Task>,
}

/// Plays the run of `number` with `heroes` of this skill, all carrying `kit`.
pub fn play(world: World, kit: &Kit, heroes: u8, skill: Skill, number: u32) -> (Went, World) {
    let mut app = App::new();
    let mouth = mouth_of(&world.terrain);
    let first = world.terrain.first_tree();
    app.insert_resource(Place(world)).insert_resource(Quiet).add_plugins((TimePlugin, SimPlugin));
    app.add_systems(FixedUpdate, message_update_system.before(SimSystems));
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    });
    app.world_mut().resource_mut::<Regions>().tamed.insert(first);

    let mut arms = Arms::new(kit.weapon);
    (arms.gear.power, arms.gear.slots) = (kit.power, kit.slots);
    for seed in &kit.seeds {
        arms.found.toggle(*seed);
        arms.plant(*seed);
    }
    let mut vitals = Vitals::hero(mouth);
    (vitals.health, vitals.health_most) = (kit.health, kit.health);
    let mut party = Vec::new();
    let mut bots = Vec::new();
    for i in 0..heroes {
        let id = app.world_mut().spawn((Hero(i), arms.clone(), Body::new(mouth), Fighter::new(Side::Heroes), vitals, Flasks::default())).id();
        party.push(id);
        bots.push((Player::new(skill, number.wrapping_add(7919 * i as u32)), Eyes::new(app.world_mut(), id), Intent::default()));
    }
    app.world_mut().get_mut::<Intent>(party[0]).expect("just made").roots = Some(Ask::Enter(number));
    let mut knots = app.world_mut().query::<(Entity, &Knot, &Vitals)>();

    let mut enemies = app.world_mut().query_filtered::<&Vitals, bevy_ecs::prelude::With<super::Deep>>();
    let mut prey = app.world_mut().query_filtered::<(Entity, &Vitals), bevy_ecs::prelude::With<super::Prey>>();
    let mut went = Went::default();
    let mut waited = 0.0;
    // The health left to take, and seconds it has not moved.
    let (mut left, mut idle) = (0.0, 0.0);
    loop {
        tick(&mut app);
        let Some(run) = app.world().resource::<Delve>().run.clone() else { break };
        if run.depth != went.depth {
            waited = 0.0;
        }
        (went.depth, went.seconds, went.task) = (run.depth, run.time, Some(run.task));
        waited += 1.0 / 60.0;
        if waited > GIVES_UP || run.depth > DEEPEST {
            went.stuck = run.depth <= DEEPEST;
            break;
        }
        let room = run.room();
        let now: f32 = enemies.iter(app.world()).map(|vitals| vitals.health.max(0.0)).sum();
        idle = if (now - left).abs() < 0.5 { idle + 1.0 / 60.0 } else { 0.0 };
        left = now;
        let standing: Vec<(Entity, Vec2, f32)> = knots.iter(app.world()).filter(|(.., vitals)| !vitals.is_down()).map(|(id, knot, vitals)| (id, knot.at.xz(), vitals.health)).collect();
        for (i, (bot, eyes, keys)) in bots.iter_mut().enumerate() {
            let who = party[i];
            let mut sight = eyes.look(app.world());
            if let Stage::Choose(_) = run.stage {
                *keys = Intent::default();
                if app.world().get::<Delver>(who).is_some_and(|delver| delver.offer.is_some()) {
                    let which = (hash(number as i32 + i as i32, run.depth as i32, 3) * 3.0) as u8 % 3;
                    keys.roots = Some(Ask::Pick(which));
                }
                *app.world_mut().get_mut::<Intent>(who).expect("they stay") = *keys;
                continue;
            }
            // Knots look to it like enemies that stand still.
            for (id, at, health) in &standing {
                let at = bevy_math::Vec3::new(at.x, app.world().get::<Body>(*id).map_or(roots::BASE, |body| body.at.y), at.y);
                sight.foes.push(Seen { who: *id, at, forward: Vec2::Y, health: *health, health_share: 1.0, swing: None, since: 0.0, rate: 1.0, lands: None, down: false, frozen: false, open: false, reels: false, bleeds: false, casting: false });
            }
            // As a person would, it goes for what the room asks, and for what is on top of it.
            let here = sight.me.at;
            let asked: Vec<Entity> = match run.task {
                Task::Knots => standing.iter().map(|knot| knot.0).collect(),
                Task::Hunt => prey.iter(app.world()).filter(|(_, vitals)| !vitals.is_down()).map(|(id, _)| id).collect(),
                _ => Vec::new(),
            };
            if !asked.is_empty() {
                sight.foes.retain(|foe| asked.contains(&foe.who) || foe.at.distance(here) < ON_TOP);
            }
            if sight.me.health > 0.0 {
                let before = *keys;
                bot.play(&sight, keys);
                if app.world().get::<Body>(who).is_some_and(|body| body.freeze > 0.0) {
                    keys.attack |= before.attack;
                    keys.heavy |= before.heavy;
                    keys.roll |= before.roll;
                    keys.cast = keys.cast.or(before.cast);
                }
                help_up(app.world(), who, &party, &sight, keys);
                let body = *app.world().get::<Body>(who).expect("they stay");
                let from = body.at.xz() - roots::ORIGIN;
                let closest = sight.foes.iter().min_by(|a, b| a.at.distance(body.at).total_cmp(&b.at.distance(body.at)));
                let near = closest.map_or(f32::MAX, |foe| foe.at.distance(body.at));
                // Where it is wanted: the ring or the far end while nothing presses, else the closest.
                let wanted = match run.task {
                    Task::Hold { .. } if near > BUSY || from.distance(room.goal()) > HOLD_REACH => Some((room.goal(), HOLD_REACH * 0.6)),
                    Task::Cross if near > BUSY => Some((room.goal(), 0.5)),
                    _ => closest.map(|foe| (foe.at.xz() - roots::ORIGIN, BUSY)),
                };
                if let Some((to, enough)) = wanted {
                    let around = detour(&room, from, to);
                    // Walks there itself where the way is not straight, and to what is no enemy.
                    let steer = around.or_else(|| {
                        let there = matches!(run.task, Task::Hold { .. } | Task::Cross) && from.distance(to) > enough && near > 2.5;
                        (there || near > FAR || idle > IDLE && near > 2.0).then_some(to)
                    });
                    if let Some(to) = steer
                        && !keys.roll
                    {
                        let way = (to - from).normalize_or_zero();
                        (keys.walk, keys.run, keys.face, keys.look) = (way, true, Some(way), Some(way));
                        (keys.attack, keys.heavy, keys.cast) = (false, false, None);
                        // Jumps where the ground falls away or rises, and again to glide over.
                        let ahead = body.at.xz() + way * 1.1;
                        let floor = app.world().resource::<Place>().0.floor(ahead.x, ahead.y, body.at.y);
                        let gap = floor < body.at.y - 1.2 || floor > body.at.y + 0.4;
                        if gap && (body.grounded || body.velocity.y < -1.0) && !body.gliding {
                            keys.jump = true;
                        }
                        keys.jump_held = !body.grounded;
                    }
                }
                // Nothing has been hurt for long: it walks up and strikes, whatever it thought.
                if idle > IDLE && near < 2.5 && !keys.attack {
                    keys.attack = !before.attack;
                }
                // Lets go of the key, so that the next press counts.
                if keys.jump && before.jump {
                    keys.jump = false;
                }
            }
            *app.world_mut().get_mut::<Intent>(who).expect("they stay") = *keys;
        }
    }
    let world = app.world_mut().remove_resource::<Place>().map(|place| place.0).expect("it was put there");
    (went, world)
}

/// Where to head when a chasm or a ledge lies between `from` and `to`: along the path of the room.
fn detour(room: &Room, from: Vec2, to: Vec2) -> Option<Vec2> {
    let mut feet = room.floor(from);
    let clear = (1..=24).all(|i| {
        let here = room.floor(from.lerp(to, i as f32 / 24.0));
        let fine = here > PIT * 0.5 && here - feet <= 0.6;
        feet = here;
        fine
    });
    if clear {
        return None;
    }
    let mut path = room.path();
    // A bridge is taken where it is closest, not always the first one.
    let off = |bridge: &Vec<Vec2>| bridge.iter().map(|p| p.distance(from)).fold(f32::MAX, f32::min);
    if let Some(bridge) = room.bridges.iter().min_by(|a, b| off(a).total_cmp(&off(b))) {
        path = [room.entry()].into_iter().chain(bridge.iter().copied()).chain([room.goal()]).collect();
    }
    // The closest point of the path, on the same ledge if there is one.
    let apart = |i: usize, p: Vec2| path[i].distance(p) + 6.0 * (room.floor(path[i]) - room.floor(p)).abs();
    let closest = |p: Vec2| (0..path.len()).min_by(|a, b| apart(*a, p).total_cmp(&apart(*b, p)));
    let (here, there) = (closest(from)?, closest(to)?);
    let next = match here.cmp(&there) {
        std::cmp::Ordering::Less => here + 1,
        std::cmp::Ordering::Greater => here - 1,
        std::cmp::Ordering::Equal => return Some(path[here]),
    };
    // Past the closest point already: on to the next.
    let past = (from - path[here]).dot(path[next] - path[here]) > 0.0 || from.distance(path[here]) < 1.6;
    Some(path[if past { next } else { here }])
}

/// The land to play in.
pub fn land() -> World {
    World::new(SEED)
}
