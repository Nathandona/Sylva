//! The Gardener, who keeps the First Tree and wants a garden where nothing changes: a colossus
//! made of a pruned tree. It fights in three phases, one for each of the three seeds planted most,
//! with hostile and announced versions of their spells. Its own garden can be turned against it:
//! whatever catches it leaves it open.
//!
//! Its own work is nine strokes (`Work`), each told on the ground before it lands and each with one
//! answer. An arm stuck in the gravel and, once its balance breaks, its mask can be struck
//! (`Weak`). In the last phase it roots itself in the middle and works with two strokes at once.

use crate::{
    Body, Gait, Intent, Place, Player,
    arms::{Arms, Attack, Seed, Seeds, Weapon},
    balance::REACTION,
    fight::{Fighter, Side, Struck, Vitals, Wound},
    foe::Foe,
    forest::{CLEARS, Tell, Turned},
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};
use sylva_worldgen::{
    Dweller, RegionId,
    first_tree::{ARENA, ARENA_AT, DOOR_AT, GARDEN, STAIR_HALF, ground_at},
    noise::hash,
};

/// Health for one hero, and what each further one adds. More heroes also mean more spells.
pub const HEALTH: f32 = 4200.0;
pub const PER_HERO: f32 = 2600.0;
/// Half the width of its skirt of roots: what a blade can reach.
pub const BODY: f32 = 2.2;
/// A hero this close to the middle of the garden wakes it. With nobody left in it, it starts over
/// after this long.
pub const WAKES: f32 = 14.0;
const FORGETS: f32 = 2.0;
/// Seconds of its awakening: the roots close, it turns, and nothing can be hurt yet.
pub const INTRO: f32 = 3.5;
/// The quiet between two phases, while it changes. Nothing can be hurt.
pub const PAUSE: f32 = 4.0;
/// Seconds its mask lies on the ground once its balance breaks.
pub const KNEELS: f32 = 5.0;
/// How long it stands open once its own garden caught it.
pub const STAGGER: f32 = 2.6;
/// It never walks further than this from the middle, nor closer to its prey.
const ROAMS: f32 = 8.0;
const KEEPS: f32 = 6.0;
/// Seconds between two spells, in each phase, for one hero. Each further hero takes a share off.
const EVERY: [f32; 3] = [11.0, 9.5, 9.0];
const HASTE: f32 = 0.12;
/// Seconds it waits after a stroke, in each phase, and what each further hero takes off.
const BREATH: [f32; 3] = [0.8, 0.55, 0.5];
/// No two announced blows land closer than this, so that each can be answered by itself.
pub const APART: f32 = 0.85;
/// Further than this the reach of its arms ends: it grabs, or throws.
const FAR: f32 = 11.0;
/// Seconds its prey must stay that far before it reaches out after it.
const PATIENCE: f32 = 1.2;

/// The shears: how far they cut and half the angle of the cut.
pub const SHEAR_REACH: f32 = 11.0;
pub const SHEAR_HALF: f32 = 1.7;
/// The two blades that shut on a place: half its length and half its width.
pub const SNAP: Vec2 = Vec2::new(3.5, 2.6);
/// The stab, and how long before it lands it stops following.
pub const STAB: f32 = 3.0;
const STAB_LOCKS: f32 = 0.6;
/// The arms reach this far for a stab or a snap.
const REACHES: f32 = 13.5;
/// The roots that burst around its feet, and the dark middle of the lamp's ring with its edge.
pub const FLARE: f32 = 6.0;
pub const LAMP: (f32, f32) = (5.5, 13.0);
/// The stamp: from how far the wave starts, how fast it runs and half how thick it is.
pub const WAVE_FROM: f32 = 2.5;
pub const WAVE_SPEED: f32 = 10.0;
const WAVE_HALF: f32 = 0.55;
/// The rake: metres from one furrow to the next, and half the width of each.
pub const RAKE_EVERY: f32 = 4.5;
pub const RAKE_HALF: f32 = 1.3;
/// The long reach: half its width.
pub const GRAB: f32 = 1.2;
const GRAB_PULLS: f32 = 16.0;
/// The pad it cuts from itself and bowls: its radius and speed. Sent back, it hurts it this much.
pub const BALL: f32 = 1.3;
const BALL_SPEED: f32 = 9.0;
pub const BOWLED: f32 = 190.0;

/// How long an arm stays stuck after a stab, and how much more a blow on it counts.
const ARM_SHARE: f32 = 1.5;
const MASK_SHARE: f32 = 1.8;
const ARM: f32 = 1.0;
const MASK: f32 = 1.1;
/// How much of what an arm or the mask takes fills the bar of balance.
const UNSTEADIES: f32 = 0.12;

/// Frost: a ring that closes. How wide, how long it warns, what it hurts and how long it holds.
/// One that caught nobody stays as a block of ice.
pub const PRISON: f32 = 2.6;
const PRISON_WARNS: f32 = 1.2;
const PRISON_HURTS: f32 = 18.0;
const PRISON_HOLDS: f32 = 1.1;
pub const BLOCK: f32 = 1.0;
const BLOCK_LASTS: f32 = 7.0;
/// Thorn: half the length of a wall of brambles, how close one touches it, its warning and life.
pub const WALL: f32 = 4.5;
pub const THICK: f32 = 0.8;
const WALL_WARNS: f32 = 0.95;
const WALL_LASTS: f32 = 5.0;
const WALL_HURTS: f32 = 10.0;
/// Bloom: a lotus that drinks. Health it takes each second and gives to the Gardener.
pub const LOTUS: f32 = 2.6;
const LOTUS_WARNS: f32 = 1.1;
const LOTUS_LASTS: f32 = 5.5;
const LOTUS_DRINKS: f32 = 9.0;
/// Ember: fire that falls. It hurts the Gardener too, and much more.
pub const FIRE: f32 = 3.0;
const FIRE_WARNS: f32 = 1.3;
const FIRE_HURTS: f32 = 26.0;
/// Gale: a whirl that crosses the garden. A push of the staff turns it back.
pub const WHIRL: f32 = 1.6;
const WHIRL_WARNS: f32 = 0.9;
const WHIRL_LASTS: f32 = 4.0;
const WHIRL_SPEED: f32 = 5.0;
const WHIRL_HURTS: f32 = 14.0;
/// What each way of turning the garden against it takes from it.
pub const SHATTERS: f32 = 140.0;
pub const SCORCHES: f32 = 120.0;
pub const TANGLES: f32 = 90.0;
pub const WILTS: f32 = 120.0;
pub const SLAMS: f32 = 110.0;
/// A block of ice shatters on a Gardener this close to it.
const SPLINTERS: f32 = 9.0;

/// The three seeds of the fight: the most planted first, ties to the most recent. With fewer than
/// three kinds planted, those found fill in, then they come again.
pub fn phases(regions: &Regions, found: Seeds, first: RegionId) -> [Seed; 3] {
    let order: Vec<Seed> = regions.in_order().filter(|(id, _)| *id != first).map(|(_, seed)| seed).collect();
    let mut planted: Vec<(Seed, usize, usize)> = Seed::ALL
        .into_iter()
        .filter_map(|seed| Some((seed, order.iter().filter(|other| **other == seed).count(), order.iter().rposition(|other| *other == seed)?)))
        .collect();
    planted.sort_by(|a, b| (b.1, b.2).cmp(&(a.1, a.2)));
    let mut seeds: Vec<Seed> = planted.into_iter().map(|(seed, ..)| seed).collect();
    let more: Vec<Seed> = Seed::ALL.into_iter().filter(|seed| found.has(*seed) && !seeds.contains(seed)).collect();
    seeds.extend(more);
    if seeds.is_empty() {
        seeds = vec![Seed::Frost, Seed::Ember, Seed::Gale];
    }
    std::array::from_fn(|i| seeds[i % seeds.len()])
}

/// The strokes of its own work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Work {
    /// The great shears cut low and wide: jump.
    Shear,
    /// The blades open on both sides of a place, then shut: roll out.
    Snap,
    /// A stab from high above that waits, then sticks in the ground: wait, then strike its arm.
    Stab,
    /// Roots burst around its feet: step out.
    Flare,
    /// Its roots stamp and a ring runs out over the garden: jump.
    Stamp,
    /// The rake is drawn over the whole garden in lines: stand between them.
    Rake,
    /// A long reach for whoever keeps away: step aside.
    Grab,
    /// A pad it cuts from itself and bowls: send it back, or get out of its way.
    Topiary,
    /// The lamp burns a ring: step in close.
    Lamp,
}

impl Work {
    pub const ALL: [Work; 9] = [Work::Shear, Work::Snap, Work::Stab, Work::Flare, Work::Stamp, Work::Rake, Work::Grab, Work::Topiary, Work::Lamp];

    /// Seconds it is told before it can hurt, then how long it can, then how long the Gardener
    /// takes to recover.
    pub fn times(self) -> (f32, f32, f32) {
        match self {
            Work::Shear => (1.1, 0.25, 1.4),
            Work::Snap => (1.2, 0.15, 1.3),
            Work::Stab => (1.6, 0.15, 2.4),
            Work::Flare => (1.0, 0.2, 1.2),
            Work::Stamp => (0.9, (GARDEN + 1.0 - WAVE_FROM) / WAVE_SPEED, 1.2),
            Work::Rake => (1.6, 0.2, 1.6),
            Work::Grab => (1.1, 0.15, 1.2),
            Work::Topiary => (0.9, 2.2, 1.2),
            Work::Lamp => (1.3, 0.2, 1.2),
        }
    }

    pub fn damage(self) -> f32 {
        match self {
            Work::Shear => 32.0,
            Work::Snap => 40.0,
            Work::Stab => 45.0,
            Work::Flare => 28.0,
            Work::Stamp => 24.0,
            Work::Rake => 30.0,
            Work::Grab => 30.0,
            Work::Topiary => 30.0,
            Work::Lamp => 30.0,
        }
    }

    /// The sign over its head.
    pub fn tell(self) -> Option<Tell> {
        match self {
            Work::Shear | Work::Stamp => Some(Tell::Sweep),
            Work::Stab => Some(Tell::Delayed),
            Work::Lamp => Some(Tell::Ring),
            _ => None,
        }
    }

    /// Whether a jump goes over it.
    pub fn low(self) -> bool {
        matches!(self, Work::Shear | Work::Stamp)
    }

    /// The last moment after it is told at which it can hurt.
    fn over(self) -> f32 {
        let (warns, lasts, _) = self.times();
        warns + lasts
    }
}

/// One stroke being played: told on the ground, then landing.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Stroke {
    pub work: Work,
    #[entities]
    pub by: Entity,
    /// Where it falls, or where it is aimed.
    pub at: Vec3,
    /// Where the Gardener stood when it began.
    pub from: Vec3,
    pub way: Vec2,
    pub age: f32,
    /// A bowled pad that was sent back.
    pub returned: bool,
    #[serde(skip)]
    struck: Vec<Entity>,
}

impl Stroke {
    pub fn new(work: Work, by: Entity, from: Vec3, at: Vec3, way: Vec2) -> Self {
        Self { work, by, at, from, way, age: 0.0, returned: false, struck: Vec::new() }
    }

    pub fn warning(&self) -> bool {
        self.age < self.work.times().0
    }

    /// How far into its warning, 0 to 1.
    pub fn warned(&self) -> f32 {
        (self.age / self.work.times().0).min(1.0)
    }

    /// Whether it can hurt right now.
    pub fn lands(&self) -> bool {
        !self.warning() && self.age < self.work.over()
    }

    pub fn done(&self) -> bool {
        self.age >= self.work.over() + self.work.times().2
    }

    /// How far out the ring of a stamp has run.
    pub fn wave(&self) -> f32 {
        WAVE_FROM + (self.age - self.work.times().0).max(0.0) * WAVE_SPEED
    }

    /// A bowled pad on its way: where it is and where it goes, for a blade that sends things back.
    pub fn rolling(&self) -> Option<(Vec2, Vec2)> {
        (self.work == Work::Topiary && self.lands() && !self.returned).then(|| (self.ball(), self.way))
    }

    /// Where the bowled pad is.
    pub fn ball(&self) -> Vec2 {
        self.at.xz() + self.way * (self.age - self.work.times().0).max(0.0) * BALL_SPEED
    }

    /// Whether this point of the ground is under it, for a hero so wide, while it lands.
    pub fn covers(&self, p: Vec2, room: f32) -> bool {
        let from = p - self.from.xz();
        let off = p - self.at.xz();
        match self.work {
            Work::Shear => from.length() < SHEAR_REACH + room && (from.length() < BODY + room || from.angle_to(self.way).abs() < SHEAR_HALF),
            Work::Snap => off.dot(self.way).abs() < SNAP.x + room && off.perp_dot(self.way).abs() < SNAP.y + room,
            Work::Stab => off.length() < STAB + room,
            Work::Flare => from.length() < FLARE + room,
            Work::Stamp => (from.length() - self.wave()).abs() < WAVE_HALF + room,
            Work::Rake => {
                let across = off.perp_dot(self.way);
                (across - (across / RAKE_EVERY).round() * RAKE_EVERY).abs() < RAKE_HALF + room * 0.5
            }
            Work::Grab => {
                let along = from.dot(self.way).clamp(0.0, self.at.xz().distance(self.from.xz()) + 2.0);
                (from - self.way * along).length() < GRAB + room
            }
            Work::Topiary => p.distance(self.ball()) < BALL + room,
            Work::Lamp => (LAMP.0 - room..LAMP.1 + room).contains(&from.length()),
        }
    }
}

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gardener {
    /// 0, 1 or 2.
    pub phase: usize,
    pub seeds: [Seed; 3],
    /// Seconds left of the quiet between two phases.
    pub pause: f32,
    /// How much longer it stands open, for the client.
    pub caught: f32,
    /// How long it has been awake.
    pub awake: f32,
    /// Its mask is on the ground.
    pub fallen: bool,
    /// Seconds until it may work again, and until the next spell.
    pub(crate) rest: f32,
    pub(crate) spell: f32,
    /// Seconds until everything announced has landed.
    pending: f32,
    /// The second stroke of a pair, and how long until it is told.
    next: Option<(Work, f32)>,
    /// How long its prey has stayed out of reach.
    away: f32,
    last: Option<Work>,
    casts: i32,
    heroes: usize,
}

impl Gardener {
    pub fn seed(&self) -> Seed {
        self.seeds[self.phase]
    }

    /// One that only stands there, for the tests of the book.
    #[cfg(test)]
    pub(crate) fn idle() -> Self {
        Self { phase: 0, seeds: [Seed::Ember, Seed::Frost, Seed::Thorn], pause: 0.0, caught: 0.0, awake: 0.0, fallen: false, rest: 60.0, spell: 60.0, pending: 0.0, next: None, away: 0.0, last: None, casts: 0, heroes: 1 }
    }

    /// Holds its work for so long, so that a picture or an animation sheet can choose what it does.
    pub fn hush(&mut self, seconds: f32) {
        (self.rest, self.spell) = (seconds, seconds);
    }

    /// Still stretching: nothing hurts it and it does nothing.
    pub fn waking(&self) -> bool {
        self.awake < INTRO
    }
}

/// A part of the Gardener that lies within reach: an arm stuck in the ground, or its mask. What it
/// takes, the Gardener takes, and more.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Weak {
    #[entities]
    pub of: Entity,
    /// Its mask, or an arm.
    pub mask: bool,
    at: Vec3,
    left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum HexKind {
    Prison,
    Ice,
    Wall,
    Lotus,
    Fire,
    Whirl,
}

impl HexKind {
    pub fn seed(self) -> Seed {
        match self {
            HexKind::Prison | HexKind::Ice => Seed::Frost,
            HexKind::Wall => Seed::Thorn,
            HexKind::Lotus => Seed::Bloom,
            HexKind::Fire => Seed::Ember,
            HexKind::Whirl => Seed::Gale,
        }
    }
}

/// A spell of the Gardener in the garden. It is told on the ground for `warns` seconds, then lives
/// for `lasts` more.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Hex {
    pub kind: HexKind,
    #[entities]
    pub by: Entity,
    pub at: Vec3,
    /// Which way a wall runs, or a whirl goes.
    pub way: Vec2,
    pub age: f32,
    pub warns: f32,
    pub lasts: f32,
    /// Those it already caught.
    #[serde(skip)]
    struck: Vec<Entity>,
    /// What a lotus gave the Gardener.
    fed: f32,
}

impl Hex {
    pub fn new(kind: HexKind, by: Entity, at: Vec3, way: Vec2) -> Self {
        let (warns, lasts) = match kind {
            HexKind::Prison => (PRISON_WARNS, 0.4),
            HexKind::Ice => (0.0, BLOCK_LASTS),
            HexKind::Wall => (WALL_WARNS, WALL_LASTS),
            HexKind::Lotus => (LOTUS_WARNS, LOTUS_LASTS),
            HexKind::Fire => (FIRE_WARNS, 0.4),
            HexKind::Whirl => (WHIRL_WARNS, WHIRL_LASTS),
        };
        Self { kind, by, at, way, age: 0.0, warns, lasts, struck: Vec::new(), fed: 0.0 }
    }

    /// How far it reaches from its middle, or from its line.
    pub fn radius(&self) -> f32 {
        match self.kind {
            HexKind::Prison => PRISON,
            HexKind::Ice => BLOCK,
            HexKind::Wall => THICK,
            HexKind::Lotus => LOTUS,
            HexKind::Fire => FIRE,
            HexKind::Whirl => WHIRL,
        }
    }

    /// Still being told: nothing has happened yet.
    pub fn warning(&self) -> bool {
        self.age < self.warns
    }

    /// A whirl on its way, as a bowled pad is.
    pub fn rolling(&self) -> Option<(Vec2, Vec2)> {
        (self.kind == HexKind::Whirl && !self.warning()).then(|| (self.at.xz(), self.way))
    }

    /// How far a point is from the middle, or from the line of a wall.
    pub fn off(&self, p: Vec2) -> f32 {
        let gap = p - self.at.xz();
        if self.kind == HexKind::Wall { (gap - self.way * gap.dot(self.way).clamp(-WALL, WALL)).length() } else { gap.length() }
    }
}

/// Where the middle of the garden is.
fn middle(place: &Place) -> Vec2 {
    place.0.terrain.last().at(ARENA_AT, 0.0)
}

type Keepers<'w, 's> = Query<'w, 's, (Entity, &'static mut Gardener, &'static mut Intent, &'static mut Body, &'static mut Fighter, &'static mut Vitals), Without<Player>>;

/// Everything the Gardener has put into the world, to take it back.
type Works<'w, 's> = Query<'w, 's, Entity, Or<(With<Hex>, With<Stroke>, With<Weak>)>>;

/// Wakes it, starts it over, and leads its phases and what befalls it.
#[allow(clippy::too_many_arguments)]
pub fn tend(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    heroes: Query<(&Body, &Vitals, &Arms), With<Player>>,
    mut keepers: Keepers,
    works: Works,
    mut alone: Local<f32>,
    mut news: MessageWriter<Turned>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let first = land.first_tree();
    let centre = middle(&place);
    let last = land.last();
    let present: Vec<Vec3> = heroes
        .iter()
        .filter(|(body, vitals, _)| !vitals.is_down() && body.at.xz().distance(centre) < GARDEN + 4.0 && last.measure(body.at.xz()).0 < DOOR_AT)
        .map(|(body, ..)| body.at)
        .collect();
    *alone = if present.is_empty() { *alone + dt } else { 0.0 };

    if keepers.is_empty() {
        let near = present.iter().any(|at| at.xz().distance(centre) < WAKES);
        if near && !regions.tamed.contains(&first) && crate::ending::progress(&regions, first).open() {
            let count = crate::group::near(ground_at(&land, centre), heroes.iter().map(|(b, ..)| b.at));
            let found = heroes.iter().filter(|(b, ..)| b.at.distance(ground_at(&land, centre)) <= crate::group::NEAR).fold(Seeds::default(), |mut all, (.., arms)| {
                Seed::ALL.into_iter().filter(|seed| arms.found.has(*seed) && !all.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| all.toggle(seed));
                all
            });
            let at = ground_at(&land, last.at(ARENA_AT - 6.0, 0.0));
            commands.spawn(gardener(at, (-last.axis.x).atan2(-last.axis.y), count, phases(&regions, found, first)));
        }
        return;
    }

    for (me, mut keeper, mut intent, mut body, mut fighter, mut vitals) in &mut keepers {
        intent.walk = Vec2::ZERO;
        intent.run = false;
        if vitals.is_down() {
            vitals.never_returns();
            works.iter().for_each(|work| commands.entity(work).despawn());
            keeper.pause = 0.0;
            intent.face = None;
            continue;
        }
        if *alone > FORGETS {
            commands.entity(me).despawn();
            works.iter().for_each(|work| commands.entity(work).despawn());
            continue;
        }
        let count = crate::group::near(ground_at(&land, centre), heroes.iter().map(|(b, ..)| b.at));
        if count > keeper.heroes {
            keeper.heroes = count;
            let health = HEALTH + PER_HERO * (count - 1) as f32;
            let ratio = health / vitals.health_most;
            vitals.health *= ratio;
            vitals.floor *= ratio;
            vitals.health_most = health;
        }
        keeper.awake += dt;
        keeper.caught = (keeper.caught - dt).max(0.0);
        // Down to the floor of a phase: all is still, and the next seed takes the garden.
        if keeper.pause == 0.0 && keeper.phase < 2 && vitals.health <= vitals.floor + 0.5 {
            keeper.phase += 1;
            keeper.pause = PAUSE;
            // Said as for any guardian that changes.
            news.write(Turned { boss: me, kind: Dweller::Gardener, at: body.at });
            vitals.floor = vitals.health_most * (2 - keeper.phase) as f32 / 3.0;
            vitals.arriving = PAUSE;
            works.iter().for_each(|work| commands.entity(work).despawn());
            (keeper.spell, keeper.rest, keeper.pending, keeper.next, keeper.caught) = (3.0, 1.0, 0.0, None, 0.0);
            // It stands up for the change, whatever it was doing.
            fighter.balance = Default::default();
            fighter.flinch = 0.0;
        }
        if keeper.pause > 0.0 {
            keeper.pause = (keeper.pause - dt).max(0.0);
            // To root itself it goes back to the middle. Nothing else moves it from there.
            if keeper.phase == 2 {
                let way = centre - body.at.xz();
                let step = way.normalize_or_zero() * way.length().min(4.0 * dt);
                body.at.x += step.x;
                body.at.z += step.y;
                body.at.y = place.0.floor(body.at.x, body.at.z, body.at.y);
            }
            continue;
        }
        // Its mask to the ground, longer than any other guardian stays down.
        if fighter.balance.down > 0.0 {
            if !keeper.fallen {
                keeper.fallen = true;
                fighter.balance.down = KNEELS;
                works.iter().for_each(|work| commands.entity(work).despawn());
                (keeper.pending, keeper.next, keeper.rest) = (0.0, None, 1.2);
                let at = body.at.xz() + body.forward() * (BODY + MASK * 1.5);
                commands.spawn(weak(me, true, ground_at(&land, at), KNEELS));
            }
        } else {
            keeper.fallen = false;
        }
        // Caught by its own garden: what it was doing is lost.
        if keeper.caught > 0.0 && keeper.next.is_some() {
            keeper.next = None;
        }
    }
}

/// Chooses what it does.
#[allow(clippy::too_many_arguments)]
pub fn works(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    mut keepers: Keepers,
    strokes: Query<(Entity, &Stroke)>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let last = land.last();
    let centre = middle(&place);
    let present: Vec<Vec2> = heroes
        .iter()
        .filter(|(body, vitals)| !vitals.is_down() && body.at.xz().distance(centre) < GARDEN + 4.0 && last.measure(body.at.xz()).0 < DOOR_AT)
        .map(|(body, _)| body.at.xz())
        .collect();
    for (me, mut keeper, mut intent, body, fighter, vitals) in &mut keepers {
        keeper.pending = (keeper.pending - dt).max(0.0);
        if vitals.is_down() || keeper.waking() || keeper.pause > 0.0 || fighter.flinch > 0.0 || fighter.balance.down > 0.0 {
            // Caught or on its knees, what it was about to do is dropped.
            if fighter.flinch > 0.0 {
                strokes.iter().filter(|(_, stroke)| stroke.by == me && stroke.work != Work::Topiary).for_each(|(entity, _)| commands.entity(entity).despawn());
            }
            continue;
        }
        let here = body.at.xz();
        if present.is_empty() {
            continue;
        }
        // Turns to whom it works on: now one, now another.
        let prey = present[keeper.casts as usize % present.len()];
        let gap = prey - here;
        let (far, ahead) = (gap.length(), gap.normalize_or(body.forward()));
        keeper.away = if far > FAR { keeper.away + dt } else { 0.0 };
        keeper.rest = (keeper.rest - dt).max(0.0);
        keeper.spell = (keeper.spell - dt).max(0.0);
        // A stroke that aims somewhere holds the whole body that way until it has landed.
        let aimed = strokes.iter().filter(|(_, stroke)| stroke.by == me && stroke.age < stroke.work.over()).min_by(|a, b| (a.1.work.over() - a.1.age).total_cmp(&(b.1.work.over() - b.1.age)));
        let busy = strokes.iter().any(|(_, stroke)| stroke.by == me && stroke.age < stroke.work.over() && stroke.work != Work::Topiary);
        intent.face = Some(match aimed {
            Some((_, stroke)) if matches!(stroke.work, Work::Shear | Work::Grab | Work::Snap | Work::Stab) => (stroke.at.xz() - here).normalize_or(ahead),
            _ => ahead,
        });
        // Unhurried, but never far behind. Once rooted, it stays.
        if !busy && keeper.phase < 2 && far > KEEPS {
            let mut way = ahead;
            if here.distance(centre) > ROAMS && ahead.dot(centre - here) < 0.0 {
                // Along the edge of its own ground.
                let out = (here - centre).normalize_or_zero();
                way = (ahead - out * ahead.dot(out)).normalize_or_zero();
            }
            intent.walk = way;
        }
        let casts = keeper.casts;
        let dice = |salt: i32| hash(casts, salt, land.seed + 920);
        let gang = 1.0 + HASTE * (keeper.heroes - 1) as f32;

        if let Some((work, wait)) = keeper.next {
            let wait = wait - dt;
            keeper.next = (wait > 0.0).then_some((work, wait));
            if wait <= 0.0 {
                begin(&mut commands, &place, me, work, here, prey);
            }
            continue;
        }
        if keeper.rest > 0.0 {
            continue;
        }
        if keeper.spell == 0.0 && keeper.pending == 0.0 {
            // The ground tells where.
            keeper.spell = EVERY[keeper.phase] / gang;
            keeper.casts += 1;
            keeper.rest = 0.9;
            // A prison holds as well as it hurts.
            keeper.pending = 2.4;
            cast(&mut commands, &place, me, keeper.seed(), here, &present, keeper.casts);
            continue;
        }

        let away = keeper.away > PATIENCE;
        let may = |work: Work| match work {
            Work::Shear => far < SHEAR_REACH - 1.0,
            Work::Snap | Work::Stab => far < REACHES,
            Work::Flare => far < FLARE,
            Work::Stamp => true,
            Work::Rake | Work::Lamp => keeper.phase > 0,
            Work::Grab => far > FAR - 1.0,
            Work::Topiary => keeper.phase > 0 && far > KEEPS,
        };
        // The pairs of the last phase: what lands first, then what lands after it.
        const PAIRS: [(Work, Work); 7] = [
            (Work::Stamp, Work::Snap),
            (Work::Rake, Work::Stamp),
            (Work::Lamp, Work::Flare),
            (Work::Shear, Work::Stab),
            (Work::Topiary, Work::Grab),
            (Work::Stab, Work::Stamp),
            (Work::Flare, Work::Rake),
        ];
        let (work, second) = if keeper.phase == 2 {
            let fit: Vec<(Work, Work)> = PAIRS.into_iter().filter(|(a, b)| (may(*a) || may(*b)) && Some(*a) != keeper.last).collect();
            let (a, b) = fit[(dice(1) * fit.len() as f32) as usize % fit.len()];
            (a, Some(b))
        } else if away {
            (if keeper.phase > 0 && keeper.last == Some(Work::Grab) { Work::Topiary } else { Work::Grab }, None)
        } else {
            let fit: Vec<Work> = Work::ALL.into_iter().filter(|work| *work != Work::Grab && may(*work) && Some(*work) != keeper.last).collect();
            // Stamp always fits.
            (fit.get((dice(1) * fit.len() as f32) as usize).copied().unwrap_or(Work::Stamp), None)
        };
        // Never so soon that it would land together with what is already on its way.
        if work.times().0 < keeper.pending + APART {
            continue;
        }
        keeper.casts += 1;
        keeper.last = Some(work);
        keeper.away = 0.0;
        begin(&mut commands, &place, me, work, here, prey);
        let (warns, lasts, recovers) = work.times();
        let mut over = warns + lasts;
        if let Some(second) = second {
            // Told so late that it lands well after the first, and never shorter than usual.
            let wait = (over + APART - second.times().0).max(0.35);
            keeper.next = Some((second, wait));
            over = wait + second.over();
            keeper.rest = over + second.times().2.max(1.2) + BREATH[2] / gang;
        } else {
            keeper.rest = warns + lasts.min(0.6) + recovers + BREATH[keeper.phase] / gang;
        }
        keeper.pending = over;
    }
}

/// Tells a stroke: aims it at its prey, within the garden.
fn begin(commands: &mut Commands, place: &Place, by: Entity, work: Work, from: Vec2, prey: Vec2) {
    let land = place.0.terrain;
    let way = (prey - from).normalize_or(Vec2::Y);
    let at = match work {
        Work::Shear | Work::Flare | Work::Stamp | Work::Lamp => from,
        // Starts at the edge of its skirt and rolls from there.
        Work::Topiary => from + way * (BODY + BALL),
        _ => prey,
    };
    commands.spawn(Stroke::new(work, by, ground_at(&land, from), ground_at(&land, at), way));
}

/// The spell of one seed, a little different for each hero.
fn cast(commands: &mut Commands, place: &Place, by: Entity, seed: Seed, from: Vec2, heroes: &[Vec2], casts: i32) {
    let land = place.0.terrain;
    let centre = middle(place);
    let mut put = |kind, at: Vec2, way: Vec2| {
        let at = centre + (at - centre).clamp_length_max(GARDEN - 1.0);
        commands.spawn(Hex::new(kind, by, ground_at(&land, at), way));
    };
    for (i, hero) in heroes.iter().enumerate() {
        let prey = *hero;
        let towards = (prey - from).normalize_or(Vec2::Y);
        let turn = |salt: i32| Vec2::from_angle(hash(casts * 7 + i as i32, salt, land.seed + 921) * TAU);
        match seed {
            Seed::Frost => {
                put(HexKind::Prison, prey, Vec2::X);
                put(HexKind::Prison, prey + turn(1) * (PRISON * 2.1), Vec2::X);
            }
            // Across the way between them, and another behind.
            Seed::Thorn => {
                put(HexKind::Wall, from.lerp(prey, 0.55), towards.perp());
                put(HexKind::Wall, prey + towards * 3.0, towards.perp());
            }
            Seed::Bloom => {
                put(HexKind::Lotus, prey, Vec2::X);
                put(HexKind::Lotus, from + turn(2) * 3.5, Vec2::X);
            }
            Seed::Ember => {
                put(HexKind::Fire, prey, Vec2::X);
                put(HexKind::Fire, prey + turn(3) * 4.5, Vec2::X);
                put(HexKind::Fire, from + turn(4) * 3.0, Vec2::X);
            }
            Seed::Gale => {
                for spread in [-0.45, 0.45] {
                    let way = Vec2::from_angle(spread).rotate(towards);
                    put(HexKind::Whirl, from + way * 2.8, way);
                }
            }
        }
    }
}

/// A new Gardener for so many heroes.
pub fn gardener(at: Vec3, yaw: f32, heroes: usize, seeds: [Seed; 3]) -> impl Bundle {
    let health = HEALTH + PER_HERO * heroes.saturating_sub(1) as f32;
    let mut vitals = Vitals::foe(at, health, f32::INFINITY);
    vitals.floor = health * 2.0 / 3.0;
    vitals.arriving = INTRO;
    let keeper = Gardener { phase: 0, seeds, pause: 0.0, caught: 0.0, awake: 0.0, fallen: false, rest: 0.6, spell: 6.0, pending: 0.0, next: None, away: 0.0, last: None, casts: 0, heroes: heroes.max(1) };
    (Foe(Dweller::Gardener), keeper, Body { yaw, ..Body::new(at) }, Gait { walk: 2.4, run: 2.4, turn: 2.6, radius: BODY }, Arms::new(Weapon::Claws), Fighter::new(Side::Foes).tough(true), vitals)
}

fn weak(of: Entity, mask: bool, at: Vec3, left: f32) -> impl Bundle {
    let radius = if mask { MASK } else { ARM };
    (Weak { of, mask, at, left }, Body::new(at), Gait { walk: 0.0, run: 0.0, turn: 0.0, radius }, Fighter::new(Side::Foes), Vitals::foe(at, 100_000.0, f32::INFINITY))
}

/// What the arm and the mask take, the Gardener takes.
pub fn weak_points(
    mut commands: Commands,
    time: Res<Time>,
    mut weak: Query<(Entity, &mut Weak, &mut Body, &mut Vitals), Without<Gardener>>,
    mut keepers: Query<(&mut Fighter, &mut Vitals), With<Gardener>>,
) {
    let dt = time.delta_secs();
    for (entity, mut weak, mut body, mut own) in &mut weak {
        weak.left -= dt;
        // Nothing throws it off its place.
        (body.at, body.before, body.shove) = (weak.at, weak.at, Vec2::ZERO);
        let lost = own.health_most - own.health;
        own.health = own.health_most;
        let Ok((mut fighter, mut vitals)) = keepers.get_mut(weak.of) else {
            commands.entity(entity).despawn();
            continue;
        };
        if lost > 0.0 && !vitals.is_down() && vitals.arriving == 0.0 {
            let damage = lost * if weak.mask { MASK_SHARE } else { ARM_SHARE } * fighter.balance.hurts();
            vitals.health = (vitals.health - damage).max(vitals.floor);
            vitals.calm = 0.0;
            fighter.balance.add(lost * UNSTEADIES);
        }
        if weak.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Whether the weapon of this hero sweeps over a point right now with a heavy attack: the roots of
/// the staff run far, the dash of the daggers goes through.
fn heavy_over(body: &Body, fighter: &Fighter, at: Vec2, radius: f32) -> bool {
    let Some(attack) = fighter.swing.filter(|attack| attack.is_heavy() && fighter.striking()) else { return false };
    let gap = at - body.at.xz();
    let (ahead, aside) = (gap.dot(body.forward()), gap.perp_dot(body.forward()).abs());
    let reach = if attack == Attack::Roots { 9.5 } else { 5.0 };
    (-1.5..reach + radius).contains(&ahead) && aside < radius + 1.2
}

/// Its strokes as they land.
#[allow(clippy::too_many_arguments)]
pub fn strokes(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut strokes: Query<(Entity, &mut Stroke)>,
    mut everyone: Query<(Entity, &mut Body, &mut Fighter, &mut Vitals, &Gait, Option<&mut Gardener>), Without<Weak>>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let centre = middle(&place);
    for (entity, mut stroke) in &mut strokes {
        let was = stroke.warning();
        // Until it commits, a stab follows its prey.
        if stroke.work == Work::Stab && stroke.age < stroke.work.times().0 - STAB_LOCKS {
            let aim = stroke.at.xz();
            let prey = everyone
                .iter()
                .filter(|(_, _, fighter, vitals, ..)| fighter.side == Side::Heroes && !vitals.is_down())
                .map(|(_, body, ..)| body.at.xz())
                .min_by(|a, b| a.distance(aim).total_cmp(&b.distance(aim)));
            if let Some(prey) = prey.filter(|prey| prey.distance(stroke.from.xz()) < REACHES + 1.0) {
                stroke.at = ground_at(&land, prey);
                stroke.way = (prey - stroke.from.xz()).normalize_or(stroke.way);
            }
        }
        stroke.age += dt;
        if stroke.done() {
            commands.entity(entity).despawn();
            continue;
        }
        // The arm stays in the ground, within reach.
        if stroke.work == Work::Stab && was && !stroke.warning() {
            let (_, lasts, recovers) = stroke.work.times();
            commands.spawn(weak(stroke.by, false, stroke.at, lasts + recovers - 0.5));
        }
        if !stroke.lands() {
            continue;
        }
        if stroke.work == Work::Topiary {
            // Out of the garden it comes apart.
            if !stroke.returned && stroke.ball().distance(centre) > GARDEN + 0.5 {
                commands.entity(entity).despawn();
                continue;
            }
            let ball = stroke.ball();
            // Sent back, like a shot.
            let sent = everyone.iter().any(|(_, body, fighter, vitals, ..)| {
                fighter.side == Side::Heroes
                    && !vitals.is_down()
                    && (heavy_over(body, fighter, ball, BALL) || fighter.swing == Some(Attack::Push) && fighter.striking() && body.at.xz().distance(ball) < 2.4 + BALL)
            });
            if sent && !stroke.returned {
                let home = everyone.get(stroke.by).map_or(stroke.from.xz(), |(_, body, ..)| body.at.xz());
                let way = (home - ball).normalize_or(-stroke.way);
                stroke.returned = true;
                stroke.way = way;
                stroke.at = ground_at(&land, ball);
                stroke.age = stroke.work.times().0 + 0.001;
            }
            if stroke.returned {
                let by = stroke.by;
                if let Ok((_, mut body, mut fighter, mut vitals, _, Some(mut keeper))) = everyone.get_mut(by)
                    && body.at.xz().distance(stroke.ball()) < BODY + BALL
                    && vitals.arriving == 0.0
                {
                    catch(by, by, BOWLED, keeper.seed(), &mut body, &mut fighter, &mut vitals, &mut keeper, &mut news);
                    commands.entity(entity).despawn();
                }
                continue;
            }
        }
        let by = stroke.by;
        for (victim, mut body, mut fighter, mut vitals, gait, _) in &mut everyone {
            if fighter.side != Side::Heroes || stroke.struck.contains(&victim) || vitals.is_down() || !stroke.covers(body.at.xz(), gait.radius) {
                continue;
            }
            let height = body.at.y - place.0.floor(body.at.x, body.at.z, body.at.y);
            if stroke.work.low() && !body.grounded && height > CLEARS {
                continue;
            }
            if !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                fighter.slips(by, Side::Foes, &body, &vitals, false);
                continue;
            }
            let towards = match stroke.work {
                // Dragged back to its keeper.
                Work::Grab => (stroke.from.xz() - body.at.xz()).normalize_or(-stroke.way),
                Work::Topiary => stroke.way,
                _ => (body.at.xz() - stroke.from.xz()).normalize_or(stroke.way),
            };
            let wound = Wound { by, attack: Attack::Hex, seeds: Seeds::default(), knack: None, damage: stroke.work.damage(), towards, girth: gait.radius, swing: None };
            news.write(wound.land(victim, &mut body, &mut fighter, &mut vitals));
            if stroke.work == Work::Grab {
                body.shove = towards * GRAB_PULLS;
            }
            stroke.struck.push(victim);
        }
    }
}

/// While it fights, roots close the stair behind whoever is in the garden. Coming in stays open.
pub fn shut_in(
    place: Res<Place>,
    keepers: Query<&Vitals, With<Gardener>>,
    mut inside: Local<HashSet<Entity>>,
    mut heroes: Query<(Entity, &mut Body, &Vitals), (With<Player>, Without<Gardener>)>,
) {
    if keepers.iter().all(Vitals::is_down) {
        inside.clear();
        return;
    }
    let last = place.0.terrain.last();
    let centre = middle(&place);
    let line = DOOR_AT - 0.6;
    for (hero, mut body, vitals) in &mut heroes {
        let (out, aside) = last.measure(body.at.xz());
        if vitals.is_down() || body.at.xz().distance(centre) > ARENA {
            inside.remove(&hero);
        } else if out < line - 0.3 {
            inside.insert(hero);
        } else if inside.contains(&hero) && out > line && aside.abs() < STAIR_HALF + 2.0 {
            let to = last.at(line, aside);
            (body.at.x, body.at.z) = (to.x, to.y);
            body.at.y = body.at.y.max(place.0.floor(to.x, to.y, body.at.y));
        }
    }
}

fn only(seed: Seed) -> Seeds {
    let mut seeds = Seeds::default();
    seeds.toggle(seed);
    seeds
}

/// What the garden does to whom it catches, the Gardener included.
#[allow(clippy::too_many_arguments)]
pub fn hexes(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut hexes: Query<(Entity, &mut Hex)>,
    mut everyone: Query<(Entity, &mut Body, &mut Fighter, &mut Vitals, &Gait, Option<&mut Gardener>), Without<Weak>>,
    mut news: MessageWriter<Struck>,
) {
    let dt = time.delta_secs();
    let land = place.0.terrain;
    let centre = middle(&place);
    for (entity, mut hex) in &mut hexes {
        let fresh = hex.age < hex.warns && hex.age + dt >= hex.warns || hex.age == 0.0 && hex.warns == 0.0;
        hex.age += dt;
        if hex.warning() {
            continue;
        }
        let live = hex.age - hex.warns;
        if hex.kind == HexKind::Whirl {
            let step = hex.way * WHIRL_SPEED * dt;
            let next = hex.at.xz() + step;
            if next.distance(centre) < GARDEN {
                hex.at = ground_at(&land, next);
            }
        }
        // What the heroes do to it.
        let mut burst = None;
        for (who, body, fighter, vitals, ..) in &everyone {
            if fighter.side != Side::Heroes || vitals.is_down() {
                continue;
            }
            match hex.kind {
                HexKind::Ice | HexKind::Lotus if heavy_over(body, fighter, hex.at.xz(), hex.radius()) => burst = Some(who),
                // Sent back, like a shot.
                HexKind::Whirl if fighter.swing == Some(Attack::Push) && fighter.striking() && body.at.xz().distance(hex.at.xz()) < 2.4 + WHIRL => {
                    let home = everyone.iter().find_map(|(other, body, .., keeper)| (other == hex.by && keeper.is_some()).then_some(body.at.xz()));
                    if let Some(home) = home {
                        hex.way = (home - hex.at.xz()).normalize_or(-hex.way);
                        hex.age = hex.warns + 0.6;
                        burst = None;
                    }
                }
                _ => {}
            }
        }
        // Those it catches.
        let strikes = match hex.kind {
            HexKind::Prison | HexKind::Fire => fresh,
            HexKind::Wall | HexKind::Whirl => true,
            HexKind::Lotus | HexKind::Ice => false,
        };
        let (mut caught, mut drunk) = (false, 0.0);
        for (victim, mut body, mut fighter, mut vitals, gait, keeper) in &mut everyone {
            let reach = hex.radius() + gait.radius * 0.5;
            let inside = hex.off(body.at.xz()) < reach && (body.at.y - hex.at.y).abs() < 2.5 && !vitals.is_down() && vitals.arriving == 0.0;
            if fighter.side == Side::Heroes {
                if !inside {
                    continue;
                }
                let once = hex.struck.contains(&victim);
                if hex.kind == HexKind::Lotus {
                    if !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                        continue;
                    }
                    let taken = (LOTUS_DRINKS * dt).min(vitals.health);
                    vitals.health -= taken;
                    vitals.calm = 0.0;
                    drunk += taken;
                    continue;
                }
                if !strikes || once {
                    continue;
                }
                if !fighter.can_be_hurt_by(Side::Foes, &body, &vitals) {
                    fighter.slips(hex.by, Side::Foes, &body, &vitals, true);
                    continue;
                }
                let damage = match hex.kind {
                    HexKind::Prison => PRISON_HURTS,
                    HexKind::Fire => FIRE_HURTS,
                    HexKind::Wall => WALL_HURTS,
                    _ => WHIRL_HURTS,
                };
                let away = (body.at.xz() - hex.at.xz()).normalize_or(-body.forward());
                let towards = if hex.kind == HexKind::Whirl { hex.way } else { away };
                let wound = Wound { by: hex.by, attack: Attack::Hex, seeds: only(hex.kind.seed()), knack: None, damage, towards, girth: gait.radius, swing: None };
                news.write(wound.land(victim, &mut body, &mut fighter, &mut vitals));
                if hex.kind == HexKind::Prison {
                    fighter.held = PRISON_HOLDS;
                    fighter.swing = None;
                    body.shove = Vec2::ZERO;
                }
                hex.struck.push(victim);
                caught = true;
                continue;
            }
            // The Gardener in its own garden.
            let Some(mut keeper) = keeper else { continue };
            if !inside && !(hex.off(body.at.xz()) < hex.radius() + BODY && vitals.arriving == 0.0 && !vitals.is_down()) || hex.struck.contains(&victim) {
                continue;
            }
            let (damage, seed) = match hex.kind {
                HexKind::Fire if fresh => (SCORCHES, Seed::Ember),
                // Its own wall only tangles it once it stands, and a whirl only on its way back or across.
                HexKind::Wall if live > 0.3 => (TANGLES, Seed::Thorn),
                HexKind::Whirl if live > 0.9 => (SLAMS, Seed::Gale),
                _ => continue,
            };
            hex.struck.push(victim);
            catch(victim, hex.by, damage, seed, &mut body, &mut fighter, &mut vitals, &mut keeper, &mut news);
        }
        if drunk > 0.0 {
            hex.fed += drunk;
            if let Ok((.., mut vitals, _, _)) = everyone.get_mut(hex.by) {
                vitals.heal(drunk);
            }
        }
        // Shattered ice and cut lotuses reach the Gardener.
        if let Some(by) = burst {
            let damage = if hex.kind == HexKind::Ice { SHATTERS } else { WILTS.max(hex.fed) };
            let reach = if hex.kind == HexKind::Ice { SPLINTERS } else { LOTUS + 3.0 };
            if let Ok((_, mut body, mut fighter, mut vitals, _, Some(mut keeper))) = everyone.get_mut(hex.by)
                && body.at.xz().distance(hex.at.xz()) < reach
                && vitals.arriving == 0.0
            {
                catch(hex.by, by, damage, hex.kind.seed(), &mut body, &mut fighter, &mut vitals, &mut keeper, &mut news);
            }
            commands.entity(entity).despawn();
            continue;
        }
        // A prison that caught nobody stays as ice.
        if hex.kind == HexKind::Prison && fresh && !caught {
            commands.spawn(Hex::new(HexKind::Ice, hex.by, hex.at, hex.way));
            commands.entity(entity).despawn();
            continue;
        }
        if live >= hex.lasts {
            commands.entity(entity).despawn();
        }
    }
}

/// The garden turns on its keeper: it is hurt and stands open.
#[allow(clippy::too_many_arguments)]
fn catch(victim: Entity, by: Entity, damage: f32, seed: Seed, body: &mut Body, fighter: &mut Fighter, vitals: &mut Vitals, keeper: &mut Gardener, news: &mut MessageWriter<Struck>) {
    // As a reaction would: it counts towards bringing it to its knees.
    let damage = fighter.marks.suffer(by, damage) * fighter.balance.hurts();
    vitals.health = (vitals.health - damage).max(vitals.floor);
    fighter.balance.add(REACTION);
    vitals.calm = 0.0;
    fighter.flinch = fighter.flinch.max(STAGGER);
    fighter.swing = None;
    fighter.marks.open = STAGGER;
    keeper.caught = STAGGER;
    body.freeze = 0.08;
    news.write(Struck { by, victim, at: body.at + Vec3::Y * 3.0, towards: Vec2::from_angle(body.yaw - PI / 2.0), attack: Attack::Spell, seeds: only(seed), deadly: vitals.is_down(), behind: false });
}
