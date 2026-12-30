//! How enemies think. They write an `Intent`, exactly like a player.

use crate::{
    Body, Gait, Intent,
    answers,
    arms::{Arms, Attack, Weapon},
    canyon, clouds,
    forest, fungal,
    fight::{Fighter, POUNCE, Side, Struck, Vitals},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::Dweller;

pub(crate) const GIVES_UP: f32 = 17.0;
/// How far from home they hunt.
pub(crate) const LEASH: f32 = 26.0;
/// Seconds between two quakes of the elder, and between two leaps of a stalker.
const QUAKE_REST: f32 = 6.0;
const POUNCE_REST: f32 = 4.5;
/// How often a stalker's first swipe is followed by a second one.
const RAKES: f32 = 0.7;
/// Share of its health an enemy gets back each second once it has given up the hunt, so that
/// nobody wins by dying again and again.
const MENDS: f32 = 0.2;

/// The character of each kind. Distances in metres, times in seconds.
struct Ways {
    notices: f32,
    /// Strikes when its prey is between these two.
    strikes: (f32, f32),
    /// Where it stays between two attacks, and for how long: at least, and at most that much more.
    keeps: f32,
    waits: (f32, f32),
    strolls: bool,
    /// Comes when another one calls, and leaps aside from what it has learnt.
    answers: bool,
    leaps: bool,
    /// How many times in a row the same attack hurts it before it knows it.
    learns: u8,
}

/// How far an enemy that sees someone is heard by the others.
const CALLS: f32 = 9.0;
/// How many may strike the same hero at once, and seconds between the start of two attacks: always
/// enough to dodge one after the other.
const TURNS: usize = 2;
const BETWEEN: f32 = 0.45;
/// A group has other heroes to cover the first while they recover.
const TOGETHER: f32 = 0.34;
/// Seconds without being hurt until an attack is forgotten.
const FORGETS: f32 = 5.0;

fn ways(kind: Dweller) -> Ways {
    match kind {
        Dweller::Hollow => Ways { notices: 8.5, strikes: (0.0, 2.1), keeps: 2.9, waits: (0.6, 0.9), strolls: true, answers: true, leaps: true, learns: 4 },
        Dweller::Thistle => Ways { notices: 11.0, strikes: (4.0, 10.5), keeps: 7.5, waits: (0.8, 1.1), strolls: false, answers: true, leaps: true, learns: 3 },
        Dweller::Boulder => Ways { notices: 6.0, strikes: (0.0, 8.0), keeps: 5.0, waits: (0.7, 0.8), strolls: false, answers: true, leaps: false, learns: 4 },
        Dweller::Elder => Ways { notices: 9.0, strikes: (0.0, 3.4), keeps: 4.2, waits: (0.5, 0.6), strolls: false, answers: false, leaps: false, learns: 10 },
        Dweller::Crane => Ways { notices: 10.0, strikes: (0.0, 4.2), keeps: 4.6, waits: (0.5, 0.9), strolls: true, answers: true, leaps: true, learns: 4 },
        Dweller::Ram => Ways { notices: 7.5, strikes: (0.0, 7.0), keeps: 5.5, waits: (0.8, 0.9), strolls: true, answers: true, leaps: false, learns: 4 },
        Dweller::Bell => Ways { notices: 12.0, strikes: (3.6, 11.0), keeps: 8.0, waits: (0.9, 1.1), strolls: false, answers: true, leaps: true, learns: 3 },
        Dweller::Lion => Ways { notices: 9.5, strikes: (0.0, 3.4), keeps: 4.4, waits: (0.5, 0.6), strolls: false, answers: false, leaps: false, learns: 10 },
        Dweller::Stalker => Ways { notices: 9.0, strikes: (0.0, 2.3), keeps: 3.6, waits: (0.5, 0.7), strolls: true, answers: false, leaps: true, learns: 3 },
        Dweller::Scorpion => Ways { notices: 8.5, strikes: (0.0, 2.7), keeps: 3.2, waits: (0.7, 0.9), strolls: true, answers: true, leaps: false, learns: 4 },
        Dweller::Lizard => Ways { notices: 9.5, strikes: (0.0, 2.4), keeps: 4.0, waits: (0.6, 0.9), strolls: true, answers: true, leaps: true, learns: 3 },
        Dweller::Whirl => Ways { notices: 11.0, strikes: (0.0, 10.0), keeps: 6.5, waits: (0.9, 1.1), strolls: false, answers: true, leaps: true, learns: 3 },
        // Has no brain of this kind: `gardener.rs` thinks for it.
        Dweller::Gardener => Ways { notices: 0.0, strikes: (0.0, 3.4), keeps: 3.4, waits: (1.0, 1.0), strolls: false, answers: false, leaps: false, learns: 0 },
        Dweller::Mantis => Ways { notices: 9.5, strikes: (0.0, 3.6), keeps: 4.4, waits: (0.5, 0.6), strolls: false, answers: false, leaps: false, learns: 10 },
        Dweller::Puffball => Ways { notices: 10.0, strikes: (0.0, 2.6), keeps: 4.6, waits: (0.8, 1.0), strolls: true, answers: true, leaps: true, learns: 3 },
        Dweller::Shellcap => Ways { notices: 7.5, strikes: (0.0, 2.2), keeps: 2.8, waits: (0.8, 1.0), strolls: true, answers: true, leaps: false, learns: 6 },
        // Waits to be come to: nothing gives it away from afar.
        Dweller::Glimmer => Ways { notices: 5.0, strikes: (0.0, 4.2), keeps: 4.0, waits: (0.8, 1.0), strolls: false, answers: false, leaps: true, learns: 4 },
        Dweller::Moth => Ways { notices: 9.5, strikes: (0.0, 3.6), keeps: 4.4, waits: (0.5, 0.6), strolls: false, answers: false, leaps: false, learns: 10 },
        Dweller::Strider => Ways { notices: 13.0, strikes: (0.0, 8.0), keeps: 5.0, waits: (0.7, 0.8), strolls: true, answers: false, leaps: false, learns: 6 },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Mood {
    Rest,
    Hunt,
    /// Steps around its prey after a blow, for this many seconds.
    Circle(f32),
}

#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
#[require(crate::group::Fight)]
pub struct Foe(pub Dweller);

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Brain {
    pub mood: Mood,
    home: Vec3,
    stroll: Vec2,
    wait: f32,
    /// Seconds until it can use its great attack again.
    great: f32,
    /// Whether it was last hurt by a heavy attack, how many times in a row by the same kind, and
    /// how long ago.
    hurt_by: (bool, u8, f32),
    dice: u32,
    /// It has struck in this hunt: from then on it may vary.
    met: bool,
}

impl Brain {
    pub fn new(home: Vec3, dice: u32) -> Self {
        Self { mood: Mood::Rest, home, stroll: Vec2::ZERO, wait: 1.0, great: 0.0, hurt_by: (false, 0, 0.0), dice: dice | 1, met: false }
    }

    /// Hurt by an attack of this kind. Several seeds of the same cast count once.
    fn suffer(&mut self, heavy: bool) {
        self.hurt_by = match self.hurt_by {
            (kind, times, ago) if kind == heavy => (heavy, times.saturating_add((ago > 0.15 || times == 0) as u8), 0.0),
            _ => (heavy, 1, 0.0),
        };
    }

    pub(crate) fn home(&self) -> Vec3 {
        self.home
    }

    /// The same throws in the same order every time, so a fight can be replayed.
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }
}

/// What each kind strikes with, its health, and seconds until it comes back.
fn nature(kind: Dweller) -> (Weapon, f32, f32) {
    match kind {
        Dweller::Hollow => (Weapon::Claws, 115.0, 25.0),
        Dweller::Thistle => (Weapon::Thorns, 80.0, 25.0),
        Dweller::Boulder => (Weapon::Stone, 90.0, 25.0),
        Dweller::Elder => (Weapon::Elder, 2800.0, 180.0),
        Dweller::Stalker => (Weapon::Talons, 550.0, 120.0),
        Dweller::Crane => (Weapon::Beak, 95.0, 25.0),
        Dweller::Ram => (Weapon::Horns, 110.0, 25.0),
        Dweller::Bell => (Weapon::Chime, 90.0, 25.0),
        Dweller::Lion => (Weapon::Mane, 2400.0, 180.0),
        Dweller::Scorpion => (Weapon::Pincers, 125.0, 25.0),
        Dweller::Lizard => (Weapon::Jaws, 95.0, 25.0),
        Dweller::Whirl => (Weapon::Brazier, 90.0, 25.0),
        Dweller::Mantis => (Weapon::Scythes, 2600.0, 180.0),
        // Its own numbers are in `gardener.rs`.
        Dweller::Gardener => (Weapon::Claws, crate::gardener::HEALTH, f32::INFINITY),
        Dweller::Puffball => (Weapon::Spores, 115.0, 25.0),
        Dweller::Shellcap => (Weapon::Shell, 90.0, 25.0),
        Dweller::Glimmer => (Weapon::Lure, 110.0, 25.0),
        Dweller::Moth => (Weapon::Wings, 2700.0, 180.0),
        Dweller::Strider => (Weapon::Talons, 260.0, f32::MAX),
    }
}

/// How much harder than plain each kind strikes, as the power of its weapon over `PLAIN`: hunters
/// and guardians are fought with care, but no blow takes more than two fifths of the health one has.
const HUNTS_HARDER: u32 = 4;
const GUARDS_HARDER: u32 = 3;
/// The elder winds everything up for longer than the others: it may hit harder.
const ELDER_HARDER: u32 = 5;

fn fierce(kind: Dweller) -> u32 {
    // The last fight has numbers of its own, in `gardener.rs`.
    if kind == Dweller::Gardener {
        0
    } else if kind == Dweller::Elder {
        ELDER_HARDER
    } else if kind.guards() {
        GUARDS_HARDER
    } else if kind.hunts_alone() {
        HUNTS_HARDER
    } else {
        0
    }
}

fn weapon_of(kind: Dweller, weapon: Weapon) -> Arms {
    let mut arms = Arms::new(weapon);
    arms.gear.power += fierce(kind);
    arms
}

/// How much harder than plain its blows are, for those who check them.
#[cfg(test)]
pub(crate) fn might(kind: Dweller) -> f32 {
    weapon_of(kind, nature(kind).0).might()
}

/// The health of each kind, before anything makes it hardier.
pub(crate) fn health(kind: Dweller) -> f32 {
    nature(kind).1
}

pub fn foe(kind: Dweller, home: Vec3, dice: u32) -> impl Bundle {
    let gait = match kind {
        Dweller::Hollow => Gait { walk: 2.3, run: 5.2, turn: 6.0, radius: 0.48 },
        Dweller::Thistle => Gait { walk: 2.4, run: 4.4, turn: 8.0, radius: 0.42 },
        Dweller::Boulder => Gait { walk: 1.6, run: 3.0, turn: 5.0, radius: 0.6 },
        Dweller::Elder => Gait { walk: 2.2, run: 4.6, turn: 4.0, radius: 0.9 },
        Dweller::Stalker => Gait { walk: 2.7, run: 5.8, turn: 6.5, radius: 0.62 },
        Dweller::Crane => Gait { walk: 2.6, run: 5.6, turn: 7.0, radius: 0.45 },
        Dweller::Ram => Gait { walk: 1.8, run: 4.2, turn: 5.0, radius: 0.6 },
        Dweller::Bell => Gait { walk: 2.0, run: 4.0, turn: 6.0, radius: 0.45 },
        Dweller::Lion => Gait { walk: 2.4, run: 5.2, turn: 4.2, radius: 1.0 },
        Dweller::Scorpion => Gait { walk: 2.2, run: 4.8, turn: 5.5, radius: 0.65 },
        Dweller::Lizard => Gait { walk: 2.8, run: 6.2, turn: 7.0, radius: 0.5 },
        Dweller::Whirl => Gait { walk: 2.2, run: 4.2, turn: 8.0, radius: 0.45 },
        Dweller::Mantis => Gait { walk: 2.5, run: 5.4, turn: 4.2, radius: 1.0 },
        Dweller::Gardener => Gait { walk: 2.9, run: 5.0, turn: 5.0, radius: 0.75 },
        Dweller::Puffball => Gait { walk: 2.0, run: 4.0, turn: 6.0, radius: 0.55 },
        Dweller::Shellcap => Gait { walk: 1.8, run: 3.8, turn: 3.6, radius: 0.65 },
        Dweller::Glimmer => Gait { walk: 2.0, run: 4.6, turn: 7.0, radius: 0.45 },
        Dweller::Moth => Gait { walk: 2.6, run: 5.4, turn: 4.4, radius: 1.0 },
        Dweller::Strider => Gait { walk: 2.4, run: 5.4, turn: 5.0, radius: 0.6 },
    };
    let (weapon, health, returns) = nature(kind);
    (
        Foe(kind),
        Brain::new(home, dice),
        Body::new(home),
        gait,
        weapon_of(kind, weapon),
        Fighter::new(Side::Foes).tough(kind.guards() || kind.hunts_alone() || kind == Dweller::Strider).answering(answers::of(kind)),
        Vitals::foe(home, health, returns),
    )
}

/// Further from the start, enemies stand and hit harder: this much more for each region on the way.
/// It stops at the First Tree, as what one finds does: beyond it, one more region is not one more
/// blow to take, or nobody could stand there.
const TOUGHER: f32 = 0.22;
/// Once, on leaving the first region: what one finds there is far better than what one set out with.
const FOUND: f32 = 0.5;
const FIERCER: u32 = 2;

/// How many regions count, for everything that grows with the distance from the start.
pub(crate) fn growth(far: u32) -> u32 {
    far.min(sylva_worldgen::first_tree::FAR_AWAY as u32)
}

pub(crate) fn strengthen(entity: &mut EntityCommands, kind: Dweller, home: Vec3, far: u32) {
    let far = growth(far);
    if far == 0 {
        return;
    }
    let (weapon, health, returns) = nature(kind);
    let mut arms = weapon_of(kind, weapon);
    arms.gear.power += FIERCER * far;
    entity.insert((arms, Vitals::foe(home, (health * (1.0 + FOUND + TOUGHER * far as f32)).round(), returns)));
}

/// What an attack counts as, for whoever learns from it. Blasts and pushes teach nothing.
fn lesson(attack: Attack) -> Option<bool> {
    match attack {
        Attack::Bolt | Attack::SecondBolt | Attack::GreatBolt | Attack::Slash | Attack::BackSlash | Attack::CrossCut | Attack::Cut | Attack::BackCut | Attack::Cleave => Some(false),
        Attack::Roots | Attack::Dash | Attack::Riposte | Attack::Bash => Some(true),
        _ => None,
    }
}

#[allow(clippy::type_complexity)]
pub fn think(
    fights: Query<&crate::group::Fight>,
    time: Res<Time>,
    heroes: Query<(Entity, &Body, &Vitals, &Fighter), (crate::frostthorn::Heroes, Without<Brain>)>,
    stubborn: Query<(&Foe, Has<crate::places::Keeper>)>,
    mut foes: Query<(Entity, &Foe, &mut Brain, &mut Intent, &Body, &Fighter, &mut Vitals), Without<crate::places::Dormant>>,
    mut news: MessageReader<Struck>,
) {
    let dt = time.delta_secs();
    for hit in news.read() {
        if let (Some(heavy), Ok((_, _, mut brain, ..))) = (lesson(hit.attack), foes.get_mut(hit.victim)) {
            brain.suffer(heavy);
        }
    }
    // Those whom brambles provoked, and by whom.
    let provoked: Vec<(Entity, Entity)> = foes.iter().filter_map(|(me, .., fighter, _)| Some((me, fighter.marks.provoked?.0))).collect();
    let hunts = |hero: &(Entity, &Body, &Vitals, &Fighter)| !hero.2.is_down() && hero.2.arriving == 0.0 && !crate::frostthorn::unseen(hero.3);
    let closest = |me: Entity, here: Vec3| {
        let near = |a: &(Entity, &Body, &Vitals, &Fighter), b: &(Entity, &Body, &Vitals, &Fighter)| a.1.at.xz().distance(here.xz()).total_cmp(&b.1.at.xz().distance(here.xz()));
        // A statue of ice draws whoever is near, then whoever grew the brambles they touched.
        // A wandering light does not draw keepers and guardians.
        let keeps = stubborn.get(me).is_ok_and(|(foe, keeper)| keeper || foe.0.guards());
        let statue = heroes
            .iter()
            .filter(|hero| hero.3.decoy && !(keeps && hero.3.weightless()) && hunts(hero) && hero.1.at.distance(here) < crate::spells::double::DRAWS)
            .min_by(near);
        let grower = provoked.iter().find(|(foe, _)| *foe == me).and_then(|(_, by)| heroes.get(*by).ok()).filter(&hunts);
        let target = fights.get(me).ok().and_then(|fight| fight.target).and_then(|target| heroes.get(target).ok()).filter(|hero| !crate::frostthorn::unseen(hero.3));
        statue.or(grower).or(target).or_else(|| {
            heroes.iter().filter(|hero| !hero.3.decoy && hunts(hero) && (hero.1.at.y - here.y).abs() < 6.0).min_by(near)
        })
    };
    // Who hunts whom, and where from.
    let pack: Vec<(Entity, Entity, Vec2)> = foes
        .iter()
        .filter(|(_, _, brain, _, _, _, vitals)| brain.mood != Mood::Rest && !vitals.is_down())
        .filter_map(|(foe, _, _, _, body, ..)| Some((foe, closest(foe, body.at)?.0, body.at.xz())))
        .collect();
    // Blows on their way to each hero, and how long ago the last one began.
    let mut turns: Vec<(Entity, f32)> = foes
        .iter()
        .filter(|(_, _, _, _, _, fighter, vitals)| fighter.swing.is_some_and(|attack| fighter.since < attack.blow().windup + attack.blow().strike) && !vitals.is_down())
        .filter_map(|(foe, _, _, _, body, fighter, _)| Some((closest(foe, body.at)?.0, fighter.since)))
        .collect();
    let mut calls: Vec<Vec2> = Vec::new();

    for (me, Foe(kind), mut brain, mut intent, body, fighter, mut vitals) in &mut foes {
        let kin = ways(*kind);
        brain.great -= dt;
        brain.hurt_by.2 += dt;
        if brain.hurt_by.2 > FORGETS {
            brain.hurt_by.1 = 0;
        }
        if vitals.is_down() {
            brain.mood = Mood::Rest;
            continue;
        }
        // On its knees, it thinks of nothing.
        if fighter.balance.down > 0.0 {
            (intent.walk, intent.attack, intent.heavy) = (Vec2::ZERO, false, false);
            continue;
        }
        let (here, here_y) = (body.at.xz(), body.at.y);
        let hunted = closest(me, body.at);
        let prey = hunted.map(|(_, hero, ..)| hero.at.xz());
        let gap = prey.map(|at| at - here);
        let far = gap.map_or(f32::MAX, Vec2::length);
        let ahead = gap.unwrap_or(Vec2::ZERO).normalize_or_zero();
        let strayed = prey.is_none_or(|at| at.distance(brain.home.xz()) > LEASH);
        intent.walk = Vec2::ZERO;
        intent.run = false;
        intent.face = None;

        if brain.mood != Mood::Rest && (far > GIVES_UP || strayed) {
            brain.mood = Mood::Rest;
        }
        brain.met &= brain.mood != Mood::Rest;
        if slips_it(&kin, me, &mut brain, &mut intent, body, fighter, hunted, ahead) {
            continue;
        }
        match brain.mood {
            Mood::Rest => {
                // A lamp is seen from further off.
                let lit = heroes.iter().any(|hero| hero.3.lamp() && hunts(&hero) && hero.1.at.xz().distance(here) < ways(*kind).notices * crate::named::LAMP_SEEN && (hero.1.at.y - here_y).abs() < 6.0);
                rest(*kind, &mut brain, &mut intent, &mut vitals, here, if lit { 0.0 } else { far }, strayed, dt, &mut calls)
            }
            Mood::Hunt => hunt(*kind, me, &mut brain, &mut intent, fighter, &vitals, &fights, hunted, far, ahead, here, dt, &pack, &mut turns),
            Mood::Circle(left) => circle(&mut brain, &mut intent, fighter, ways(*kind), left, far, ahead, dt),
        }
    }

    // Those who were called do not call in turn, or the whole forest would come.
    for at in calls {
        for (_, Foe(kind), mut brain, _, body, _, vitals) in &mut foes {
            if brain.mood == Mood::Rest && ways(*kind).answers && !vitals.is_down() && body.at.xz().distance(at) < CALLS {
                brain.mood = Mood::Hunt;
            }
        }
    }
}

/// Who a foe hunts, as `think` finds them.
type Quarry<'a> = (Entity, &'a Body, &'a Vitals, &'a Fighter);

/// Whether it has seen this attack too often: it gets out of the way as it leaves, or strikes back
/// without waiting. Whoever changes between light and heavy attacks never meets this. True when it
/// has rolled and has nothing else to do.
#[allow(clippy::too_many_arguments)]
fn slips_it(ways: &Ways, me: Entity, brain: &mut Brain, intent: &mut Intent, body: &Body, fighter: &Fighter, hunted: Option<Quarry>, ahead: Vec2) -> bool {
    let (heavy, times, _) = brain.hurt_by;
    if brain.mood != Mood::Rest
        && times >= ways.learns
        && fighter.swing.is_none()
        && fighter.flinch == 0.0
        && let Some((.., hero)) = hunted
        && let Some(attack) = hero.swing.filter(|attack| lesson(*attack) == Some(heavy) && hero.target == Some(me))
        && (attack.is_swing() && attack != Attack::Dash || hero.since >= attack.blow().windup)
        && (!ways.leaps || body.can_roll())
    {
        brain.hurt_by.1 = 0;
        (brain.mood, brain.wait) = (Mood::Hunt, 1.5);
        if ways.leaps {
            brain.great = 0.0;
            let way = if brain.roll() < 0.5 { 1.0 } else { -1.0 };
            (intent.roll, intent.walk) = (true, ahead.perp() * way);
            return true;
        }
    }
    false
}

/// At home: notices who comes near, mends, goes back, strolls.
#[allow(clippy::too_many_arguments)]
fn rest(kind: Dweller, brain: &mut Brain, intent: &mut Intent, vitals: &mut Vitals, here: Vec2, far: f32, strayed: bool, dt: f32, calls: &mut Vec<Vec2>) {
    let ways = ways(kind);
    let hurt = vitals.calm < 1.0;
    if !strayed && (far < ways.notices || (hurt && far < GIVES_UP)) {
        brain.mood = Mood::Hunt;
        calls.push(here);
        return;
    }
    if !hurt && vitals.health < vitals.health_most {
        vitals.health = (vitals.health + vitals.health_most * MENDS * dt).min(vitals.health_most);
    }
    let back = brain.home.xz() - here;
    if back.length() > if ways.strolls { 5.0 } else { 0.6 } {
        intent.walk = back.normalize();
        return;
    }
    if !ways.strolls {
        return;
    }
    brain.wait -= dt;
    if brain.wait < 0.0 {
        // A few slow steps, then a pause.
        let angle = brain.roll() * std::f32::consts::TAU;
        brain.stroll = if brain.stroll == Vec2::ZERO { Vec2::from_angle(angle) * 0.4 } else { Vec2::ZERO };
        brain.wait = 1.0 + brain.roll() * 2.5;
    }
    intent.walk = brain.stroll;
}

/// A blow is under way: how long it will circle after it, and what may follow it.
#[allow(clippy::too_many_arguments)]
fn follow_up(kind: Dweller, me: Entity, brain: &mut Brain, intent: &mut Intent, fighter: &Fighter, vitals: &Vitals, fights: &Query<&crate::group::Fight>, attack: Attack) {
    let ways = ways(kind);
    let calm = if fighter.is_angry(&vitals) { 0.4 } else { 1.0 };
    let pause = (ways.waits.0 + brain.roll() * ways.waits.1) * calm * fights.get(me).map_or(1.0, crate::group::Fight::brisk);
    brain.mood = Mood::Circle(pause);
    match attack {
        Attack::Quake => brain.great = QUAKE_REST * calm,
        Attack::Pounce | Attack::Roar => brain.great = POUNCE_REST * calm,
        Attack::Claw if matches!(kind, Dweller::Stalker | Dweller::Strider) => (intent.attack, intent.art) = (brain.roll() < RAKES, None),
        Attack::Scythe | Attack::Buffet => {
            if brain.roll() < canyon::BACKSWINGS {
                (intent.attack, intent.art) = (true, Some(Attack::Backswing));
            }
        }
        _ => {
            brain.great = canyon::rests(attack).or_else(|| fungal::rests(attack)).or_else(|| forest::rests(attack)).map_or(brain.great, |rest| rest * calm);
            if let Some(second) = forest::follows(attack) {
                (intent.attack, intent.art) = (true, Some(second));
            }
        }
    }
}

/// After someone: comes near, waits for its turn and picks what to do.
#[allow(clippy::too_many_arguments)]
fn hunt(kind: Dweller, me: Entity, brain: &mut Brain, intent: &mut Intent, fighter: &Fighter, vitals: &Vitals, fights: &Query<&crate::group::Fight>, hunted: Option<Quarry>, far: f32, ahead: Vec2, here: Vec2, dt: f32, pack: &[(Entity, Entity, Vec2)], turns: &mut Vec<(Entity, f32)>) {
    let ways = ways(kind);
    intent.face = Some(ahead);
    if let Some(attack) = fighter.swing {
        follow_up(kind, me, brain, intent, fighter, vitals, fights, attack);
        return;
    }
    // Others around the same hero wait for their turn, and come from another side.
    let hero = hunted.map(|(hero, ..)| hero);
    let mine = || turns.iter().filter(|(prey, _)| Some(*prey) == hero);
    let between = if fights.get(me).is_ok_and(|fight| fight.together()) { TOGETHER } else { BETWEEN };
    let waits = mine().count() >= TURNS || mine().any(|(_, since)| *since < between);
    let beside = |at: Vec2| (here - at).normalize_or(Vec2::X) * (1.0 - here.distance(at) / 3.5).max(0.0);
    let apart: Vec2 = pack.iter().filter(|(foe, prey, _)| *foe != me && Some(*prey) == hero).map(|(.., at)| beside(*at)).sum();
    let apart = ahead.perp() * apart.dot(ahead.perp()) * 1.2;
    let angry = fighter.is_angry(vitals);
    if let Some(attack) = clouds::opens(kind, far, angry, brain.great < 0.0, || brain.roll()).filter(|_| !waits) {
        (intent.attack, intent.art, brain.met) = (true, Some(attack), true);
        turns.extend(hero.map(|hero| (hero, 0.0)));
    } else if kind == Dweller::Elder && brain.great < 0.0 && far < 9.0
        || kind == Dweller::Lion && brain.great < 0.0 && far < POUNCE.1
        || matches!(kind, Dweller::Stalker | Dweller::Strider) && brain.great < 0.0 && (3.2..POUNCE.1).contains(&far)
    {
        (intent.heavy, intent.art, brain.met) = (true, None, true);
        turns.extend(hero.map(|hero| (hero, 0.0)));
    } else if let Some(attack) = canyon::opens(kind, far, fighter.is_angry(vitals), brain.great < 0.0, || brain.roll()).filter(|_| !waits) {
        (intent.attack, intent.art) = (true, Some(attack));
        turns.extend(hero.map(|hero| (hero, 0.0)));
    } else if let Some(attack) = fungal::opens(kind, far, angry, brain.great < 0.0, || brain.roll()).filter(|_| !waits) {
        (intent.attack, intent.art, brain.met) = (true, Some(attack), true);
        turns.extend(hero.map(|hero| (hero, 0.0)));
    } else if far > ways.strikes.1 {
        intent.walk = (ahead + apart).normalize_or_zero();
        intent.run = far > ways.strikes.1 + 1.9;
    } else if far < ways.strikes.0 && brain.wait > 0.0 {
        // Makes room first, but not for ever: cornered, it spits anyway.
        brain.wait -= dt;
        intent.walk = -ahead;
        intent.run = true;
    } else if waits {
        let away = (ways.keeps - far).clamp(-1.0, 1.0);
        intent.walk = (apart - ahead * away).clamp_length_max(1.0);
    } else {
        brain.wait = 1.5;
        intent.attack = true;
        let met = std::mem::replace(&mut brain.met, true);
        intent.art = canyon::picks(kind, far, || brain.roll())
            .or_else(|| fungal::picks(kind, far, || brain.roll()))
            .or_else(|| forest::picks(kind, far, angry, met, || brain.roll()))
            .or_else(|| clouds::picks(kind, far, angry, met, || brain.roll()));
        turns.extend(hero.map(|hero| (hero, 0.0)));
    }
}

/// Turns about its quarry between two blows.
#[allow(clippy::too_many_arguments)]
fn circle(brain: &mut Brain, intent: &mut Intent, fighter: &Fighter, ways: Ways, left: f32, far: f32, ahead: Vec2, dt: f32) {
    intent.face = Some(ahead);
    if fighter.winding_up() && fighter.swing.is_some_and(|attack| forest::creeps(attack, far)) {
        intent.walk = ahead;
    }
    if fighter.swing.is_some() || fighter.flinch > 0.0 {
        return;
    }
    let way = if brain.dice & 64 == 0 { 1.0 } else { -1.0 };
    let apart = (ways.keeps - far).clamp(-1.0, 1.0);
    intent.walk = (ahead.perp() * way * 0.7 - ahead * apart).clamp_length_max(1.0);
    brain.mood = if left > dt { Mood::Circle(left - dt) } else { Mood::Hunt };
}

#[cfg(test)]
mod tests {
    use crate::{
        Body, Intent, Place, Player, SimPlugin,
        arms::{Arms, Attack, Own, Seed, Weapon},
        fight::{Fighter, Side, Struck, Vitals},
        foe::{Brain, foe},
    };
    use bevy_app::App;
    use bevy_ecs::prelude::*;
    use bevy_math::{Vec2, Vec3};
    use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Dweller, World};

    /// A hero and one hollow, `gap` metres in front of them.
    fn duel(gap: f32) -> (App, Entity, Entity) {
        against(Dweller::Hollow, gap)
    }

    fn against(kind: Dweller, gap: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.home_mut().lairs.clear();
        let spawn = world.home().spawn;
        let home = spawn - Vec3::Z * gap;
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app
            .world_mut()
            .spawn((Player(0), Arms::new(Weapon::Staff), Body::new(spawn), Fighter::new(Side::Heroes), Vitals::hero(spawn)))
            .id();
        let foe = app.world_mut().spawn(foe(kind, home, 3)).id();
        app.update();
        (app, hero, foe)
    }

    fn vitals(app: &App, who: Entity) -> Vitals {
        *app.world().get::<Vitals>(who).unwrap()
    }

    fn wish(app: &mut App, who: Entity, f: impl FnOnce(&mut Intent)) {
        f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
    }

    fn calm_down(app: &mut App, foe: Entity) {
        app.world_mut().entity_mut(foe).remove::<Brain>();
    }

    fn lost(app: &App, who: Entity) -> f32 {
        vitals(app, who).health_most - vitals(app, who).health
    }

    #[test]
    fn a_seed_of_light_flies_to_its_target() {
        let (mut app, hero, foe) = duel(7.0);
        calm_down(&mut app, foe);
        // Aimed a little to the side.
        wish(&mut app, hero, |i| (i.attack, i.look) = (true, Some(Vec2::new(0.25, -1.0))));
        (0..15).for_each(|_| app.update());
        assert_eq!(lost(&app, foe), 0.0);
        (0..60).for_each(|_| app.update());
        assert_eq!(lost(&app, foe), 7.0);
    }

    #[test]
    fn a_seed_of_light_does_not_fly_forever() {
        let (mut app, hero, foe) = duel(13.0);
        calm_down(&mut app, foe);
        wish(&mut app, hero, |i| i.attack = true);
        (0..120).for_each(|_| app.update());
        assert_eq!(lost(&app, foe), 0.0);
    }

    #[test]
    fn bolts_chain_and_the_third_is_larger() {
        let (mut app, hero, foe) = duel(6.0);
        calm_down(&mut app, foe);
        let mut seen = Vec::new();
        for i in 0..150 {
            if i % 8 == 0 && i < 60 {
                wish(&mut app, hero, |i| i.attack = true);
            }
            app.update();
            let swing = app.world().get::<Fighter>(hero).unwrap().swing;
            if swing.is_some() && seen.last() != Some(&swing) {
                seen.push(swing);
            }
        }
        assert!(seen.starts_with(&[Some(Attack::Bolt), Some(Attack::SecondBolt), Some(Attack::GreatBolt)]), "{seen:?}");
    }

    #[test]
    fn the_staff_pushes_back_who_comes_too_close() {
        let (mut app, hero, foe) = duel(1.4);
        calm_down(&mut app, foe);
        wish(&mut app, hero, |i| i.attack = true);
        (0..60).for_each(|_| app.update());
        let away = |app: &App| app.world().get::<Body>(foe).unwrap().at.distance(app.world().get::<Body>(hero).unwrap().at);
        assert!(away(&app) > 2.4, "only {} m away", away(&app));
        assert!(lost(&app, foe) > 0.0);
    }

    #[test]
    fn roots_reach_further_and_hurt_more_when_charged() {
        let hurt = |held: usize| {
            let (mut app, hero, foe) = duel(7.0);
            calm_down(&mut app, foe);
            wish(&mut app, hero, |i| (i.heavy, i.heavy_held) = (true, true));
            (0..held).for_each(|_| app.update());
            wish(&mut app, hero, |i| i.heavy_held = false);
            (0..60).for_each(|_| app.update());
            lost(&app, foe)
        };
        assert_eq!(hurt(2), 0.0);
        assert!(hurt(90) > 40.0);
    }

    fn with_seed(seed: Seed, gap: f32) -> (App, Entity, Entity) {
        let (mut app, hero, foe) = duel(gap);
        calm_down(&mut app, foe);
        app.world_mut().get_mut::<Arms>(hero).unwrap().found.toggle(seed);
        wish(&mut app, hero, |i| i.plant = Some(seed));
        app.update();
        (app, hero, foe)
    }

    #[test]
    fn frozen_roots_hold() {
        let (mut app, hero, foe) = with_seed(Seed::Frost, 3.0);
        wish(&mut app, hero, |i| i.heavy = true);
        (0..45).for_each(|_| app.update());
        assert!(app.world().get::<Fighter>(foe).unwrap().held > 0.0);
        let before = app.world().get::<Body>(foe).unwrap().at;
        for _ in 0..30 {
            wish(&mut app, foe, |i| (i.walk, i.run) = (Vec2::X, true));
            app.update();
        }
        assert!(app.world().get::<Body>(foe).unwrap().at.distance(before) < 0.1);
    }

    #[test]
    fn thorns_split_a_bolt_in_three() {
        let (mut app, hero, _) = with_seed(Seed::Thorn, 9.0);
        wish(&mut app, hero, |i| i.attack = true);
        (0..14).for_each(|_| app.update());
        assert_eq!(app.world_mut().query::<&crate::magic::Shot>().iter(app.world()).count(), 3);
    }

    #[test]
    fn blooming_roots_heal() {
        let (mut app, hero, _) = with_seed(Seed::Bloom, 12.0);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 50.0;
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 0.0;
        wish(&mut app, hero, |i| i.heavy = true);
        (0..60 * 3).for_each(|_| app.update());
        assert!(vitals(&app, hero).health > 58.0);
    }

    #[test]
    fn a_hollow_hunts_warns_then_strikes() {
        let (mut app, hero, foe) = duel(7.0);
        let mut warned = 0;
        for _ in 0..60 * 8 {
            app.update();
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            warned += fighter.winding_up() as i32;
            if vitals(&app, hero).health < 100.0 {
                break;
            }
        }
        assert_eq!(vitals(&app, hero).health, 82.0);
        assert!(warned >= 40, "only warned for {warned} ticks");
    }

    #[test]
    fn a_roll_dodges() {
        let (mut app, hero, foe) = duel(1.8);
        for _ in 0..60 * 4 {
            app.update();
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            if fighter.winding_up() && fighter.since > 0.6 {
                break;
            }
        }
        // Straight through the enemy.
        wish(&mut app, hero, |i| (i.roll, i.walk) = (true, Vec2::NEG_Y));
        (0..25).for_each(|_| app.update());
        assert_eq!(vitals(&app, hero).health, 100.0);
    }

    #[test]
    fn a_hero_dies_and_returns() {
        let (mut app, hero, _) = duel(1.8);
        let (mut died, mut deadly) = (false, 0);
        for _ in 0..60 * 40 {
            app.update();
            let mut news = app.world_mut().resource_mut::<Messages<Struck>>();
            deadly += news.drain().filter(|n| n.deadly).count();
            died |= vitals(&app, hero).is_down();
            if died && !vitals(&app, hero).is_down() {
                break;
            }
        }
        assert!(died);
        assert_eq!(deadly, 1);
        // On the way back nothing can be done.
        assert!(vitals(&app, hero).arriving > 0.0);
        wish(&mut app, hero, |i| i.attack = true);
        app.update();
        assert!(app.world().get::<Fighter>(hero).unwrap().swing.is_none());
        assert_eq!(vitals(&app, hero).health, 100.0);
        assert!(app.world().get::<Body>(hero).unwrap().at.distance(app.world().resource::<Place>().0.home().spawn) < 0.5);
    }

    #[test]
    fn heavy_blows_beat_a_hollow_and_cost_breath() {
        let (mut app, hero, foe) = duel(1.8);
        calm_down(&mut app, foe);
        for i in 0..60 * 12 {
            if i % 80 == 0 {
                let away = app.world().get::<Body>(foe).unwrap().at - app.world().get::<Body>(hero).unwrap().at;
                wish(&mut app, hero, |i| (i.heavy, i.walk) = (true, Vec2::new(away.x, away.z).normalize()));
            }
            app.update();
            if i == 5 {
                assert!(vitals(&app, hero).stamina < 80.0);
            }
        }
        assert!(vitals(&app, foe).is_down());
        assert_eq!(app.world().resource::<Time<Fixed>>().timestep(), Duration::from_secs_f64(1.0 / 60.0));
    }

    fn until_hurt(app: &mut App, hero: Entity, seconds: usize) -> bool {
        (0..60 * seconds).any(|_| {
            app.update();
            lost(app, hero) > 0.0
        })
    }

    #[test]
    fn a_thistle_hurts_from_afar_and_misses_who_moves() {
        let (mut app, hero, thistle) = against(Dweller::Thistle, 8.0);
        assert!(until_hurt(&mut app, hero, 6));
        let away = app.world().get::<Body>(thistle).unwrap().at.distance(app.world().get::<Body>(hero).unwrap().at);
        assert!(away > 4.0);

        let (mut app, hero, _) = against(Dweller::Thistle, 8.0);
        for i in 0..60 * 6 {
            let way = if i / 90 % 2 == 0 { Vec2::X } else { Vec2::NEG_X };
            wish(&mut app, hero, |i| i.walk = way);
            app.update();
        }
        assert!(lost(&app, hero) <= 12.0, "hit for {}", lost(&app, hero));
    }

    #[test]
    fn a_boulder_rolls_over_who_stands_still() {
        let (mut app, hero, _) = against(Dweller::Boulder, 5.5);
        assert!(until_hurt(&mut app, hero, 5));
        assert_eq!(lost(&app, hero), 24.0);
    }

    #[test]
    fn a_tree_stops_a_boulder() {
        let (mut app, hero, boulder) = against(Dweller::Boulder, 5.5);
        let between = app.world().get::<Body>(hero).unwrap().at - Vec3::Z * 2.0;
        let world = &mut app.world_mut().resource_mut::<Place>().0;
        world.home_mut().solids.push(sylva_worldgen::Solid::round(Vec2::new(between.x, between.z), 0.6));
        world.settle();
        let stunned = (0..60 * 4).any(|_| {
            app.update();
            app.world().get::<Fighter>(boulder).unwrap().flinch > 1.0
        });
        assert!(stunned);
        assert_eq!(lost(&app, hero), 0.0);
    }

    #[test]
    fn the_elder_quakes_and_does_not_give_way_twice() {
        let (mut app, hero, elder) = against(Dweller::Elder, 6.0);
        let mut quaked = false;
        for _ in 0..60 * 3 {
            app.update();
            quaked |= app.world().get::<Fighter>(elder).unwrap().swing == Some(Attack::Quake);
        }
        assert!(quaked);
        let mut flinches = 0;
        for i in 0..60 * 5 {
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 100.0;
            wish(&mut app, hero, |w| w.heavy = i % 30 == 0);
            let before = app.world().get::<Fighter>(elder).unwrap().flinch;
            app.update();
            flinches += (app.world().get::<Fighter>(elder).unwrap().flinch > before) as i32;
        }
        assert!(flinches <= 1, "flinched {flinches} times");
    }

    #[test]
    fn enemies_leave_the_seed_they_carry() {
        let (mut app, hero, thistle) = against(Dweller::Thistle, 5.0);
        app.insert_resource(crate::loot::Luck::ripe());
        calm_down(&mut app, thistle);
        app.world_mut().get_mut::<Vitals>(thistle).unwrap().health = 1.0;
        wish(&mut app, hero, |i| i.attack = true);
        (0..90).for_each(|_| app.update());
        assert!(vitals(&app, thistle).is_down());
        assert!(!app.world().get::<Arms>(hero).unwrap().found.has(Seed::Thorn));
        for tick in 0..60 * 3 {
            wish(&mut app, hero, |i| {
                i.walk = Vec2::NEG_Y;
                i.reach_out = tick % 10 == 0;
            });
            app.update();
        }
        let arms = app.world().get::<Arms>(hero).unwrap();
        // Planted at once the first time.
        assert!(arms.found.has(Seed::Thorn) && arms.seeds.has(Seed::Thorn));
    }

    /// Those of the first glade, laid by hand. The first ones of its site.
    const GLADE: usize = 7;

    /// The real clearing, with its trees and rocks, and a hero a few steps from one lair.
    fn at_lair(which: usize, gap: f32) -> (App, Entity, Entity, Dweller) {
        let mut app = App::new();
        let mut world = World::new(7);
        let (kind, home) = world.home().lairs[which];
        world.home_mut().lairs.clear();
        let towards = (world.home().spawn - home).with_y(0.0).normalize();
        let at = home + towards * gap;
        let at = at.with_y(world.terrain.surface(at.x, at.z));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app
            .world_mut()
            .spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at)))
            .id();
        let foe = app.world_mut().spawn(foe(kind, home, 3)).id();
        app.update();
        (app, hero, foe, kind)
    }

    #[test]
    fn everyone_can_leave_their_lair_and_strike() {
        for which in 0..GLADE {
            let (mut app, hero, _, kind) = at_lair(which, 5.5);
            assert!(until_hurt(&mut app, hero, 20), "the {kind:?} of lair {which} never reaches its prey");
        }
    }

    #[test]
    fn a_pounce_hurts_only_who_stays_where_it_lands() {
        let hurt = |walk: Vec2| {
            let (mut app, hero, foe) = against(Dweller::Stalker, 6.5);
            calm_down(&mut app, foe);
            wish(&mut app, foe, |i| (i.heavy, i.face) = (true, Some(Vec2::Y)));
            let blow = Attack::Pounce.blow();
            let mut first = None;
            for tick in 0..150 {
                if tick as f32 / 60.0 > blow.windup * 0.6 {
                    wish(&mut app, hero, |i| (i.walk, i.run) = (walk, true));
                }
                app.update();
                if lost(&app, hero) > 0.0 && first.is_none() {
                    first = Some(tick as f32 / 60.0);
                }
            }
            (lost(&app, hero), first)
        };
        let (harm, when) = hurt(Vec2::ZERO);
        assert_eq!(harm, 26.0 * super::might(Dweller::Stalker));
        assert!(when.unwrap() > Attack::Pounce.blow().windup + 0.4, "hurt in the air, after {when:?} s");
        assert_eq!(hurt(Vec2::X), (0.0, None));
    }

    /// The one enemy of the clearing that forgives nothing.
    #[test]
    fn a_careless_mage_loses_to_a_stalker() {
        let (mut app, hero, foe) = against(Dweller::Stalker, 7.0);
        for tick in 0..60 * 60 {
            let at = |who| app.world().get::<Body>(who).unwrap().at;
            let gap = at(foe) - at(hero);
            wish(&mut app, hero, |i| (i.face, i.attack) = (Some(Vec2::new(gap.x, gap.z).normalize_or_zero()), tick % 20 == 0));
            app.update();
            if vitals(&app, hero).is_down() {
                println!("fell after {} s, with {} left", tick / 60, vitals(&app, foe).health);
                return;
            }
            assert!(!vitals(&app, foe).is_down(), "the stalker lost after {} s", tick / 60);
        }
        panic!("nobody won");
    }

    /// Someone who shoots, and rolls away from most blows, should win with some wounds.
    #[test]
    fn a_careful_mage_can_beat_everyone() {
        for which in 0..GLADE {
            let (mut app, hero, foe, kind) = at_lair(which, 5.5);
            // Hunters and guardians are measured in `bout.rs`: they take more than care.
            if kind.guards() || kind.hunts_alone() {
                continue;
            }
            let mut won = None;
            for tick in 0..60 * 150 {
                let body = |app: &App, who| app.world().get::<Body>(who).unwrap().at;
                let gap = body(&app, foe) - body(&app, hero);
                let ahead = Vec2::new(gap.x, gap.z).normalize_or_zero();
                let blow = app.world().get::<Fighter>(foe).unwrap();
                let left = blow.swing.map(|a| a.blow().windup - blow.since);
                let danger = left.is_some_and(|left| (0.0..0.12).contains(&left)) && gap.length() < 9.0;
                wish(&mut app, hero, |intent| {
                    intent.face = Some(ahead);
                    intent.walk = if danger { ahead.perp() } else if gap.length() < 5.0 { -ahead } else { Vec2::ZERO };
                    intent.roll = danger;
                    intent.attack = !danger && tick % 20 == 0;
                });
                app.update();
                if vitals(&app, hero).is_down() || vitals(&app, foe).is_down() {
                    won = Some((vitals(&app, foe).is_down(), tick / 60, lost(&app, hero), lost(&app, foe)));
                    break;
                }
            }
            println!("{kind:?} of lair {which}: {won:?}");
            assert!(won.is_some_and(|(won, ..)| won), "{kind:?} of lair {which}: {won:?}");
        }
    }

    /// Three hollows around a hero, who gets back all health at every tick.
    fn pack() -> (App, Entity, Vec<Entity>) {
        let (mut app, hero, first) = duel(5.0);
        let at = app.world().get::<Body>(hero).unwrap().at;
        let more = [Vec3::new(3.0, 0.0, -5.0), Vec3::new(-3.0, 0.0, -5.0)].map(|gap| app.world_mut().spawn(foe(Dweller::Hollow, at + gap, 11)).id());
        (app, hero, vec![first, more[0], more[1]])
    }

    #[test]
    fn a_pack_strikes_in_turns_and_from_all_sides() {
        let (mut app, hero, foes) = pack();
        let (mut starts, mut widest): (Vec<Vec<usize>>, f32) = (vec![Vec::new(); 3], 0.0);
        for tick in 0..60 * 25 {
            let mut vitals = app.world_mut().get_mut::<Vitals>(hero).unwrap();
            vitals.health = vitals.health_most;
            app.update();
            let mut coming = 0;
            for (foe, starts) in foes.iter().zip(&mut starts) {
                let fighter = app.world().get::<Fighter>(*foe).unwrap();
                let before_it_lands = fighter.swing.is_some_and(|attack| fighter.since < attack.blow().windup + attack.blow().strike);
                coming += before_it_lands as usize;
                if before_it_lands && fighter.since == 0.0 && starts.last().is_none_or(|last| tick - last > 5) {
                    starts.push(tick);
                }
            }
            assert!(coming <= super::TURNS, "{coming} at once");
            let at = |who| app.world().get::<Body>(who).unwrap().at;
            let ways: Vec<Vec3> = foes.iter().map(|foe| (at(*foe) - at(hero)).with_y(0.0).normalize()).collect();
            widest = widest.max(ways[0].angle_between(ways[1]).max(ways[0].angle_between(ways[2])).max(ways[1].angle_between(ways[2])));
        }
        assert!(starts.iter().all(|starts| starts.len() >= 4), "everyone has a turn: {starts:?}");
        let mut all = starts.concat();
        all.sort_unstable();
        assert!(all.windows(2).all(|two| two[1] - two[0] >= 25), "too close to each other: {all:?}");
        assert!(widest > 1.6, "they stay side by side: {widest}");
    }

    #[test]
    fn whoever_sees_someone_calls_those_around() {
        let (mut app, hero, first) = duel(8.0);
        let home = app.world().get::<Body>(first).unwrap().at;
        // One close to the first, one close to that one only.
        let more = [Vec3::new(2.0, 0.0, -5.0), Vec3::new(2.0, 0.0, -12.0)].map(|gap| app.world_mut().spawn(foe(Dweller::Thistle, home + gap, 11)).id());
        (0..20).for_each(|_| app.update());
        let hunts = |foe| app.world().get::<Brain>(foe).unwrap().mood != super::Mood::Rest;
        assert_eq!((hunts(first), hunts(more[0]), hunts(more[1])), (true, true, false));
        assert!(app.world().get::<Body>(hero).is_some());
    }

    /// How many of 24 bolts hurt a hollow that never strikes back, all light or with roots between.
    #[test]
    fn an_enemy_learns_what_is_repeated() {
        let leaps = |mixed: bool| {
            let (mut app, hero, foe) = duel(7.0);
            let mut leaps = 0;
            for cast in 0..12 {
                let gap = app.world().get::<Body>(foe).unwrap().at - app.world().get::<Body>(hero).unwrap().at;
                let ahead = Vec2::new(gap.x, gap.z).normalize_or_zero();
                wish(&mut app, hero, |i| (i.attack, i.heavy, i.face) = (!mixed || cast % 3 != 2, mixed && cast % 3 == 2, Some(ahead)));
                let mut rolled = false;
                for _ in 0..70 {
                    for who in [hero, foe] {
                        let mut vitals = app.world_mut().get_mut::<Vitals>(who).unwrap();
                        (vitals.health, vitals.stamina) = (vitals.health_most, 100.0);
                    }
                    // Kept at a distance: this is about bolts.
                    let mut intent = app.world_mut().get_mut::<Intent>(foe).unwrap();
                    intent.attack = false;
                    app.update();
                    rolled |= app.world().get::<Body>(foe).unwrap().roll > 0.0;
                }
                leaps += rolled as i32;
            }
            leaps
        };
        assert!(leaps(false) >= 1, "never learnt");
        assert_eq!(leaps(true), 0, "leapt aside from someone who changes");
    }

    /// The same careful mage, against each half of the glade with everyone who lives there.
    #[test]
    fn a_careful_mage_can_beat_a_pack() {
        for side in [-1.0f32, 1.0] {
            let mut world = World::new(7);
            let lairs: Vec<_> = world.home().lairs.iter().copied().filter(|(kind, at)| (4.0..40.0).contains(&(at.x * side)) && (-60.0..-20.0).contains(&at.z) && *kind != Dweller::Elder).collect();
            assert_eq!(lairs.len(), 2, "{lairs:?}");
            world.home_mut().lairs.clear();
            let middle = lairs.iter().map(|(_, at)| *at).sum::<Vec3>() / 2.0;
            let at = middle + Vec3::new(-side * 9.0, 0.0, 0.0);
            let at = at.with_y(world.terrain.surface(at.x, at.z));
            let mut app = App::new();
            app.insert_resource(Place(world))
                .add_plugins((TimePlugin, SimPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
            let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
            let foes: Vec<Entity> = lairs.iter().enumerate().map(|(i, (kind, home))| app.world_mut().spawn(foe(*kind, *home, 3 + i as u32 * 2)).id()).collect();
            app.update();
            let mut end = None;
            for tick in 0..60 * 200 {
                let here = app.world().get::<Body>(hero).unwrap().at;
                let alive: Vec<Entity> = foes.iter().copied().filter(|foe| !vitals(&app, *foe).is_down()).collect();
                if vitals(&app, hero).is_down() || alive.is_empty() {
                    end = Some((alive.len(), tick / 60, lost(&app, hero)));
                    break;
                }
                let gap = |foe: &Entity| { let gap = app.world().get::<Body>(*foe).unwrap().at - here; Vec2::new(gap.x, gap.z) };
                let prey = alive.iter().min_by(|a, b| gap(a).length().total_cmp(&gap(b).length())).unwrap();
                let ahead = gap(prey).normalize_or_zero();
                let danger = alive.iter().find(|foe| {
                    let fighter = app.world().get::<Fighter>(**foe).unwrap();
                    fighter.swing.is_some_and(|a| (0.0..0.12).contains(&(a.blow().windup - fighter.since))) && gap(foe).length() < 9.0
                });
                let danger = danger.map(|foe| gap(foe).normalize_or_zero().perp());
                let far = gap(prey).length();
                wish(&mut app, hero, |intent| {
                    intent.face = Some(ahead);
                    intent.walk = danger.unwrap_or(if far < 5.0 { -ahead } else if far > 9.0 { ahead } else { Vec2::ZERO });
                    intent.run = far < 4.0;
                    intent.roll = danger.is_some();
                    // Roots now and then, so that nobody gets used to bolts.
                    intent.attack = danger.is_none() && tick % 20 == 0 && tick % 100 != 0;
                    intent.heavy = danger.is_none() && tick % 100 == 0;
                });
                app.update();
            }
            println!("pack on side {side}: left, seconds, wounds: {end:?}");
            assert!(end.is_some_and(|(left, ..)| left == 0), "side {side}: {end:?}");
        }
    }

    #[test]
    fn heart_fruits_give_health_up_to_a_limit() {
        use crate::loot::{Fallen, Gift, HEALTH_LIMIT};
        let (mut app, hero, foe) = duel(12.0);
        calm_down(&mut app, foe);
        let at = app.world().get::<Body>(hero).unwrap().at;
        for eaten in 1..=5 {
            app.world_mut().spawn(Fallen::new(Gift::HeartFruit, at));
            (0..60).for_each(|_| app.update());
            assert_eq!(app.world_mut().query::<&Fallen>().iter(app.world()).count(), 1, "taken without asking");
            wish(&mut app, hero, |i| i.reach_out = true);
            (0..30).for_each(|_| app.update());
            assert_eq!(vitals(&app, hero).health, (100.0 + 20.0 * eaten as f32).min(HEALTH_LIMIT));
        }
    }

    #[test]
    fn an_enemy_mends_once_its_prey_is_dead() {
        let (mut app, hero, foe) = against(Dweller::Elder, 4.0);
        (0..30).for_each(|_| app.update());
        let mut wounded = app.world_mut().get_mut::<Vitals>(foe).unwrap();
        (wounded.health, wounded.calm) = (100.0, 0.0);
        (0..60).for_each(|_| app.update());
        assert!(vitals(&app, foe).health <= 100.0, "not during the fight");
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
        // Kept away, as after a return to a distant place.
        app.world_mut().get_mut::<Vitals>(hero).unwrap().down = -20.0;
        (0..60 * 6).for_each(|_| app.update());
        assert_eq!(lost(&app, foe), 0.0);
    }

    fn with_daggers(kind: Dweller, gap: f32) -> (App, Entity, Entity) {
        let (mut app, hero, foe) = against(kind, gap);
        calm_down(&mut app, foe);
        app.world_mut().get_mut::<Arms>(hero).unwrap().gear.kind = Weapon::Daggers;
        (app, hero, foe)
    }

    fn sow(app: &mut App, hero: Entity, seed: Seed) {
        app.world_mut().get_mut::<Arms>(hero).unwrap().seeds.toggle(seed);
    }

    /// Turns the enemy so that it looks at the hero, or away.
    fn turn(app: &mut App, foe: Entity, at_hero: bool) {
        app.world_mut().get_mut::<Body>(foe).unwrap().yaw = if at_hero { std::f32::consts::PI } else { 0.0 };
    }

    fn press(app: &mut App, hero: Entity, heavy: bool, ticks: usize) {
        wish(app, hero, |i| (i.attack, i.heavy, i.face) = (!heavy, heavy, Some(Vec2::NEG_Y)));
        (0..ticks).for_each(|_| app.update());
    }

    #[test]
    fn daggers_hurt_twice_as_much_from_behind() {
        let hurt = |at_hero: bool| {
            let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
            turn(&mut app, foe, at_hero);
            press(&mut app, hero, false, 25);
            lost(&app, foe)
        };
        assert_eq!((hurt(true), hurt(false)), (7.0, 14.0));
    }

    #[test]
    fn a_dash_goes_through_untouched_and_ends_in_their_back() {
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 3.0);
        turn(&mut app, foe, true);
        // The claw comes down while the hero passes.
        wish(&mut app, foe, |i| i.attack = true);
        (0..32).for_each(|_| app.update());
        press(&mut app, hero, true, 34);
        let at = |app: &App, who| app.world().get::<Body>(who).unwrap().at;
        assert!(at(&app, hero).z < at(&app, foe).z - 0.8, "did not get past");
        assert_eq!(lost(&app, hero), 0.0);
        assert_eq!(lost(&app, foe), 14.0);
        // The next cut finds their back, even with the camera still looking the way it went.
        wish(&mut app, hero, |i| (i.attack, i.face, i.look) = (true, None, Some(Vec2::NEG_Y)));
        (0..25).for_each(|_| app.update());
        // The claw was dodged at the last moment, so this one also finds the enemy open.
        assert_eq!(lost(&app, foe), 14.0 + 14.0 * crate::spell::OPEN_HURTS);
    }

    #[test]
    fn seeds_act_their_own_way_on_daggers() {
        // Frost: the path of a dash holds whoever was crossed.
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 3.0);
        sow(&mut app, hero, Seed::Frost);
        press(&mut app, hero, true, 40);
        assert!(app.world().get::<Fighter>(foe).unwrap().held > 0.0);

        // Thorn: a cut goes on hurting.
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
        turn(&mut app, foe, true);
        sow(&mut app, hero, Seed::Thorn);
        press(&mut app, hero, false, 25);
        let first = lost(&app, foe);
        (0..240).for_each(|_| app.update());
        assert!((14.0..23.0).contains(&lost(&app, foe)) && lost(&app, foe) > first, "{first} then {}", lost(&app, foe));

        // Bloom: only a blade in the back heals.
        for (at_hero, heals) in [(true, false), (false, true)] {
            let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
            turn(&mut app, foe, at_hero);
            sow(&mut app, hero, Seed::Bloom);
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 50.0;
            app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 0.0;
            press(&mut app, hero, false, 25);
            assert_eq!(vitals(&app, hero).health > 50.0, heals);
        }
    }

    #[test]
    fn who_bleeds_to_death_still_leaves_a_seed() {
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
        app.insert_resource(crate::loot::Luck::ripe());
        sow(&mut app, hero, Seed::Thorn);
        turn(&mut app, foe, true);
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 9.0;
        press(&mut app, hero, false, 90);
        assert!(vitals(&app, foe).is_down());
        assert_eq!(app.world_mut().query::<&crate::loot::Fallen>().iter(app.world()).count(), 1);
    }

    #[test]
    fn weapons_are_swapped_at_the_heart_tree_only() {
        let (mut app, hero, foe) = duel(12.0);
        calm_down(&mut app, foe);
        app.world_mut().entity_mut(hero).insert(Arms::hero());
        let swap = |app: &mut App| {
            wish(app, hero, |i| i.hold = Some(Own::Gear(0)));
            app.update();
            app.world().get::<Arms>(hero).unwrap().weapon()
        };
        assert_eq!(swap(&mut app), Weapon::Staff);
        let rest = app.world().resource::<Place>().0.home().rest;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = rest + Vec3::Z * 1.2;
        assert_eq!(swap(&mut app), Weapon::Daggers);
        assert_eq!(swap(&mut app), Weapon::Staff);
    }

    /// Someone who strikes between blows and dashes through them should win too.
    #[test]
    fn a_careful_assassin_can_beat_everyone() {
        for which in 0..GLADE {
            let (mut app, hero, foe, kind) = at_lair(which, 5.5);
            // Hunters and guardians are measured in `bout.rs`: they take more than care.
            if kind.guards() || kind.hunts_alone() {
                continue;
            }
            app.world_mut().get_mut::<Arms>(hero).unwrap().gear.kind = Weapon::Daggers;
            let mut won = None;
            for tick in 0..60 * 150 {
                let at = |app: &App, who| app.world().get::<Body>(who).unwrap().at;
                let gap = at(&app, foe) - at(&app, hero);
                let ahead = Vec2::new(gap.x, gap.z).normalize_or_zero();
                let blow = app.world().get::<Fighter>(foe).unwrap();
                let left = blow.swing.map(|a| a.blow().windup - blow.since);
                // Straight ahead of the elder there is a gap between its roots, a few steps away.
                let quake = blow.swing == Some(Attack::Quake) && blow.since < 2.7;
                let danger = !quake && left.is_some_and(|left| (0.0..0.2).contains(&left));
                let ready = vitals(&app, hero).stamina > 50.0;
                // Nothing comes back by itself: the flasks are part of the fight.
                let hurt = vitals(&app, hero).health < 55.0;
                wish(&mut app, hero, |intent| {
                    intent.face = Some(ahead);
                    intent.walk = if quake { if gap.length() < 3.4 { -ahead } else { Vec2::ZERO } } else { ahead };
                    intent.run = gap.length() > 4.0;
                    intent.drink = hurt && !danger;
                    intent.heavy = danger && gap.length() < 6.0;
                    intent.attack = !danger && !quake && ready && gap.length() < 2.6 && tick % 10 == 0;
                });
                app.update();
                if vitals(&app, hero).is_down() || vitals(&app, foe).is_down() {
                    won = Some((vitals(&app, foe).is_down(), tick / 60, lost(&app, hero), lost(&app, foe)));
                    break;
                }
            }
            println!("daggers, {kind:?} of lair {which}: {won:?}");
            assert!(won.is_some_and(|(won, ..)| won), "{kind:?} of lair {which}: {won:?}");
        }
    }

    fn power(app: &mut App, hero: Entity, power: u32, knack: Option<crate::arms::Knack>) {
        let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
        (arms.gear.power, arms.gear.knack) = (power, knack);
    }

    #[test]
    fn a_powerful_weapon_hurts_more() {
        let (mut app, hero, foe) = duel(6.0);
        calm_down(&mut app, foe);
        power(&mut app, hero, 20, None);
        wish(&mut app, hero, |i| i.attack = true);
        (0..60).for_each(|_| app.update());
        assert_eq!(lost(&app, foe), 14.0);
    }

    #[test]
    fn ember_burns_those_beside_the_target() {
        let (mut app, hero, near) = duel(6.0);
        calm_down(&mut app, near);
        let at = app.world().get::<Body>(near).unwrap().at;
        let mut add = |x: f32| app.world_mut().spawn(foe(Dweller::Hollow, at + Vec3::X * x, 5)).remove::<Brain>().id();
        let (beside, far) = (add(1.8), add(6.0));
        sow(&mut app, hero, Seed::Ember);
        wish(&mut app, hero, |i| i.attack = true);
        (0..60).for_each(|_| app.update());
        assert!(lost(&app, near) > 7.0 && lost(&app, beside) > 2.0);
        assert_eq!((lost(&app, far), lost(&app, hero)), (0.0, 0.0));
    }

    #[test]
    fn a_kill_with_ember_daggers_blasts() {
        let (mut app, hero, foe_) = with_daggers(Dweller::Hollow, 1.5);
        let at = app.world().get::<Body>(foe_).unwrap().at;
        let beside = app.world_mut().spawn(foe(Dweller::Hollow, at + Vec3::Z * -1.9, 5)).remove::<Brain>().id();
        sow(&mut app, hero, Seed::Ember);
        press(&mut app, hero, false, 25);
        assert_eq!(lost(&app, beside), 0.0, "a light cut does not");
        app.world_mut().get_mut::<Vitals>(foe_).unwrap().health = 1.0;
        press(&mut app, hero, false, 40);
        assert!(vitals(&app, foe_).is_down());
        assert!(lost(&app, beside) >= 18.0);
    }

    #[test]
    fn knacks_do_what_they_say() {
        use crate::arms::Knack;
        // Reaper: only near the end.
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
        turn(&mut app, foe, true);
        power(&mut app, hero, 10, Some(Knack::Reaper));
        let mut hurt = app.world_mut().get_mut::<Vitals>(foe).unwrap();
        (hurt.health, hurt.calm) = (20.0, 0.0);
        press(&mut app, hero, false, 25);
        assert_eq!(vitals(&app, foe).health, 20.0 - 7.0 * 1.5);
        // Harvest: a kill heals.
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 1.0;
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 50.0;
        power(&mut app, hero, 10, Some(Knack::Harvest));
        press(&mut app, hero, false, 25);
        assert!(vitals(&app, foe).is_down() && vitals(&app, hero).health >= 50.0 + crate::fight::HARVEST);
        // Winter: the third cut holds.
        let (mut app, hero, foe) = with_daggers(Dweller::Hollow, 1.5);
        turn(&mut app, foe, true);
        power(&mut app, hero, 10, Some(Knack::Winter));
        press(&mut app, hero, false, 20);
        press(&mut app, hero, false, 20);
        assert_eq!(app.world().get::<Fighter>(foe).unwrap().held, 0.0);
        press(&mut app, hero, false, 25);
        assert!(app.world().get::<Fighter>(foe).unwrap().held > 0.0);
        // Breath: half the effort.
        let spent = |knack| {
            let (mut app, hero, foe) = duel(9.0);
            calm_down(&mut app, foe);
            power(&mut app, hero, 10, knack);
            wish(&mut app, hero, |i| i.heavy = true);
            (0..3).for_each(|_| app.update());
            100.0 - vitals(&app, hero).stamina
        };
        assert_eq!(spent(Some(Knack::Breath)) * 2.0, spent(None));
    }

    #[test]
    fn a_chest_opens_once_and_fills_the_bag() {
        use crate::{arms::BAG, loot::{Chest, Fallen, Gift}};
        let mut app = App::new();
        app.insert_resource(Place(World::new(7)))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        app.update();
        let (at, yaw) = app.world().resource::<Place>().0.home().chests[0];
        let front = at + bevy_math::Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 1.2;
        let hero = app.world_mut().spawn((Player(0), Arms::hero(), Body::new(front), Fighter::new(Side::Heroes), Vitals::hero(front))).id();
        // The chest, then what was in it, and once more for nothing.
        for _ in 0..4 {
            wish(&mut app, hero, |i| i.reach_out = true);
            (0..200).for_each(|_| app.update());
        }
        let world = app.world_mut();
        assert_eq!(world.query::<&Chest>().iter(world).filter(|chest| chest.open).count(), 1);
        let arms = world.get::<Arms>(hero).unwrap();
        let first = crate::loot::first_seeds(7)[0];
        assert!(arms.found.has(first) && arms.seeds.has(first));
        assert_eq!(arms.bag.len(), 3);
        let found = *arms.bag.last().unwrap();
        assert!(found.power > 10 && found.knack.is_none());

        // A better one of the same kind can be held anywhere, but not in a fight. Another kind
        // waits at the root.
        let kind = arms.weapon();
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 0.0;
        wish(&mut app, hero, |i| i.hold = Some(Own::Gear(1)));
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + Vec3::Z * 9.0;
        app.update();
        assert!(app.world().get::<Arms>(hero).unwrap().gear != found);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 9.0;
        wish(&mut app, hero, |i| i.hold = Some(Own::Gear(1)));
        app.update();
        assert_eq!(app.world().get::<Arms>(hero).unwrap().gear == found, found.kind == kind);

        // With a full bag, weapons stay on the ground.
        let reach = |app: &mut App| {
            wish(app, hero, |i| i.reach_out = true);
            (0..60).for_each(|_| app.update());
            let left = app.world_mut().query::<&Fallen>().iter(app.world()).count();
            (left, app.world().get::<Arms>(hero).unwrap().bag.len())
        };
        app.world_mut().get_mut::<Arms>(hero).unwrap().bag = vec![found; BAG];
        let here = app.world().get::<Body>(hero).unwrap().at;
        app.world_mut().spawn(Fallen::new(Gift::Gear(found), here));
        (0..60).for_each(|_| app.update());
        assert_eq!(reach(&mut app), (1, BAG));
        // One put down makes room, and stays there for whoever wants it.
        wish(&mut app, hero, |i| i.toss = Some(Own::Gear(BAG - 1)));
        (0..60).for_each(|_| app.update());
        assert_eq!(reach(&mut app), (1, BAG));
        (0..60 * 200).for_each(|_| app.update());
        assert_eq!(app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| fallen.dropped).count(), 1);
        app.world_mut().get_mut::<Arms>(hero).unwrap().bag.truncate(2);
        assert_eq!(reach(&mut app), (0, 3));
        // Clothes too are put down, even those that are worn, and somebody else can have them.
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 9.0;
        let hat = app.world().get::<Arms>(hero).unwrap().outfit.at(crate::wear::Spot::Hat).expect("the hat of the first chest");
        let friend = app.world_mut().spawn((Player(1), Arms::hero(), Body::new(here), Fighter::new(Side::Heroes), Vitals::hero(here))).id();
        wish(&mut app, hero, |i| i.toss = Some(Own::Worn(crate::wear::Spot::Hat)));
        (0..60).for_each(|_| app.update());
        assert_eq!(app.world().get::<Arms>(hero).unwrap().clothes().count(), 0);
        wish(&mut app, friend, |i| i.reach_out = true);
        (0..60).for_each(|_| app.update());
        assert_eq!(app.world().get::<Arms>(friend).unwrap().outfit.at(crate::wear::Spot::Hat), Some(hat));
    }

    #[test]
    fn weapons_are_found_at_the_right_pace() {
        use crate::{arms::Rank, loot::Luck};
        let mut luck = Luck::new(99);
        let found: Vec<_> = (0..2000).map(|_| luck.find(0.2, 0)).collect();
        let rare = found.iter().filter(|gear| gear.rank == Rank::Rare).count();
        assert!((300..500).contains(&rare), "{rare} rare ones");
        assert!(found.iter().all(|gear| (11..=20).contains(&gear.power) && (1..=3).contains(&gear.slots) && (gear.rank == Rank::Rare) == gear.knack.is_some()));
    }

    /// Weapons stop getting better at some distance, so enemies have to stop there too.
    #[test]
    fn nothing_grows_beyond_the_first_tree() {
        use super::{growth, strengthen};
        let edge = growth(sylva_worldgen::first_tree::FAR_AWAY as u32);
        assert_eq!((growth(3), growth(40)), (3, edge));
        let mut app = App::new();
        let world = app.world_mut();
        let mut born = |far| {
            let id = world.spawn(foe(Dweller::Hollow, Vec3::ZERO, 1)).id();
            strengthen(&mut world.commands().entity(id), Dweller::Hollow, Vec3::ZERO, far);
            world.flush();
            (world.get::<Vitals>(id).unwrap().health_most, world.get::<Arms>(id).unwrap().gear.power)
        };
        assert_eq!(born(40), born(edge));
        assert!(born(edge).0 > born(2).0);
        // The best weapon out there is no better either.
        let best = |far| (0..400).map(|i| crate::loot::Luck::new(i * 77 + 5).find(1.0, far).power).max();
        assert_eq!(best(40), best(edge));
    }

    #[test]
    fn a_long_fight_does_not_run_out_of_count() {
        let mut brain = super::Brain::new(Vec3::ZERO, 1);
        for _ in 0..300 {
            brain.suffer(false);
            brain.hurt_by.2 = 1.0;
        }
        assert_eq!(brain.hurt_by.1, u8::MAX);
    }
}
