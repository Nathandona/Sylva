//! The Roots: the run one comes back to after the ending. Below the First Tree, one room after
//! another, deeper and harder without end. A run is known by its number: the same number gives the
//! same rooms, enemies and gifts to anyone. After each room each hero takes one gift out of three
//! (`gifts.rs`), kept for the run only. Every fifth room is that of a guardian, which pays a weapon
//! or a piece of clothing. Nothing that was carried is ever at stake.
//!
//! The rooms are `sylva_worldgen/src/roots.rs`. Here is what happens in them.

pub mod gifts;
pub mod play;
#[cfg(test)]
mod tests;

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, BAGS, POWER_LIMIT},
    elites::Elite,
    fight::{ARRIVAL, Fighter, Side, Vitals},
    foe::{Brain, Foe, Mood, foe, health},
    group::NEAR,
    loot::{Fallen, Gift, Luck, Picked},
    packs::{Band, Role},
    region::Regions,
    risk::Flasks,
    trials::Hardship,
    wear::Wear,
};
use bevy_app::{App, FixedUpdate};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
pub use gifts::Boon;
use std::collections::BTreeMap;
use sylva_worldgen::{
    Dweller, Law, Laws,
    noise::hash,
    roots::{self, BASE, GUARDIAN_EVERY, PIT, Room, Shape, WALL},
};

/// Where the way down opens: so far before the way into the First Tree, in the open of the avenue,
/// and aside of its middle.
const MOUTH_OUT: f32 = 14.0;
const MOUTH_ASIDE: f32 = 0.0;
/// How far from it one comes back to, clear of its arch.
const RETURNS: f32 = 8.0;
/// How close to the way in one has to stand to go down, or to follow those who did.
pub const MOUTH_REACH: f32 = 5.0;
/// Seconds to choose a gift in, and then to get to the next room.
pub const CHOOSE: f32 = 30.0;
pub const DESCEND: f32 = 1.6;
/// Seconds all lie on the ground before the run is over.
const LOST_AFTER: f32 = 3.0;
/// The share of one's health that the way down gives back, and what one who was left lying gets up
/// with.
const MENDS: f32 = 0.25;
const RISES: f32 = 0.35;
/// What a fall into a chasm costs, as a share of one's health.
const FALLS: f32 = 0.15;

/// The health of those of the first room compared to plain ones, and what each room adds. Their blows
/// gain this much power on `arms::PLAIN`, and then this much each room. Both grow faster and faster,
/// by the square of the depth, so that no heap of gifts keeps up for ever.
const HARDY: f32 = 0.9;
const HARDIER: f32 = 0.16;
const FIERCE: f32 = 1.0;
const FIERCER: f32 = 0.8;
const HARDEST: f32 = 0.018;
const FIERCEST: f32 = 0.07;
/// Guardians are long fights as they are: the share of their health at the first, and what each
/// next one adds.
const GUARDIAN_HEALTH: f32 = 0.2;
const GUARDIAN_MORE: f32 = 0.16;
/// How many come in a room alone, at the first and more for each room, and for each further hero the
/// share of that more.
const COME: f32 = 2.6;
const COME_MORE: f32 = 0.22;
const COME_MOST: f32 = 9.0;
const FOR_EACH: f32 = 0.2;
/// From which depths groups have elites and roles, and the chance of each.
const ELITES_FROM: u32 = 3;
const ROLES_FROM: u32 = 2;
const HAS_ELITE: f32 = 0.06;
const MORE_ELITE: f32 = 0.025;
const HAS_ROLE: f32 = 0.35;
/// The depths from which a room has one law, then two.
const ONE_LAW: u32 = 8;
const TWO_LAWS: u32 = 17;
/// The share of health of a second guardian.
const TWIN_HEALTH: f32 = 0.4;
/// Seconds after which a hurried guardian grows swift, and by how much in percent.
const HURRIED: f32 = 90.0;
const SWIFT: u32 = 25;
/// What knots hold, at the first room, and what each room adds.
const KNOT: f32 = 130.0;
const KNOT_MORE: f32 = 28.0;
pub const KNOTS: usize = 3;
/// Seconds to hold a place, and to stay standing.
pub const HOLD: f32 = 25.0;
pub const HOLD_REACH: f32 = 4.0;
pub const SURVIVE: f32 = 40.0;
/// Seconds between two groups while a goal goes on, and how many may stand at once for each hero.
const AGAIN: f32 = 11.0;
const CROWD: usize = 5;
/// How high a ledge those of the rooms jump up.
const STEP_UP: f32 = 1.25;
/// The part of the far goal that counts as reaching it.
pub const GOAL_REACH: f32 = 3.0;
/// The dice of what a run is made of.
const DICE: i32 = 977;

/// The kinds of the lands, mixed here as they are nowhere else.
const FOLK: [Dweller; 12] = [
    Dweller::Hollow, Dweller::Thistle, Dweller::Boulder, Dweller::Crane, Dweller::Ram, Dweller::Bell,
    Dweller::Scorpion, Dweller::Lizard, Dweller::Whirl, Dweller::Puffball, Dweller::Shellcap, Dweller::Glimmer,
];
const GUARDIANS: [Dweller; 4] = [Dweller::Elder, Dweller::Lion, Dweller::Mantis, Dweller::Moth];
/// What a guardian of the Roots may come with.
const HARDSHIPS: [Hardship; 7] = [Hardship::Swift, Hardship::Hurried, Hardship::NoSpells, Hardship::NoHelp, Hardship::Twin, Hardship::Thirst, Hardship::Still];
/// What holds in the deeper rooms.
const LAWS: [Law; 6] = [Law::Chill, Law::Briar, Law::Squall, Law::Burst, Law::Restless, Law::Still];

/// What a player asks of the Roots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Ask {
    /// Go down, in the run of this number, with all who are near.
    Enter(u32),
    /// Follow those who are already down, at the next room.
    Join,
    /// One of the three gifts.
    Pick(u8),
    /// Go home with what was found, after a guardian.
    Leave,
}

/// What a room asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Task {
    Clear,
    /// Break the knots while hunted.
    Knots,
    /// Stay in the ring until it is full.
    Hold { held: f32 },
    /// Fell the one marked.
    Hunt,
    Survive { left: f32 },
    /// Get to the far end.
    Cross,
    Guardian,
}

impl Task {
    /// The same room asks the same of anyone with the same number.
    pub fn of(number: u32, depth: u32) -> Task {
        let shape = Shape::of(number, depth);
        let among: &[Task] = match shape {
            Shape::Hall => &[Task::Guardian],
            _ if depth <= 1 => &[Task::Clear],
            Shape::Nest => &[Task::Knots, Task::Survive { left: SURVIVE }, Task::Hunt, Task::Clear],
            Shape::Flood => &[Task::Hunt, Task::Hold { held: 0.0 }, Task::Knots, Task::Clear],
            Shape::Shaft => &[Task::Cross, Task::Hold { held: 0.0 }, Task::Clear],
            Shape::Bridge => &[Task::Cross, Task::Hold { held: 0.0 }, Task::Survive { left: SURVIVE }],
            Shape::Hollow => &[Task::Cross, Task::Knots],
        };
        among[(hash(number as i32, depth as i32, DICE) * among.len() as f32) as usize % among.len()]
    }
}

/// Where a run is in its room.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    Fight,
    /// The room is done: everyone takes a gift, with this many seconds left.
    Choose(f32),
    /// On the way to the next one.
    Descend(f32),
}

/// The run being played.
#[derive(Clone, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub number: u32,
    pub depth: u32,
    pub task: Task,
    pub stage: Stage,
    /// Seconds since the run began, and in this room.
    pub time: f32,
    pub age: f32,
    /// Who is down there, by their number, and who waits to follow at the next room.
    pub heroes: Vec<u8>,
    pub joining: Vec<u8>,
    /// The hardships of its guardian, as in a trial.
    pub hardships: u8,
    /// How many have come in this room, seconds since the last ones, and seconds all have lain.
    come: u32,
    since: f32,
    lost: f32,
}

impl Run {
    /// A run that is about to go into the room of this depth, with those of these numbers.
    pub fn before(number: u32, depth: u32, joining: Vec<u8>) -> Run {
        Run { number, depth: depth.saturating_sub(1), task: Task::Clear, stage: Stage::Descend(0.0), time: 0.0, age: 0.0, heroes: Vec::new(), joining, hardships: 0, come: 0, since: 0.0, lost: 0.0 }
    }

    pub fn has(&self, hardship: Hardship) -> bool {
        self.stage == Stage::Fight && self.hardships & hardship.bit() != 0
    }

    /// Whether the run may be left now: after a guardian.
    pub fn may_leave(&self) -> bool {
        matches!(self.stage, Stage::Choose(_)) && self.depth.is_multiple_of(GUARDIAN_EVERY)
    }

    /// The laws of this room.
    pub fn laws(&self) -> Laws {
        let many = if self.depth >= TWO_LAWS { 2 } else if self.depth >= ONE_LAW { 1 } else { 0 };
        let first = (hash(self.number as i32, self.depth as i32, DICE + 1) * LAWS.len() as f32) as usize;
        let mut laws = (0..many).fold(Laws::default(), |laws, i| laws.with(LAWS[(first + i * 3) % LAWS.len()]));
        if self.hardships & Hardship::Thirst.bit() != 0 {
            laws = laws.with(Law::Thirst);
        }
        if self.hardships & Hardship::Still.bit() != 0 {
            laws = laws.with(Law::Still);
        }
        laws
    }

    /// The room as it stands.
    pub fn room(&self) -> Room {
        let mut room = Room::new(self.number, self.depth);
        room.laws = self.laws();
        room
    }
}

/// The one run that may be played at a time, as all are told of it.
#[derive(Resource, Clone, Default, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Delve {
    pub run: Option<Run>,
}

/// What one of a run did, for the board at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Row {
    pub seat: u8,
    pub kills: u16,
    pub dealt: u32,
    pub helped: u8,
    pub falls: u8,
    pub found: u8,
}

/// A run is over for one hero.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Ended {
    pub who: Entity,
    pub number: u32,
    pub depth: u32,
    pub seconds: f32,
    /// All were down. Else they left.
    pub lost: bool,
    pub rows: [Option<Row>; 4],
}

/// What a hero in a run has, and did. Never saved: it is gone with the run.
#[derive(Component, Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Delver {
    /// How many times each gift was taken, in the order of `Boon::ALL`.
    pub boons: [u8; Boon::ALL.len()],
    /// The three gifts to choose from, until one is taken.
    pub offer: Option<[Boon; 3]>,
    pub row: Row,
    /// What was had at the way in: the empty flasks and the sap, given back at the end.
    pub kept: (u8, f32),
    #[serde(skip)]
    pub(crate) state: gifts::State,
}

/// The deepest a hero has been. Theirs to keep.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Deepest(pub u32);

/// What each of a run has, by their seat, kept by who decides for whoever loses the line and
/// comes back.
#[derive(Resource, Default)]
pub struct Stash(BTreeMap<u8, Delver>);

/// Whatever belongs to a room, and goes with it.
#[derive(Component)]
pub struct Deep;

/// A knot of the roots, to be broken.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Knot {
    pub at: Vec3,
}

/// The one a hunt is for.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Prey;

/// Where the way down opens: at the way in of the First Tree.
pub fn mouth(place: &Place) -> Option<Vec3> {
    let first = place.0.terrain.first_tree();
    let last = place.0.terrain.last();
    let at = last.at(sylva_worldgen::first_tree::WAY_IN + MOUTH_OUT, -MOUTH_ASIDE);
    let _ = place.0.site(first)?;
    Some(sylva_worldgen::first_tree::ground_at(&place.0.terrain, at))
}

/// Where the mouth is, whether or not its region is known yet.
pub fn mouth_of(terrain: &sylva_worldgen::Terrain) -> Vec3 {
    let at = terrain.last().at(sylva_worldgen::first_tree::WAY_IN + MOUTH_OUT, -MOUTH_ASIDE);
    sylva_worldgen::first_tree::ground_at(terrain, at)
}

/// Whether the way down is open in this world: the Gardener was beaten.
pub fn open(place: &Place, regions: &Regions) -> bool {
    regions.tamed.contains(&place.0.terrain.first_tree())
}

/// Lays the room of the run in the world, or takes it away. The guest of a game does this too, to
/// walk in it.
pub fn lay(delve: Res<Delve>, mut place: ResMut<Place>) {
    let want = delve.run.as_ref().map(|run| {
        let room = run.room();
        (room.shape, room.salt, room.laws)
    });
    if place.0.room().map(|room| (room.shape, room.salt, room.laws)) == want {
        return;
    }
    // Not a change of the land: nothing that waits for one has to look again.
    let place = place.bypass_change_detection();
    place.0.lay_room(delve.run.as_ref().map(Run::room));
}

pub(crate) fn plugin(app: &mut App) {
    use crate::{SimSystems, fight, foe, movement, newspells, risk, spell, wild};
    app.init_resource::<Delve>()
        .init_resource::<Stash>()
        .add_message::<Ended>()
        .add_systems(FixedUpdate, (command, lay).chain().before(wild::follow).in_set(SimSystems))
        .add_systems(FixedUpdate, (spawn, adopt).chain().after(wild::reach).before(foe::think).in_set(SimSystems))
        .add_systems(FixedUpdate, hinder.after(foe::think).before(risk::revive).in_set(SimSystems))
        .add_systems(FixedUpdate, (gifts::sustain.before(fight::act), gifts::react.after(spell::resolve).after(spell::dodge).after(newspells::spring).before(crate::loot::leave)).in_set(SimSystems))
        .add_systems(FixedUpdate, stay.after(risk::fall).before(fight::fall_and_return).in_set(SimSystems))
        .add_systems(FixedUpdate, (hold_still, progress).chain().after(movement::step).in_set(SimSystems));
}

type Heroes<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Player, &'static mut Body, &'static mut Intent, &'static mut Vitals, &'static mut Flasks, &'static mut Fighter, Option<&'static mut Delver>, &'static mut Deepest),
    Without<Foe>,
>;

/// The places heroes arrive at, side by side.
fn arrival(room: &Room, which: usize) -> Vec3 {
    let p = room.entry() + Vec2::new([0.0, 1.4, -1.4, 2.8][which % 4], 0.0);
    roots::at(p, room.floor(p) + 0.05)
}

/// Takes what was asked: going down, following, a gift, or going home.
#[allow(clippy::too_many_arguments)]
pub(crate) fn command(
    mut commands: Commands,
    place: Res<Place>,
    regions: Res<Regions>,
    mut delve: ResMut<Delve>,
    mut heroes: Heroes,
    mut ended: MessageWriter<Ended>,
    deep: Query<Entity, With<Deep>>,
) {
    let asks: Vec<(Entity, u8, Vec3, bool, Ask)> = heroes
        .iter_mut()
        .filter_map(|(who, player, body, mut intent, vitals, ..)| intent.roots.take().map(|ask| (who, player.0, body.at, vitals.is_down(), ask)))
        .collect();
    for (who, seat, at, down, ask) in asks {
        let at_mouth = !down && !roots::within(at.xz()) && at.distance(mouth_of(&place.0.terrain)) < MOUTH_REACH;
        match (ask, &mut delve.run) {
            (Ask::Enter(number), None) if at_mouth && open(&place, &regions) => {
                let taking: Vec<u8> = heroes.iter().filter(|(_, _, body, _, vitals, ..)| !vitals.is_down() && body.at.distance(at) <= NEAR).map(|(_, player, ..)| player.0).collect();
                // The first room is entered at once.
                delve.run = Some(Run::before(number, 1, taking));
            }
            (Ask::Join, Some(run)) if at_mouth && !run.heroes.contains(&seat) && !run.joining.contains(&seat) => run.joining.push(seat),
            (Ask::Pick(which), Some(run)) if matches!(run.stage, Stage::Choose(_)) => {
                if let Ok((.., Some(mut delver), _)) = heroes.get_mut(who)
                    && let Some(offer) = delver.offer
                    && let Some(boon) = offer.get(which as usize).copied()
                {
                    delver.take(boon);
                }
            }
            (Ask::Leave, Some(run)) if run.may_leave() && run.heroes.contains(&seat) => {
                let rows = rows(run, &heroes);
                let (number, depth, seconds) = (run.number, run.depth, run.time);
                run.heroes.retain(|other| *other != seat);
                ended.write(Ended { who, number, depth, seconds, lost: false, rows });
                go_home(&mut commands, who, &place, &mut heroes);
                if run.heroes.is_empty() {
                    delve.run = None;
                    deep.iter().for_each(|entity| commands.entity(entity).despawn());
                }
            }
            _ => {}
        }
    }
}

fn rows(run: &Run, heroes: &Heroes) -> [Option<Row>; 4] {
    let mut rows = [None; 4];
    let mut seats = run.heroes.clone();
    seats.sort_unstable();
    for (slot, seat) in rows.iter_mut().zip(seats) {
        *slot = heroes.iter().find(|(_, player, ..)| player.0 == seat).and_then(|(.., delver, _)| delver.map(|delver| Row { seat, ..delver.row }));
    }
    rows
}

/// Back at the way in, whole, with what was had there and what was found.
fn go_home(commands: &mut Commands, who: Entity, place: &Place, heroes: &mut Heroes) {
    let Ok((_, player, mut body, _, mut vitals, mut flasks, mut fighter, delver, _)) = heroes.get_mut(who) else { return };
    let beside = place.0.terrain.last().axis.perp() * (player.0 as f32 - 1.5) * 1.4;
    let mouth = mouth_of(&place.0.terrain);
    let at = mouth.xz() + beside + place.0.terrain.last().axis * RETURNS;
    let at = Vec3::new(at.x, place.0.terrain.surface(at.x, at.y), at.y);
    *body = Body::new(at);
    (fighter.swing, fighter.flinch, fighter.held, fighter.bleeds, fighter.boons) = (None, 0.0, 0.0, 0.0, Default::default());
    if let Some(delver) = delver {
        (flasks.used, vitals.sap) = delver.kept;
    }
    flasks.drinking = None;
    flasks.fell = None;
    (vitals.health, vitals.down, vitals.arriving) = (vitals.health_most, 0.0, ARRIVAL);
    vitals.return_to(at);
    commands.entity(who).remove::<Delver>();
}

/// How the guardian of a depth is hard: one hardship of the trials, two from the fourth on.
fn hardships(number: u32, depth: u32, heroes: usize) -> u8 {
    if !depth.is_multiple_of(GUARDIAN_EVERY) || depth == 0 {
        return 0;
    }
    let many = if depth >= 4 * GUARDIAN_EVERY { 2 } else { 1 };
    let first = (hash(number as i32, depth as i32, DICE + 2) * HARDSHIPS.len() as f32) as usize;
    (0..many).fold(0, |all, i| {
        let mut hardship = HARDSHIPS[(first + i * 3) % HARDSHIPS.len()];
        // Alone there is nobody to help up.
        if hardship == Hardship::NoHelp && heroes < 2 {
            hardship = Hardship::Swift;
        }
        all | hardship.bit()
    })
}

/// What one more group is made of. All from the number of the run.
struct Group<'a> {
    room: &'a Room,
    run: &'a Run,
    heroes: usize,
}

impl Group<'_> {
    fn roll(&self, what: u32, which: u32) -> f32 {
        hash(self.run.number.wrapping_add(what * 7919) as i32, (self.run.depth * 101 + which) as i32, DICE + 3)
    }

    /// The three kinds of this room.
    fn kind(&self, which: u32) -> Dweller {
        let first = (self.roll(1, 0) * FOLK.len() as f32) as usize;
        let step = [1, 5, 7, 11][(self.roll(2, 0) * 4.0) as usize % 4];
        FOLK[(first + (which % 3) as usize * step) % FOLK.len()]
    }

    fn many(&self, share: f32) -> usize {
        let alone = (COME + COME_MORE * self.run.depth as f32).min(COME_MOST);
        (alone * (1.0 + FOR_EACH * (self.heroes - 1) as f32) * share).round().max(1.0) as usize
    }

    /// Sends a group into the room, at `places`.
    fn send(&self, commands: &mut Commands, count: usize, from: u32) {
        let places = self.room.places(from.wrapping_add(31), count);
        let depth = self.run.depth;
        for (i, p) in places.into_iter().enumerate() {
            let which = from * 16 + i as u32;
            let kind = self.kind(which);
            let at = roots::at(p, self.room.floor(p));
            let dice = self.run.number.wrapping_mul(2246822519).wrapping_add(depth * 977 + which) | 1;
            let mut spawned = one(commands, kind, at, dice, self.room.entry());
            let elite = depth >= ELITES_FROM && self.roll(3, which) < HAS_ELITE + MORE_ELITE * (depth - ELITES_FROM) as f32;
            if elite && let Some(elite) = Elite::of(kind) {
                spawned.insert(elite);
            } else if depth >= ROLES_FROM && i == 0 && self.roll(4, which) < HAS_ROLE && count > 1 {
                spawned.insert([Role::Shield, Role::Mender, Role::Caller][(self.roll(5, which) * 3.0) as usize % 3]);
            }
            spawned.insert(Band(u32::MAX - (depth * 64 + from)));
        }
    }
}

/// One who hunts from the start, facing the way in.
fn one<'a>(commands: &'a mut Commands, kind: Dweller, at: Vec3, dice: u32, entry: Vec2) -> EntityCommands<'a> {
    let towards = roots::ORIGIN + entry - at.xz();
    let mut brain = Brain::new(at, dice);
    brain.mood = Mood::Hunt;
    let mut spawned = commands.spawn(foe(kind, at, dice));
    spawned.insert((brain, Body { yaw: crate::movement::heading(towards), ..Body::new(at) }));
    spawned
}

/// Sends those of the room, group after group, and its knots and guardian.
pub(crate) fn spawn(
    mut commands: Commands,
    time: Res<Time>,
    mut delve: ResMut<Delve>,
    alive: Query<(&Vitals, Has<Knot>), With<Deep>>,
) {
    let dt = time.delta_secs();
    let Some(run) = delve.run.as_mut().filter(|run| run.stage == Stage::Fight) else { return };
    run.since += dt;
    let room = run.room();
    let heroes = run.heroes.len().max(1);
    let standing = alive.iter().filter(|(vitals, knot)| !knot && !vitals.is_down()).count();
    let first = run.come == 0;
    let mut send = None;
    match run.task {
        Task::Clear | Task::Cross => {
            // A second group when the first is nearly done.
            if first || run.come == 1 && run.task == Task::Clear && (standing <= heroes || run.since > 2.0 * AGAIN) {
                send = Some(if run.task == Task::Cross { 0.9 } else { 0.7 });
            }
        }
        Task::Hunt => {
            if first {
                send = Some(0.8);
            }
        }
        Task::Knots | Task::Hold { .. } | Task::Survive { .. } => {
            if first || (run.since > AGAIN || standing == 0 && run.since > 2.0) && standing < CROWD * heroes {
                send = Some(if first { 0.7 } else { 0.5 });
            }
        }
        Task::Guardian => {}
    }
    let group = Group { room: &room, run, heroes };
    if first {
        match run.task {
            Task::Knots => {
                for (i, p) in room.places(5, KNOTS).into_iter().enumerate() {
                    let at = roots::at(p, room.floor(p));
                    let hp = ((KNOT + KNOT_MORE * run.depth as f32) * (1.0 + 0.25 * (heroes - 1) as f32)).round();
                    let mut fighter = Fighter::new(Side::Foes).tough(true);
                    fighter.balance.firm = f32::MAX;
                    commands.spawn((Knot { at }, Deep, Body { yaw: i as f32 * 2.1, ..Body::new(at) }, crate::Gait { walk: 0.0, run: 0.0, turn: 0.0, radius: 0.75 }, Arms::new(crate::arms::Weapon::Claws), fighter, Vitals::foe(at, hp, f32::INFINITY)));
                }
            }
            Task::Hunt => {
                let kind = (0..3).map(|i| group.kind(i)).find(|kind| Elite::of(*kind).is_some()).unwrap_or(Dweller::Thistle);
                let p = room.goal();
                let at = roots::at(p, room.floor(p));
                let mut spawned = one(&mut commands, kind, at, run.number | 1, room.entry());
                spawned.insert((Elite::of(kind).expect("it was chosen for that"), Prey));
            }
            Task::Guardian => {
                let which = (run.depth / GUARDIAN_EVERY - 1) as usize + (group.roll(6, 0) * 4.0) as usize;
                let kind = GUARDIANS[which % GUARDIANS.len()];
                let p = room.goal();
                let at = roots::at(p, room.floor(p));
                one(&mut commands, kind, at, run.number.wrapping_add(run.depth) | 1, room.entry());
                if run.hardships & Hardship::Twin.bit() != 0 {
                    let p = p + Vec2::new(5.0, 1.0);
                    let at = roots::at(p, room.floor(p));
                    one(&mut commands, kind, at, run.number.wrapping_add(99) | 1, room.entry()).insert(crate::laws::Twin);
                }
            }
            _ => {}
        }
    }
    if let Some(share) = send {
        group.send(&mut commands, group.many(share), run.come);
        run.since = 0.0;
    }
    if first || send.is_some() {
        run.come += 1;
    }
}

/// Makes all who are in the room as strong as its depth asks: those sent, and those they call.
#[allow(clippy::type_complexity)]
pub(crate) fn adopt(
    mut commands: Commands,
    delve: Res<Delve>,
    mut new: Query<(Entity, &Foe, &Body, &mut Vitals, &mut Arms, Has<crate::laws::Twin>), Without<Deep>>,
) {
    let Some(run) = &delve.run else { return };
    let deep = run.depth.saturating_sub(1) as f32;
    for (entity, Foe(kind), body, mut vitals, mut arms, twin) in &mut new {
        if !roots::within(body.at.xz()) {
            continue;
        }
        let hardy = if kind.guards() {
            let which = (run.depth / GUARDIAN_EVERY).saturating_sub(1) as f32;
            (GUARDIAN_HEALTH + GUARDIAN_MORE * which) * (1.0 + 0.08 * deep) * if twin { TWIN_HEALTH } else { 1.0 }
        } else {
            HARDY + HARDIER * deep + HARDEST * deep * deep
        };
        *vitals = Vitals::foe(body.at, (health(*kind) * hardy).round(), f32::INFINITY);
        arms.gear.power += (FIERCE + FIERCER * deep + FIERCEST * deep * deep).round() as u32;
        commands.entity(entity).insert(Deep);
    }
}

/// What the hardships of a guardian take from the heroes, and give to it. Those of the rooms also
/// jump up a ledge here, which they never have to in the lands.
pub(crate) fn hinder(
    delve: Res<Delve>,
    place: Res<Place>,
    mut climbers: Query<(&Body, &mut Intent), (With<Deep>, Without<Player>)>,
    mut heroes: Query<(&Player, &mut Intent, &mut Flasks), Without<Foe>>,
    mut guardians: Query<(&Foe, &mut Arms), With<Deep>>,
) {
    let Some(run) = &delve.run else { return };
    for (body, mut intent) in &mut climbers {
        if body.grounded && intent.walk != Vec2::ZERO {
            let ahead = body.at.xz() + intent.walk.normalize_or_zero() * 0.9;
            let rise = place.0.floor(ahead.x, ahead.y, body.at.y + STEP_UP) - body.at.y;
            intent.jump |= rise > 0.4 && rise <= STEP_UP;
            intent.jump_held = intent.jump;
        }
    }
    for (player, mut intent, mut flasks) in &mut heroes {
        if !run.heroes.contains(&player.0) {
            continue;
        }
        if run.has(Hardship::NoSpells) {
            intent.cast = None;
        }
        if run.has(Hardship::NoHelp) {
            flasks.helping = None;
        }
        // Nothing is planted, asked of a tree or travelled to from down here.
        (intent.grow, intent.travel, intent.trial, intent.toss) = (None, None, None, None);
    }
    let swift = run.has(Hardship::Swift) || run.has(Hardship::Hurried) && run.age > HURRIED;
    if swift {
        for (Foe(kind), mut arms) in &mut guardians {
            if kind.guards() && arms.gear.temper.is_none() {
                arms.gear.temper = Some((crate::arms::Temper::Swift, SWIFT));
            }
        }
    }
}

/// The fallen wait where they lie, and nothing of theirs is left behind. Whoever falls into a chasm
/// comes back to where they stood, hurt: an enemy does not.
pub(crate) fn stay(
    delve: Res<Delve>,
    mut heroes: Query<(&Player, &mut Body, &mut Vitals, &mut Flasks, &mut Fighter, &mut Delver), Without<Foe>>,
    mut others: Query<(&mut Body, &mut Vitals), (With<Deep>, Without<Player>)>,
) {
    let Some(run) = &delve.run else { return };
    let lost = BASE + PIT * 0.5;
    for (player, mut body, mut vitals, mut flasks, mut fighter, mut delver) in &mut heroes {
        if !run.heroes.contains(&player.0) {
            continue;
        }
        if body.grounded && roots::within(body.at.xz()) && aloft(&run.room(), body.at) {
            back_in(&run.room(), &mut body);
        }
        flasks.fell = None;
        if vitals.is_down() {
            vitals.wait(f32::INFINITY);
            if !delver.state.down {
                delver.bypass_change_detection().state.down = true;
                delver.row.falls = delver.row.falls.saturating_add(1);
            }
            continue;
        }
        delver.bypass_change_detection().state.down = false;
        if body.at.y < lost && !body.gliding || body.at.y < BASE + PIT + 1.0 {
            let firm = if roots::within(body.firm.xz()) && body.firm.y > lost { body.firm } else { roots::at(run.room().entry(), 0.0) };
            *body = Body { yaw: body.yaw, ..Body::new(firm) };
            (fighter.swing, fighter.flight) = (None, None);
            vitals.health = (vitals.health - vitals.health_most * FALLS).max(1.0);
            vitals.arriving = ARRIVAL;
        }
    }
    let room = run.room();
    for (mut body, mut vitals) in &mut others {
        if body.at.y < lost {
            vitals.health = 0.0;
            continue;
        }
        if body.grounded && aloft(&room, body.at) {
            back_in(&room, &mut body);
        }
    }
}

/// Thrown up on a wall where nobody could reach it.
fn aloft(room: &Room, at: Vec3) -> bool {
    at.y > BASE + WALL - 1.0 || !room.inside(at.xz() - roots::ORIGIN)
}

/// Drops back into the room.
fn back_in(room: &Room, body: &mut Body) {
    let back = (body.at.xz() - roots::ORIGIN) * 0.8;
    let back = if room.floor(back) < WALL - 1.0 && room.floor(back) > PIT + 1.0 { back } else { room.goal() };
    *body = Body { yaw: body.yaw, ..Body::new(roots::at(back, room.floor(back))) };
}

/// Knots do not move, however they are struck, and remember firm ground for the heroes: not the
/// edge of a chasm.
pub(crate) fn hold_still(
    delve: Res<Delve>,
    place: Res<Place>,
    mut knots: Query<(&Knot, &mut Body, &mut Fighter), Without<Player>>,
    mut heroes: Query<&mut Body, With<Player>>,
) {
    for (knot, mut body, mut fighter) in &mut knots {
        (body.at, body.before, body.shove, body.velocity) = (knot.at, knot.at, Vec2::ZERO, Vec3::ZERO);
        (fighter.held, fighter.chill, fighter.bleeds, fighter.flinch) = (0.0, 0.0, 0.0, 0.0);
    }
    if delve.run.is_none() {
        return;
    }
    for mut body in &mut heroes {
        if !body.grounded || !roots::within(body.at.xz()) {
            continue;
        }
        let level = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(|way| {
            let p = body.at.xz() + way * 0.9;
            (place.0.floor(p.x, p.y, body.at.y) - body.at.y).abs() < 1.1
        });
        if level {
            body.firm = body.at;
        }
    }
}

/// The room's goal, the end of it, the gifts, the next one, and the end of the run.
#[allow(clippy::too_many_arguments)]
pub(crate) fn progress(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut delve: ResMut<Delve>,
    mut regions: ResMut<Regions>,
    mut luck: ResMut<Luck>,
    mut heroes: Heroes,
    mut arms: Query<&mut Arms, With<Player>>,
    mut foes: Query<(Entity, &mut Vitals, Has<Knot>, Has<Prey>, Option<&Foe>), (With<Deep>, Without<Player>)>,
    deep: Query<Entity, With<Deep>>,
    mut ended: MessageWriter<Ended>,
    mut found: MessageWriter<Picked>,
    mut stash: ResMut<Stash>,
) {
    let dt = time.delta_secs();
    let Some(mut run) = delve.run.clone() else {
        stash.0 = Default::default();
        // Who lost the line down there and came back once it was over: at the way in.
        let left: Vec<Entity> = heroes.iter().filter(|(_, _, body, ..)| roots::within(body.at.xz())).map(|(who, ..)| who).collect();
        for who in left {
            go_home(&mut commands, who, &place, &mut heroes);
        }
        return;
    };
    // What each has is kept, and handed back to whoever comes again.
    for (who, player, .., delver, _) in &heroes {
        match delver {
            Some(delver) if run.heroes.contains(&player.0) => {
                stash.0.insert(player.0, delver.clone());
            }
            None if run.heroes.contains(&player.0) => {
                commands.entity(who).insert(stash.0.get(&player.0).cloned().unwrap_or_default());
            }
            _ => {}
        }
    }
    run.time += dt;
    run.age += dt;
    // Those who left the game are not waited for.
    let present: Vec<(u8, bool, Vec3, bool)> = heroes.iter().filter(|(_, player, ..)| run.heroes.contains(&player.0)).map(|(_, player, body, _, vitals, ..)| (player.0, vitals.is_down(), body.at, body.grounded)).collect();
    let entering = run.depth == 0;
    if !entering {
        // All down, or nobody left.
        run.lost = if present.iter().all(|(_, down, ..)| *down) { run.lost + dt } else { 0.0 };
        if run.lost > LOST_AFTER {
            let rows = rows(&run, &heroes);
            let gone: Vec<Entity> = heroes.iter().filter(|(_, player, ..)| run.heroes.contains(&player.0)).map(|(who, ..)| who).collect();
            for who in gone {
                ended.write(Ended { who, number: run.number, depth: run.depth, seconds: run.time, lost: true, rows });
                go_home(&mut commands, who, &place, &mut heroes);
            }
            deep.iter().for_each(|entity| commands.entity(entity).despawn());
            delve.run = None;
            return;
        }
        // Whoever came back to the game, at the way in or nowhere, comes down again.
        let room = run.room();
        for (_, player, mut body, _, mut vitals, ..) in &mut heroes {
            if run.heroes.contains(&player.0) && !roots::within(body.at.xz()) {
                *body = Body::new(arrival(&room, player.0 as usize));
                vitals.arriving = ARRIVAL;
            }
        }
    }
    // Whoever is in the rooms without being of the run is brought home.
    let strays: Vec<Entity> = heroes.iter().filter(|(_, player, body, ..)| roots::within(body.at.xz()) && !run.heroes.contains(&player.0)).map(|(who, ..)| who).collect();
    for who in strays {
        go_home(&mut commands, who, &place, &mut heroes);
    }
    match run.stage {
        Stage::Fight => {
            let inside = |at: Vec3, p: Vec2| at.xz().distance(roots::ORIGIN + p) < HOLD_REACH;
            let room = run.room();
            let up = || present.iter().filter(|(_, down, ..)| !down);
            let standing = foes.iter().filter(|(_, vitals, knot, ..)| !knot && !vitals.is_down()).count();
            let done = match &mut run.task {
                Task::Clear => run.come >= 2 && standing == 0 && run.since > 1.0,
                Task::Knots => run.come > 0 && run.age > 1.0 && foes.iter().all(|(_, vitals, knot, ..)| !knot || vitals.is_down()),
                Task::Hunt => run.come > 0 && run.age > 1.0 && foes.iter().all(|(_, vitals, _, prey, _)| !prey || vitals.is_down()),
                Task::Hold { held } => {
                    let there = up().any(|(_, _, at, _)| inside(*at, room.goal()));
                    *held = if there { *held + dt } else { (*held - dt * 0.5).max(0.0) };
                    *held >= HOLD
                }
                Task::Survive { left } => {
                    *left = (*left - dt).max(0.0);
                    *left == 0.0
                }
                Task::Cross => up().any(|(_, _, at, grounded)| *grounded && at.xz().distance(roots::ORIGIN + room.goal()) < GOAL_REACH && at.y > BASE + room.floor(room.goal()) - 0.5),
                // Told apart from those it calls by its kind.
                Task::Guardian => run.come > 0 && run.age > 1.0 && foes.iter().filter(|(.., foe)| foe.is_some_and(|foe| foe.0.guards())).all(|(_, vitals, ..)| vitals.is_down()),
            };
            if done {
                // What is left crumbles.
                for (_, mut vitals, ..) in &mut foes {
                    vitals.health = 0.0;
                }
                let paid = run.depth.is_multiple_of(GUARDIAN_EVERY);
                let order = run.heroes.clone();
                for (who, player, body, _, mut vitals, _, mut fighter, delver, mut deepest) in &mut heroes {
                    let Some(index) = order.iter().position(|seat| *seat == player.0) else { continue };
                    let Some(mut delver) = delver else { continue };
                    deepest.0 = deepest.0.max(run.depth);
                    if vitals.is_down() {
                        // Nobody is left behind.
                        (vitals.health, vitals.down, vitals.arriving) = (vitals.health_most * RISES, 0.0, ARRIVAL);
                        *fighter = Fighter::new(fighter.side);
                    } else {
                        vitals.health = (vitals.health + vitals.health_most * MENDS).min(vitals.health_most);
                    }
                    delver.offer = Some(gifts::offer(run.number, run.depth, index, &delver));
                    if paid && let Ok(mut arms) = arms.get_mut(who) {
                        pay(&mut commands, &place, who, *player, &mut arms, &mut luck, run.depth, body.at, &mut found);
                        delver.row.found = delver.row.found.saturating_add(1);
                    }
                }
                regions.deepest = regions.deepest.max(run.depth);
                run.stage = Stage::Choose(CHOOSE);
            }
        }
        Stage::Choose(left) => {
            let left = left - dt;
            let mut waiting = 0;
            for (_, player, _, _, _, _, _, delver, _) in &mut heroes {
                let Some(mut delver) = delver else { continue };
                let Some(offer) = delver.offer.filter(|_| run.heroes.contains(&player.0)) else { continue };
                if left <= 0.0 {
                    // One is taken at random.
                    let which = (hash(run.number as i32 + player.0 as i32, run.depth as i32 + (run.time * 60.0) as i32, DICE + 4) * 3.0) as usize % 3;
                    delver.take(offer[which]);
                } else {
                    waiting += 1;
                }
            }
            run.stage = if left <= 0.0 || waiting == 0 { Stage::Descend(DESCEND) } else { Stage::Choose(left) };
        }
        Stage::Descend(left) if left - dt > 0.0 => run.stage = Stage::Descend(left - dt),
        Stage::Descend(_) => {
            deep.iter().for_each(|entity| commands.entity(entity).despawn());
            let joining = std::mem::take(&mut run.joining);
            // The newcomers: what they had at the way in is kept for them.
            for (who, player, _, _, vitals, flasks, ..) in &mut heroes {
                if joining.contains(&player.0) {
                    run.heroes.push(player.0);
                    commands.entity(who).insert(Delver { kept: (flasks.used, vitals.sap), row: Row { seat: player.0, ..Row::default() }, ..Delver::default() });
                }
            }
            run.depth += 1;
            run.task = Task::of(run.number, run.depth);
            run.hardships = hardships(run.number, run.depth, run.heroes.len());
            (run.age, run.come, run.since, run.lost) = (0.0, 0, 0.0, 0.0);
            run.stage = Stage::Fight;
            let room = run.room();
            let order = run.heroes.clone();
            for (_, player, mut body, mut intent, mut vitals, mut flasks, mut fighter, _, mut deepest) in &mut heroes {
                let Some(index) = order.iter().position(|seat| *seat == player.0) else { continue };
                deepest.0 = deepest.0.max(run.depth);
                let at = arrival(&room, index);
                *body = Body { yaw: 0.0, ..Body::new(at) };
                (fighter.swing, fighter.flight, fighter.bleeds, fighter.held) = (None, None, 0.0, 0.0);
                intent.face = None;
                vitals.arriving = ARRIVAL;
                flasks.drinking = None;
            }
            regions.deepest = regions.deepest.max(run.depth);
            if order.is_empty() {
                delve.run = None;
                return;
            }
        }
    }
    delve.run = Some(run);
}

/// A guardian pays each hero a weapon or a piece of clothing, better with depth.
#[allow(clippy::too_many_arguments)]
fn pay(commands: &mut Commands, place: &Place, who: Entity, player: Player, arms: &mut Arms, luck: &mut Luck, depth: u32, at: Vec3, found: &mut MessageWriter<Picked>) {
    let which = depth / GUARDIAN_EVERY;
    let rare = (0.15 + 0.2 * which as f32).min(1.0);
    let luck = luck.of(player);
    let gift = if luck.below(3) == 0 {
        let wears = Wear::ALL;
        let wear = wears[luck.below(wears.len())];
        Gift::Wear(luck.sew(wear, rare))
    } else {
        let mut gear = luck.find(rare, sylva_worldgen::first_tree::FAR_AWAY as u32);
        gear.kind = arms.weapon();
        gear.power = (gear.power + which.saturating_sub(1)).min(POWER_LIMIT);
        Gift::Gear(gear)
    };
    arms.bags = arms.bags.min(BAGS);
    if gift.fits(arms) {
        match gift {
            Gift::Gear(gear) => arms.bag.push(gear),
            Gift::Wear(piece) => arms.receive(piece),
            _ => {}
        }
        found.write(Picked { by: who, gift, at, new: false });
    } else {
        // No room for it: it waits at the way in until it is taken.
        let at = mouth_of(&place.0.terrain);
        commands.spawn(Fallen { owner: Some(player), stays: true, ..Fallen::new(gift, at) });
    }
}
