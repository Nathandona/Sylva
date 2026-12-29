//! Sap and spells. Sap is drawn by fighting well, never by waiting, and each seed planted in the
//! weapon gives one spell. Spells prepare enemies, a blow or another spell sets that off.

use crate::{
    newspells::{self, *},
    book::{Combo, Deed},
    gale,
    skills::{Skill, Spell},
    spells::{
        self, Aimed,
        cinders::{self, CINDER, CINDERS_HURT},
        meteor::{self, METEOR_FALLS, SHOWER},
        sleeping::{self, DOZY_PACE, WAKES_HURT},
        step, updraft,
    },
    Gait, Place,
    frostthorn::{self, HUNGRY, SLOWEST, BRITTLE, ICE_SLOWS},
    answers::{Answer, RINGS_AWAY},
    arms::{Arms, Attack, Seed, Seeds, Shape, Weapon},
    fight::{Everyone, FLINCH, Fighter, Side, Struck, Vitals},
    magic::{Burst, Shot},
    shield::{Guarded, Stopped},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

/// How much sap a hero holds.
pub const SAP_MOST: f32 = 100.0;
/// What draws it: a light hit, a heavy one, a perfect dodge, a shot sent back, a reaction.
pub const LIGHT_SAP: f32 = 3.0;
pub const HEAVY_SAP: f32 = 8.0;
pub const DODGE_SAP: f32 = 20.0;
pub const RETURN_SAP: f32 = 25.0;
pub const REACTION_SAP: f32 = 10.0;
/// How many of those that one attack touches give sap.
const COUNTS: u8 = 2;

/// A blow that would have landed this early in a roll or a dash was dodged perfectly.
pub const PERFECT: f32 = 0.15;
/// Its owner is then open for this long, and the next hit hurts this much more.
pub const OPEN: f32 = 1.0;
pub const OPEN_HURTS: f32 = 1.5;

/// How far a spell goes, and how far ahead it falls with nobody to aim at.
pub const FAR: f32 = 11.0;
pub const AHEAD: f32 = 7.0;

/// The ice prison: how wide, how long it holds, how long it holds the tough ones marked, how long
/// they are slowed, and what it hurts.
pub const PRISON: f32 = 2.4;
pub const FROZEN: f32 = 2.5;
const TOUGH_FROZEN: f32 = 1.2;
const PRISON_HURTS: f32 = 24.0;
/// The brambles: half the width of the wall, how far from its line they catch, how long they stand,
/// how long whoever touched them bleeds, how much each second, and how much of their pace is left.
pub const WALL: f32 = 3.0;
pub const THICK: f32 = 0.7;
pub const WALL_LASTS: f32 = 6.0;
pub const GASHED: f32 = 4.0;
pub(crate) const GASH: f32 = 10.0;
const MIRED: f32 = 0.5;
/// The lotus: how wide, how long, how much it gives each second and in all.
pub const LOTUS: f32 = 2.6;
pub const LOTUS_LASTS: f32 = 6.0;
const LOTUS_GIVES: f32 = 10.0;
const LOTUS_HOLDS: f32 = 25.0;
/// The fire seed: how long it falls, how wide it bursts, what it hurts, and how long the ground
/// stays hot enough to set a whirlwind alight.
pub const FALLS: f32 = 0.7;
pub const FIRE: f32 = 3.0;
const FIRE_HURTS: f32 = 70.0;
pub const HOT: f32 = 3.0;
/// The whirlwind: how long, how far it pulls, how fast at most, how wide it hurts, and how much each
/// second, alone and on fire. Set alight late, it still burns this long.
pub const WHIRL_LASTS: f32 = 3.0;
pub const PULLS: f32 = 5.0;
const PULL_SPEED: f32 = 7.0;
pub const WHIRL: f32 = 3.0;
const WHIRL_HURTS: f32 = 10.0;
const WHIRL_BURNS: f32 = 20.0;
const BURNS_ON: f32 = 1.5;
/// Daggers. Frost: how far the leap back goes and how long it takes.
pub(crate) const BACK: (f32, f32) = (5.0, 0.35);
/// Thorn: the same for the dash that leaves brambles.
const FORTH: (f32, f32) = (6.0, 0.25);
/// Bloom: how long the mark stays, the share of each hit on it that heals, and how much in all.
pub const MARKED: f32 = 6.0;
const DRAINS: f32 = 0.4;
const DRAINS_MOST: f32 = 25.0;
/// Ember: how long the seed waits, and what it hurts when set off from behind, or by itself.
pub const STUCK: f32 = 6.0;
const SET_OFF: f32 = 100.0;
const BY_ITSELF: f32 = 55.0;
/// Gale: speed of the throw up (about 3 m), seconds in the air, speed of the dive at most, what it
/// hurts its target and those around, how wide, and how fast they are thrown back.
const UP: f32 = 17.7;
const ALOFT: f32 = 0.74;
const DIVES: f32 = 16.0;
const DIVE_HURTS: f32 = 70.0;
const GUST_HURTS: f32 = 20.0;
pub const GUST: f32 = 2.5;
const BLOWN: f32 = 16.0;
/// Sword and shield. Frost: how far the fan of ice reaches, and half its angle.
pub const FAN: f32 = 5.5;
pub const FAN_HALF: f32 = 0.85;
/// Thorn: how far out the ring of brambles stands, and how many lengths close it.
pub const RING: f32 = 2.6;
const LINKS: usize = 6;
/// Bloom: how long the lotus stays on the shield, and what each blow it stops gives back.
pub const WARD: f32 = 7.0;
pub const WARD_HEALS: f32 = 10.0;
/// Ember: how far the charge goes and how long it takes, how close it catches, what it hurts, and
/// how strong the burst at its end is, compared to the fire seed of a staff.
const CHARGE: (f32, f32) = (7.0, 0.35);
const RUNS_OVER: f32 = 1.3;
const CHARGE_HURTS: f32 = 30.0;
const CHARGE_BURSTS: f32 = 0.65;
/// Gale: how wide the great sweep is, what it hurts, and how fast it throws.
pub const SWEEP: f32 = 4.2;
const SWEEP_HURTS: f32 = 35.0;
const SWEEP_BLOWN: f32 = 19.0;
/// Seeds of the shield. Thorn: what a blow on it costs the attacker. Bloom: what a parry gives back.
/// Gale: how hard it throws the attacker back. How close they must be.
const PRICKS: f32 = 9.0;
const PARRY_BLOOMS: f32 = 22.0;
const PARRY_THROWS: f32 = 13.0;
const AT_ARMS: f32 = 5.0;
/// The short stop of whom a reaction happens to, longer than that of a blow.
const REACT_FREEZE: f32 = 0.11;
/// How long what only shows stays.
const SHOWS: f32 = 0.5;
/// For the book: how long a pull counts after it ends, and how close two meteors must fall.
pub(crate) const PULLED: f32 = 1.0;

/// Shatter: what it hurts the frozen one, those around it, and how far.
const SHATTERS: f32 = 40.0;
const SPLINTERS: f32 = 15.0;
pub const SPLINTERED: f32 = 2.5;
/// Ignite: the rest of the bleeding, at once and this much more.
const IGNITES: f32 = 1.5;
/// How long after it whoever was set alight cannot be again, whoever lights it.
pub const IGNITES_AGAIN: f32 = 1.0;
/// Slam: how long a throw counts, how fast one must still go to be stunned, how long, and the hurt.
const THROWN: f32 = 0.4;
const SLAM_SPEED: f32 = 3.0;
pub const STUN: f32 = 1.2;
const SLAMS: f32 = 8.0;
/// How far hot ground burns around where an explosion was.
const HOT_REACH: f32 = 1.6;

/// The sap a spell of this seed takes.
pub fn cost(seed: Seed) -> f32 {
    match seed {
        Seed::Bloom => 40.0,
        Seed::Thorn => 45.0,
        Seed::Frost | Seed::Gale => 50.0,
        Seed::Ember => 60.0,
    }
}

/// Whether an attack flies, so that whoever let it go is out of reach.
pub(crate) fn is_shot(attack: Attack) -> bool {
    matches!(attack.blow().shape, Shape::Shot { .. })
}

/// The sap that a hit of this attack draws. Blasts, gusts and spells give none by themselves.
pub(crate) fn drawn_by(attack: Attack) -> f32 {
    match attack {
        Attack::Bolt | Attack::SecondBolt | Attack::GreatBolt | Attack::Push | Attack::Slash | Attack::BackSlash | Attack::CrossCut | Attack::Cut | Attack::BackCut | Attack::Cleave => LIGHT_SAP,
        Attack::Roots | Attack::Dash | Attack::Riposte | Attack::Bash => HEAVY_SAP,
        _ => 0.0,
    }
}

/// What a spell left on someone. Only spells write it, except for who was thrown by a gale seed and
/// who is open after a perfect dodge.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Marks {
    /// Seconds left of being frozen by a spell: a heavy blow shatters.
    pub frozen: f32,
    /// Seconds left in brambles, which slow.
    pub mired: f32,
    /// Seconds left of bleeding from brambles, how much each second, and who grew them.
    pub bleeding: f32,
    gash: f32,
    #[serde(skip)]
    cut_by: Option<Entity>,
    /// Seconds left of the mark that feeds whoever hits, and what it can still give.
    pub lotus: f32,
    drains: f32,
    /// A fire seed stuck on them.
    pub seed: Option<Stuck>,
    /// Seconds left of being open after a perfect dodge.
    pub open: f32,
    /// Who threw them, and for how long a wall or somebody else in the way still stuns.
    #[serde(skip)]
    thrown: Option<(Entity, f32)>,
    /// What the blows of this tick set off.
    #[serde(skip)]
    shattered: Option<Entity>,
    #[serde(skip)]
    lit: Option<Entity>,
    #[serde(skip)]
    set_off: Option<Entity>,
    #[serde(skip)]
    drunk: Option<(Entity, f32)>,
    #[serde(skip)]
    pub(crate) lotus_by: Option<Entity>,
    /// Seconds left asleep, of hitting weaker, and of being slowed where sleep does not take.
    pub asleep: f32,
    pub drowsy: f32,
    pub dozy: f32,
    #[serde(skip)]
    woke: bool,
    /// Healing that a Blood lotus turns on the nearest enemy, and whose it is.
    #[serde(skip)]
    pub(crate) blood: f32,
    #[serde(skip)]
    pub(crate) blood_by: Option<Entity>,
    /// Who killed them with a spell that sets off a chain.
    #[serde(skip)]
    chain: Option<Entity>,
    /// Whose explosion last caught one of the tough, and the seconds it still counts.
    #[serde(skip)]
    blasted: Option<(Entity, f32)>,
    /// Frozen by one whose ice is brittle, patient, or slides.
    #[serde(skip)]
    pub(crate) brittle: bool,
    #[serde(skip)]
    pub(crate) patient: bool,
    #[serde(skip)]
    pub(crate) billiard: Option<Entity>,
    /// The way a frozen one slides and how far it still has to go, and whether it already did.
    #[serde(skip)]
    pub(crate) slide: Option<(Vec2, f32)>,
    #[serde(skip)]
    pub(crate) rolled: bool,
    /// Frozen by a shatter that spreads no further.
    #[serde(skip)]
    pub(crate) unspread: bool,
    #[serde(skip)]
    pub(crate) spreads: Option<Entity>,
    /// Hail stones that have hit.
    #[serde(skip)]
    pub(crate) hailed: u8,
    /// Seconds left of being slowed by thin ice.
    pub iced: f32,
    /// Who they hunt for having touched their brambles, and for how long.
    #[serde(skip)]
    pub(crate) provoked: Option<(Entity, f32)>,
    /// Where brambles that hook would pull back to, and whether they already did.
    #[serde(skip)]
    pub(crate) snag: Option<(Vec3, f32)>,
    #[serde(skip)]
    pub(crate) hooked: bool,
    /// Where roots are pulling them, and for how long.
    #[serde(skip)]
    pub(crate) hauled: Option<(Vec3, f32)>,
    /// Seconds left hanging in a column of air, which column caught them last, and whose it was.
    pub hangs: f32,
    #[serde(skip)]
    pub(crate) hung: Option<Entity>,
    #[serde(skip)]
    pub(crate) lifted_by: Option<Entity>,
    /// Seconds left of a fire carried by the wind, and whose wind.
    pub blaze: f32,
    #[serde(skip)]
    pub(crate) blaze_by: Option<Entity>,
    /// Seconds left of having stood in fire.
    #[serde(skip)]
    pub(crate) alight: f32,
    /// Seconds left in which they cannot be set alight again.
    #[serde(skip)]
    pub(crate) kindled: f32,
    /// Whose frosted weapon has just slowed or held them, and for how long each, for Long winter.
    #[serde(skip)]
    pub(crate) frosted: Option<(Entity, f32, f32)>,
    /// What each of the last winds that carried something to them has given them already.
    #[serde(skip)]
    winds: [(Option<Entity>, u8); 4],
    /// For the book: who pulled them a moment ago, whose meteor struck them, who froze them, and
    /// how far down a chain of sliding ones they are.
    #[serde(skip)]
    pub(crate) pulled: Option<(Entity, f32)>,
    #[serde(skip)]
    pub(crate) meteored: Option<(Entity, f32)>,
    #[serde(skip)]
    pub(crate) froze_by: Option<Entity>,
    #[serde(skip)]
    pub(crate) chain_tally: u8,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Stuck {
    pub by: Entity,
    /// Seconds until it bursts by itself.
    pub left: f32,
    power: f32,
}

impl Marks {
    /// Share of the pace left to those slowed by a sleeping flower.
    pub(crate) fn dozes(&self) -> f32 {
        if self.dozy > 0.0 { DOZY_PACE } else { 1.0 }
    }

    /// Share of their blows left to those full of pollen.
    pub(crate) fn weak(&self) -> f32 {
        if self.drowsy > 0.0 { DROWSY_HITS } else { 1.0 }
    }
}

impl Marks {
    /// Share of the pace that brambles and thin ice leave. Their shares add up.
    pub(crate) fn slowed(&self) -> f32 {
        let brambles = if self.mired > 0.0 { 1.0 - MIRED } else { 0.0 };
        let ice = if self.iced > 0.0 { ICE_SLOWS } else { 0.0 };
        (1.0 - brambles - ice).max(SLOWEST)
    }

    /// Whether this wind has yet to give them `what` (one bit), which it then has.
    pub(crate) fn takes(&mut self, wind: Entity, what: u8) -> bool {
        let at = self.winds.iter().position(|(other, _)| *other == Some(wind)).unwrap_or_else(|| {
            self.winds.rotate_right(1);
            self.winds[0] = (Some(wind), 0);
            0
        });
        let had = self.winds[at].1 & what != 0;
        self.winds[at].1 |= what;
        !had
    }

    /// A gash that goes on bleeding, as brambles leave it.
    pub(crate) fn gashed(&mut self, by: Entity, each_second: f32) {
        (self.bleeding, self.gash, self.cut_by) = (GASHED, each_second, Some(by));
    }

    /// The bleeding that brambles left, if it still runs: who grew them and what it takes a second.
    pub(crate) fn wound(&self) -> Option<(Entity, f32)> {
        self.cut_by.filter(|_| self.bleeding > 0.0).map(|by| (by, self.gash))
    }

    /// What being open after a dodge and being brittle ice add to a blow.
    fn breakable(&self) -> f32 {
        let open = if self.open > 0.0 { OPEN_HURTS - 1.0 } else { 0.0 };
        1.0 + open + if self.brittle && self.frozen > 0.0 { BRITTLE } else { 0.0 }
    }

    /// Health lost to someone's blow. Returns it with what being open adds.
    pub(crate) fn suffer(&mut self, by: Entity, damage: f32) -> f32 {
        let damage = damage * self.breakable();
        self.open = 0.0;
        // The blow that wakes one hurts more.
        let damage = if self.asleep > 0.0 && damage > 0.0 {
            (self.asleep, self.woke) = (0.0, true);
            damage * WAKES_HURT
        } else {
            damage
        };
        if self.lotus > 0.0 && self.drains > 0.0 {
            let drunk = (damage * DRAINS).min(self.drains);
            self.drains -= drunk;
            self.drunk = Some((by, self.drunk.map_or(0.0, |(_, before)| before) + drunk));
        }
        damage
    }

    /// What a blow of a weapon sets off. `heavy` shatters, `fire` ignites, and one from behind sets
    /// off a seed.
    pub(crate) fn struck(&mut self, by: Entity, heavy: bool, fire: bool, behind: bool) {
        if heavy && self.frozen > 0.0 {
            self.shattered = Some(by);
        }
        if heavy && fire && self.bleeding > 0.0 {
            self.lit = Some(by);
        }
        if behind && self.seed.is_some() {
            self.set_off = Some(by);
        }
    }

    /// Health that drains wakes too, with nothing added.
    fn suffer_slowly(&mut self, damage: f32) -> f32 {
        if self.asleep > 0.0 && damage > 0.0 {
            (self.asleep, self.woke) = (0.0, true);
        }
        damage * if self.brittle && self.frozen > 0.0 { 1.0 + BRITTLE } else { 1.0 }
    }

    pub(crate) fn throw(&mut self, by: Entity) {
        self.thrown = Some((by, THROWN));
    }
}

/// A move of the daggers that a spell makes. Nothing touches the hero meanwhile.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub kind: Flies,
    /// Seconds since it began.
    pub age: f32,
    pub(crate) left: f32,
    /// Where it began, and where a dive goes.
    pub from: Vec3,
    pub to: Vec3,
    #[serde(skip)]
    pub(crate) target: Option<Entity>,
    pub(crate) power: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Flies {
    /// Leaps back from the ice.
    Back,
    /// Dashes on, and brambles grow behind.
    Forth,
    /// Up, then down onto the target.
    Dive,
    /// Pulled by roots to whom they hold.
    Drawn,
    /// Behind the shield, and fire along the way.
    Charge,
    /// High up with a meteor, and down where it falls.
    Leap,
    /// Carried on by a step of wind.
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Kind {
    /// Ice, once it has caught whoever was there.
    Prison,
    /// A wall, or the trail of a dash: `way` runs along it, `half` to each side of `at`.
    Brambles,
    Lotus,
    /// Still in the air, above `at`.
    FireSeed,
    /// Hot ground where a fire seed burst.
    Embers,
    Whirlwind,
    /// The wind of a dive, or of the great sweep of a shield.
    Gust,
    /// Ice that runs out from a shield struck on the ground, `way` wide of `FAN_HALF`.
    Fan,
    /// Petals on their way from `at` to `at + way`, `half` higher there.
    Petals,
    /// A flower that has yet to open, over `half` around.
    Bud,
    /// A patch of burning ground.
    Cinders,
    /// Still in the sky, above `at`, following `on`.
    Meteor,
    /// Thrown by an explosion, about to burst.
    Spark,
    /// Thin ice on the ground, over `half` around.
    Ice,
    /// Hail falling over `half` around, or in a fan along `way` when `burning`.
    Hail,
    /// Roots that reach for those near, over `half` around.
    Grasp,
    /// Roots around one that was caught, `on`.
    Caught,
    /// What a statue of ice leaves as it bursts, `half` wide.
    Shards,
    /// A ring of cold that goes out to `half`.
    Zero,
    /// What the Punching bag gives back, `half` wide.
    Thud,
    /// A column of rising air, `half` wide.
    Updraft,
    /// The trail of a step of wind, from `at` to `at + way`.
    Stepped,
    /// The blade of wind of the Storm, from `at` along `way`, `half` long.
    Blade,
}

/// What a spell left in the world.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Field {
    pub kind: Kind,
    #[entities]
    pub by: Entity,
    pub at: Vec3,
    pub way: Vec2,
    pub half: f32,
    pub age: f32,
    pub lasts: f32,
    /// A whirlwind that caught fire.
    pub burning: bool,
    /// Weapon and seed together: how strong it is, compared to a plain one.
    pub(crate) power: f32,
    /// What a lotus can still give.
    pub(crate) left: f32,
    /// Whom it follows.
    #[entities]
    pub on: Option<Entity>,
    /// For what an explosion threw: the hot ground of that explosion, which says for its whole
    /// cast whether sap was given back. On hot ground: whether it was.
    #[serde(skip)]
    pub(crate) thrown_by: Option<Entity>,
    #[serde(skip)]
    pub(crate) gave: bool,
}

impl Field {
    pub(crate) fn new(kind: Kind, by: Entity, at: Vec3, lasts: f32, power: f32) -> Self {
        Self { kind, by, at, way: Vec2::X, half: 0.0, age: 0.0, lasts, burning: false, power, left: 0.0, on: None, thrown_by: None, gave: false }
    }

    /// How full a lotus is, 0 to 1.
    pub fn full(&self) -> f32 {
        self.left / (LOTUS_HOLDS * self.power)
    }

    pub(crate) fn brambles(by: Entity, from: Vec3, to: Vec3, power: f32) -> Self {
        let line = (to - from).xz();
        Self { way: line.normalize_or(Vec2::X), half: line.length() / 2.0, ..Self::new(Kind::Brambles, by, (from + to) / 2.0, WALL_LASTS, power) }
    }
}

/// A spell that was let go.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Spelled {
    pub by: Entity,
    pub seed: Seed,
    pub spell: Spell,
    pub weapon: Weapon,
    pub at: Vec3,
}

/// A spell that was asked for and cannot be cast.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Refused {
    pub by: Entity,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Why {
    Sap,
    /// The daggers' mark and seed need someone to put them on.
    Nobody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Reaction {
    Shatter,
    Ignite,
    Firestorm,
    Slam,
}

#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Reacted {
    pub kind: Reaction,
    pub at: Vec3,
    /// Who set it off.
    pub by: Entity,
    /// Whom it happened to. A firestorm happens to a place.
    pub victim: Option<Entity>,
}

/// A perfect dodge: `by` slipped out of the blow of `whom`.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Dodged {
    pub by: Entity,
    pub at: Vec3,
    pub whom: Entity,
}

/// A shot sent back: `by` returned it to `whom`.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Returned {
    pub by: Entity,
    pub at: Vec3,
    pub whom: Entity,
}

pub(crate) fn only(seed: Seed) -> Seeds {
    let mut seeds = Seeds::default();
    seeds.toggle(seed);
    seeds
}

/// Living enemies, where they stand, and half their width.
pub(crate) fn foes(everyone: &Everyone, gaits: &Query<&Gait>) -> Vec<(Entity, Vec3, f32)> {
    everyone
        .iter()
        .filter(|(_, _, _, fighter, vitals)| fighter.side == Side::Foes && !vitals.is_down() && vitals.arriving == 0.0)
        .map(|(foe, body, ..)| (foe, body.at, gaits.get(foe).map_or(0.3, |gait| gait.radius)))
        .collect()
}

pub(crate) fn within(foes: &[(Entity, Vec3, f32)], at: Vec3, reach: f32) -> impl Iterator<Item = (Entity, Vec3)> {
    foes.iter().filter(move |(_, foe, girth)| foe.xz().distance(at.xz()) < reach + girth && (foe.y - at.y).abs() < 2.5).map(|(foe, at, _)| (*foe, *at))
}

/// What a spell or a reaction does to one enemy.
#[derive(Clone, Copy)]
pub(crate) struct Harm {
    pub by: Entity,
    pub seed: Seed,
    pub damage: f32,
    pub towards: Vec2,
    pub shove: f32,
}

impl Harm {
    pub(crate) fn new(by: Entity, seed: Seed, damage: f32) -> Self {
        Self { by, seed, damage, towards: Vec2::ZERO, shove: 0.0 }
    }

    pub(crate) fn land(self, victim: Entity, everyone: &mut Everyone, news: &mut MessageWriter<Struck>) {
        let (heft, chains) = behind(everyone, self.by, self.seed);
        let Ok((_, mut body, _, mut fighter, mut vitals)) = everyone.get_mut(victim) else { return };
        if vitals.is_down() || vitals.arriving > 0.0 || fighter.waking() {
            return;
        }
        let damage = fighter.marks.suffer(self.by, self.damage * heft);
        let damage = if self.seed == Seed::Ember { fighter.burns(damage) } else { damage } * fighter.balance.hurts();
        if damage < 0.0 {
            vitals.health = (vitals.health - damage).min(vitals.health_most);
            return;
        }
        vitals.health = (vitals.health - damage).max(vitals.floor);
        vitals.calm = 0.0;
        fighter.hurt_by = Some(self.by);
        let deadly = vitals.is_down();
        if deadly && chains {
            fighter.marks.chain = Some(self.by);
        }
        if deadly || !fighter.tough {
            fighter.flinch = fighter.flinch.max(FLINCH);
            fighter.swing = None;
        }
        if !fighter.tough {
            body.shove += self.towards * self.shove;
        }
        body.freeze = 0.04;
        news.write(Struck { by: self.by, victim, at: body.at + Vec3::Y * 1.1, towards: self.towards, attack: Attack::Spell, seeds: only(self.seed), deadly, behind: false });
    }
}

/// What the one behind a spell adds to it, and whether those it kills explode.
fn behind(everyone: &Everyone, by: Entity, seed: Seed) -> (f32, bool) {
    everyone.get(by).map_or((1.0, false), |(_, _, _, fighter, vitals)| (fighter.heft(seed, vitals), fighter.knows(Skill::Chain)))
}

/// Health that drains away. Only the last of it is told.
fn wear_down(victim: Entity, by: Entity, seed: Seed, damage: f32, everyone: &mut Everyone, news: &mut MessageWriter<Struck>) {
    let (heft, chains) = behind(everyone, by, seed);
    let Ok((_, body, _, mut fighter, mut vitals)) = everyone.get_mut(victim) else { return };
    if vitals.is_down() || vitals.arriving > 0.0 || fighter.waking() {
        return;
    }
    let damage = fighter.marks.suffer_slowly(damage * heft);
    let damage = if seed == Seed::Ember { fighter.burns(damage) } else { damage };
    vitals.health = (vitals.health - damage).clamp(vitals.floor, vitals.health_most);
    vitals.calm = 0.0;
    fighter.hurt_by = Some(by);
    if vitals.is_down() {
        if chains {
            fighter.marks.chain = Some(by);
        }
        news.write(Struck { by, victim, at: body.at + Vec3::Y, towards: -body.forward(), attack: Attack::Spell, seeds: only(seed), deadly: true, behind: false });
    }
}

/// Holds an enemy in ice for `seconds`. The tough are only marked, for `TOUGH_FROZEN` at most, and
/// their walk slowed: the old prison and fan also chill them.
pub(crate) fn freeze(victim: Entity, by: Entity, seconds: f32, chills: bool, everyone: &mut Everyone) {
    let cold = frostthorn::cold_of(everyone, by);
    let Ok((_, mut body, _, mut fighter, vitals)) = everyone.get_mut(victim) else { return };
    if vitals.is_down() || fighter.waking() {
        return;
    }
    let long = fighter.answers.ice();
    fighter.answered += (long != 1.0) as u32;
    let held = seconds * cold.long * long;
    let marks = &mut fighter.marks;
    (marks.brittle, marks.patient, marks.billiard) = (cold.brittle, cold.patient, cold.billiard.then_some(by));
    (marks.unspread, marks.froze_by, marks.chain_tally) = (false, Some(by), 0);
    if fighter.tough {
        let marked = (seconds.min(TOUGH_FROZEN) * cold.long * cold.patience).min(frostthorn::TOUGH_MOST) * long;
        fighter.marks.frozen = marked;
        if chills {
            fighter.chill = fighter.chill.max(held);
        } else {
            fighter.marks.dozy = fighter.marks.dozy.max(marked);
        }
    } else {
        fighter.chill = fighter.chill.max(held);
        (fighter.marks.frozen, fighter.held) = (held, held);
        fighter.swing = None;
        body.shove = Vec2::ZERO;
    }
}

/// What the seeds of a shield do to the one it stopped, and for its bearer.
pub(crate) fn warded_off(stop: &Guarded, seeds: Seeds, might: f32, everyone: &mut Everyone, news: &mut MessageWriter<Struck>) {
    let parried = stop.how == Stopped::Parry;
    let (hero, towards) = match everyone.get(stop.by) {
        Ok((_, body, _, _, _)) => (body.at, everyone.get(stop.whom).map_or(body.forward(), |(_, foe, ..)| (foe.at - body.at).xz().normalize_or(body.forward()))),
        Err(_) => return,
    };
    let near = everyone.get(stop.whom).is_ok_and(|(_, foe, ..)| foe.at.distance(hero) < AT_ARMS);
    if parried && seeds.has(Seed::Bloom)
        && let Ok((.., mut vitals)) = everyone.get_mut(stop.by)
    {
        vitals.win_back(PARRY_BLOOMS * seeds.depth(Seed::Bloom));
    }
    if !near {
        return;
    }
    if seeds.has(Seed::Thorn) {
        Harm::new(stop.by, Seed::Thorn, PRICKS * might * seeds.depth(Seed::Thorn)).land(stop.whom, everyone, news);
        let long = everyone.get(stop.by).map_or(1.0, |(.., fighter, _)| fighter.gashes());
        if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(stop.whom) {
            fighter.marks.gashed(stop.by, GASH * might * long);
        }
    }
    if seeds.has(Seed::Gale)
        && let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(stop.whom)
        && !fighter.tough
    {
        body.shove = towards * PARRY_THROWS * if parried { 1.0 } else { 0.5 };
        fighter.marks.throw(stop.by);
    }
    if parried && seeds.has(Seed::Frost) {
        freeze(stop.whom, stop.by, FROZEN, true, everyone);
    }
}

/// Fire that a charged blow of the sword leaves before its bearer.
pub(crate) fn leaves_fire(commands: &mut Commands, by: Entity, at: Vec3) {
    commands.spawn(Field::new(Kind::Embers, by, at, HOT, 1.0));
}

/// Holds whom a reaction happens to still for a moment, so that it is felt. Never the whole fight.
fn jolt(victim: Entity, everyone: &mut Everyone) {
    if let Ok((_, mut body, ..)) = everyone.get_mut(victim) {
        body.freeze = REACT_FREEZE;
    }
}

fn reward(by: Entity, everyone: &mut Everyone) {
    if let Ok((.., mut vitals)) = everyone.get_mut(by) {
        vitals.draw(REACTION_SAP);
    }
}

#[allow(clippy::too_many_arguments)]
fn prison(commands: &mut Commands, by: Entity, at: Vec3, power: f32, wide: f32, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) {
    for (foe, _) in within(&foes(everyone, gaits), at, PRISON * wide) {
        Harm::new(by, Seed::Frost, PRISON_HURTS * power).land(foe, everyone, news);
        freeze(foe, by, FROZEN, true, everyone);
    }
    commands.spawn(Field { half: PRISON * wide, ..Field::new(Kind::Prison, by, at, FROZEN, power) });
    frostthorn::chilled(commands, by, (at, PRISON * wide), everyone);
}

/// Lets go of the spells whose windup is over, and leads the moves of the daggers.
#[allow(clippy::too_many_arguments)]
pub fn cast(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
    mut spelled: MessageWriter<Spelled>,
    mut refused: MessageWriter<Refused>,
) {
    let dt = time.delta_secs();
    for leaving in leaving(&mut everyone) {
        let_go(&mut commands, leaving, &place, &mut everyone, &arms, &gaits, &mut news, &mut spelled, &mut refused);
    }

    // The moves themselves.
    for (by, flight, at, forward) in fly(&mut everyone, dt) {
        arrive(&mut commands, by, flight, at, forward, &mut everyone, &arms, &gaits, &mut news);
    }
}

/// A spell whose windup is over, as its caster stands.
struct Leaving {
    by: Entity,
    spell: Spell,
    from: Vec3,
    forward: Vec2,
    target: Option<Entity>,
    aim: f32,
    skills: u64,
    /// How wide petals and frost are, and how old and wide brambles.
    petals: f32,
    wide: f32,
    brambles: (f32, f32),
}

fn leaving(everyone: &mut Everyone) -> Vec<Leaving> {
    let mut casts = Vec::new();
    for (by, body, _, mut fighter, vitals) in everyone {
        let Some(spell) = fighter.casting.filter(|_| fighter.swing == Some(Attack::Spell)) else { continue };
        if fighter.released || fighter.since < Attack::Spell.blow().windup || vitals.is_down() || body.freeze > 0.0 {
            continue;
        }
        fighter.released = true;
        casts.push(Leaving { by, spell, from: body.at, forward: body.forward(), target: fighter.target, aim: fighter.aim, skills: fighter.skills, petals: fighter.petals(), wide: fighter.wide_winter(), brambles: fighter.brambles() });
    }
    casts
}

/// Pays for one spell and lets it go, or says why it cannot be.
#[allow(clippy::too_many_arguments)]
fn let_go(
    commands: &mut Commands,
    leaving: Leaving,
    place: &Place,
    everyone: &mut Everyone,
    arms: &Query<&Arms>,
    gaits: &Query<&Gait>,
    news: &mut MessageWriter<Struck>,
    spelled: &mut MessageWriter<Spelled>,
    refused: &mut MessageWriter<Refused>,
) {
    let Leaving { by, spell, from, forward, target, aim, skills, .. } = leaving;
    let seed = spell.seed();
    let Ok(arms) = arms.get(by) else { return };
    let weapon = arms.weapon();
    let power = arms.might() * arms.seeds.depth(seed);
    let target = target.and_then(|target| {
        let (_, body, _, _, vitals) = everyone.get(target).ok()?;
        (!vitals.is_down()).then_some((target, body.at))
    });
    let ahead = Vec2::new(-aim.sin(), -aim.cos());
    let gap = target.map_or(ahead * AHEAD, |(_, at)| (at - from).xz().clamp_length_max(FAR));
    let at = from + Vec3::new(gap.x, 0.0, gap.y);
    let at = at.with_y(place.0.floor(at.x, at.z, target.map_or(from.y, |(_, at)| at.y) + 0.5));
    if target.is_none() && spell.needs_someone(weapon) {
        refused.write(Refused { by, why: Why::Nobody });
        return;
    }
    let Ok((.., mut vitals)) = everyone.get_mut(by) else { return };
    if vitals.sap < spell.cost(skills) {
        refused.write(Refused { by, why: Why::Sap });
        return;
    }
    vitals.sap -= spell.cost(skills);
    let at_hand = weapon == Weapon::Daggers && (seed != Seed::Gale || spell != Spell::Gale) || weapon == Weapon::Sword || matches!(spell, Spell::Bark | Spell::Step);
    spelled.write(Spelled { by, seed, spell, weapon, at: if at_hand { from } else { at } });
    newspells::begin(everyone, by);
    if seed == Seed::Gale {
        gale::blown(by, everyone);
    }
    let aimed = Aimed { by, weapon, from, forward, ahead, at, target: target.map(|(target, _)| target), power };
    if spell.taught_by().is_some() {
        let leaves = spells::cast(commands, place, spell, &aimed, everyone, gaits);
        if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(by) {
            fighter.flight = leaves;
        }
        return;
    }

    let free = Free { aimed, gap, petals: leaving.petals, wide: leaving.wide, brambles: leaving.brambles };
    let leaves = match weapon {
        Weapon::Daggers => daggers(commands, seed, &free, everyone, gaits, news),
        Weapon::Sword => sword(commands, seed, &free, everyone, gaits, news),
        _ => {
            staff(commands, seed, &free, everyone, gaits, news);
            None
        }
    };
    if let Some(leaves) = leaves
        && let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(by)
    {
        if leaves.kind == Flies::Dive {
            (body.velocity.y, body.grounded, body.borne) = (UP, false, false);
        }
        fighter.flight = Some(leaves);
    }
}

/// What the free spell of a seed needs to know.
struct Free {
    aimed: Aimed,
    /// From the caster to where the spell falls, flat.
    gap: Vec2,
    petals: f32,
    wide: f32,
    brambles: (f32, f32),
}

impl Free {
    fn flight(&self, kind: Flies, left: f32, to: Vec3) -> Flight {
        let Aimed { from, target, power, .. } = self.aimed;
        Flight { kind, age: 0.0, left, from, to, target, power }
    }
}

/// The free spell of a seed with daggers. What it returns is the move that comes with it.
fn daggers(commands: &mut Commands, seed: Seed, free: &Free, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) -> Option<Flight> {
    let Aimed { by, from, at, target, power, .. } = free.aimed;
    match seed {
        Seed::Frost => {
            prison(commands, by, from, power, free.wide, everyone, gaits, news);
            Some(free.flight(Flies::Back, BACK.1, from))
        }
        Seed::Thorn => Some(free.flight(Flies::Forth, FORTH.1, from)),
        Seed::Bloom | Seed::Ember => {
            let Some(Ok((_, _, _, mut marked, _))) = target.map(|target| everyone.get_mut(target)) else { return None };
            if seed == Seed::Bloom {
                (marked.marks.lotus, marked.marks.drains, marked.marks.lotus_by) = (MARKED * free.petals, DRAINS_MOST * power, Some(by));
            } else {
                marked.marks.seed = Some(Stuck { by, left: STUCK, power });
            }
            None
        }
        Seed::Gale => Some(free.flight(Flies::Dive, ALOFT, at)),
    }
}

/// The free spell of a seed with sword and shield.
fn sword(commands: &mut Commands, seed: Seed, free: &Free, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) -> Option<Flight> {
    let Aimed { by, from, forward, ahead, power, .. } = free.aimed;
    let (wide, (older, grows)) = (free.wide, free.brambles);
    match seed {
        Seed::Frost => {
            for (foe, there) in within(&foes(everyone, gaits), from, FAN * wide) {
                if (there - from).xz().angle_to(ahead).abs() < FAN_HALF {
                    Harm::new(by, Seed::Frost, PRISON_HURTS * power).land(foe, everyone, news);
                    freeze(foe, by, FROZEN, true, everyone);
                }
            }
            commands.spawn(Field { way: ahead, half: FAN * wide, ..Field::new(Kind::Fan, by, from, SHOWS * 2.0, power) });
            let middle = from + Vec3::new(ahead.x, 0.0, ahead.y) * FAN * wide * 0.55;
            frostthorn::chilled(commands, by, (middle, FAN * wide * 0.5), everyone);
        }
        Seed::Thorn => {
            let post = |i: usize| {
                let turn = Vec2::from_angle(i as f32 / LINKS as f32 * std::f32::consts::TAU) * RING * grows;
                from + Vec3::new(turn.x, 0.0, turn.y)
            };
            for i in 0..LINKS {
                commands.spawn(frostthorn::aged(Field::brambles(by, post(i), post(i + 1), power), older));
            }
        }
        Seed::Bloom => {
            if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(by) {
                fighter.shield.ward = WARD * free.petals;
            }
        }
        Seed::Ember => return Some(free.flight(Flies::Charge, CHARGE.1, from)),
        Seed::Gale => {
            let windy = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.wide_wind());
            let mut swept = Vec::new();
            for (foe, there) in within(&foes(everyone, gaits), from, SWEEP * windy) {
                swept.push(foe);
                let towards = (there - from).xz().normalize_or(forward);
                Harm { towards, shove: SWEEP_BLOWN, ..Harm::new(by, Seed::Gale, SWEEP_HURTS * power) }.land(foe, everyone, news);
                if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(foe)
                    && !fighter.tough
                {
                    fighter.marks.throw(by);
                }
            }
            gale::carry(by, None, &swept, everyone);
            commands.spawn(Field { half: SWEEP * windy, ..Field::new(Kind::Gust, by, from, SHOWS, power) });
        }
    }
    None
}

/// The free spell of a seed with a staff.
fn staff(commands: &mut Commands, seed: Seed, free: &Free, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) {
    let Aimed { by, forward, at, power, .. } = free.aimed;
    let (older, grows) = free.brambles;
    match seed {
        Seed::Frost => prison(commands, by, at, power, free.wide, everyone, gaits, news),
        Seed::Thorn => {
            let across = Vec2::new(free.gap.x, free.gap.y).normalize_or(forward).perp() * WALL * grows;
            let across = Vec3::new(across.x, 0.0, across.y);
            commands.spawn(frostthorn::aged(Field::brambles(by, at - across, at + across, power), older));
        }
        Seed::Bloom => drop(commands.spawn(Field { left: LOTUS_HOLDS * power, half: LOTUS * free.petals, ..Field::new(Kind::Lotus, by, at, LOTUS_LASTS * free.petals, power) })),
        Seed::Ember => drop(commands.spawn(Field::new(Kind::FireSeed, by, at, FALLS, power))),
        Seed::Gale => {
            let windy = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.wide_wind());
            drop(commands.spawn(Field { half: WHIRL * windy, ..Field::new(Kind::Whirlwind, by, at, WHIRL_LASTS, power) }));
        }
    }
}

/// Leads the moves that spells make, and gives back those that end.
fn fly(everyone: &mut Everyone, dt: f32) -> Vec<(Entity, Flight, Vec3, Vec2)> {
    let mut lands = Vec::new();
    for (by, mut body, mut intent, mut fighter, _) in everyone {
        let Some(mut flight) = fighter.flight else { continue };
        if body.freeze > 0.0 {
            continue;
        }
        (intent.jump, intent.jump_held) = (false, false);
        flight.age += dt;
        flight.left -= dt;
        let over = match flight.kind {
            Flies::Dive => flight.age > 0.2 && (body.grounded || flight.left < -0.5),
            Flies::Leap => flight.age > METEOR_FALLS * 0.5 && (body.grounded || flight.left < -0.5),
            _ => flight.left < 0.0,
        };
        body.driven = Some(match flight.kind {
            _ if over => Vec2::ZERO,
            Flies::Back => -body.forward() * BACK.0 / BACK.1,
            Flies::Forth => body.forward() * FORTH.0 / FORTH.1,
            Flies::Charge => body.forward() * CHARGE.0 / CHARGE.1,
            Flies::Dive => ((flight.to - body.at).xz() / flight.left.max(dt)).clamp_length_max(DIVES),
            Flies::Leap | Flies::Drawn => ((flight.to - body.at).xz() / flight.left.max(dt)).clamp_length_max(DIVES),
            Flies::Step => ((flight.to - body.at).xz() / (flight.left + dt).max(dt)).clamp_length_max(step::STEP / step::STEP_TIME),
        });
        if flight.kind == Flies::Leap {
            meteor::arc(&mut body, flight.age);
        }
        fighter.flight = (!over).then_some(flight);
        if over {
            lands.push((by, flight, body.at, body.forward()));
        }
    }
    lands
}

/// What the end of a move does.
#[allow(clippy::too_many_arguments)]
fn arrive(commands: &mut Commands, by: Entity, flight: Flight, at: Vec3, forward: Vec2, everyone: &mut Everyone, arms: &Query<&Arms>, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) {
    match flight.kind {
        Flies::Back | Flies::Leap | Flies::Drawn => {}
        Flies::Step => {
            let standing = foes(everyone, gaits);
            let weapon = arms.get(by).map_or(Weapon::Staff, Arms::weapon);
            step::stepped(by, &flight, weapon, everyone, &standing, news);
        }
        Flies::Charge => charged(commands, by, &flight, at, forward, everyone, gaits, news),
        Flies::Forth => {
            let (older, grows) = everyone.get(by).map_or((0.0, 1.0), |(.., fighter, _)| fighter.brambles());
            let more = (at - flight.from) * (grows - 1.0) / 2.0;
            commands.spawn(frostthorn::aged(Field::brambles(by, flight.from - more, at + more, flight.power), older));
        }
        Flies::Dive => dived(commands, by, &flight, at, forward, everyone, gaits, news),
    }
}

/// The end of a charge behind the shield: all who stood in the way, then the fire where it ends.
#[allow(clippy::too_many_arguments)]
fn charged(commands: &mut Commands, by: Entity, flight: &Flight, at: Vec3, forward: Vec2, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) {
    let line = (at - flight.from).xz();
    let (way, length) = (line.normalize_or(forward), line.length());
    for (foe, there) in within(&foes(everyone, gaits), (at + flight.from) / 2.0, length / 2.0 + RUNS_OVER) {
        let gap = (there - flight.from).xz();
        if (gap - way * gap.dot(way).clamp(0.0, length)).length() < RUNS_OVER {
            Harm { towards: way, shove: 8.0, ..Harm::new(by, Seed::Ember, CHARGE_HURTS * flight.power) }.land(foe, everyone, news);
        }
    }
    for share in [0.3, 0.65] {
        commands.spawn(Field::new(Kind::Embers, by, flight.from.lerp(at, share), HOT, 1.0));
    }
    let end = at + Vec3::new(way.x, 0.0, way.y) * 1.2;
    commands.spawn(Field::new(Kind::FireSeed, by, end, 0.0, flight.power * CHARGE_BURSTS));
}

/// The end of a dive: the target and those around are hurt and thrown back.
#[allow(clippy::too_many_arguments)]
fn dived(commands: &mut Commands, by: Entity, flight: &Flight, at: Vec3, forward: Vec2, everyone: &mut Everyone, gaits: &Query<&Gait>, news: &mut MessageWriter<Struck>) {
    let (mut windy, mut more) = (1.0, 1.0);
    if let Ok((.., mut fighter, _)) = everyone.get_mut(by) {
        windy = fighter.wide_wind();
        if std::mem::take(&mut fighter.boons.dive) > 0.0 {
            more = 1.0 + updraft::DIVE_MORE;
        }
    }
    let mut hit = Vec::new();
    for (foe, there) in within(&foes(everyone, gaits), at, GUST * windy) {
        hit.push(foe);
        let target = flight.target == Some(foe);
        let damage = if target { DIVE_HURTS * more } else { GUST_HURTS * more };
        let towards = (there - at).xz().normalize_or(forward);
        Harm { towards, shove: BLOWN, ..Harm::new(by, Seed::Gale, damage * flight.power) }.land(foe, everyone, news);
        if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(foe)
            && !fighter.tough
        {
            fighter.marks.throw(by);
        }
    }
    gale::carry(by, None, &hit, everyone);
    commands.spawn(Field { half: GUST * windy, ..Field::new(Kind::Gust, by, at, SHOWS, flight.power) });
}

/// The push of the staff sends shots back to whoever let them go.
pub fn send_back(mut everyone: Everyone, arms: Query<&Arms>, mut shots: Query<&mut Shot>, mut returned: MessageWriter<Returned>) {
    let Some((reach, half)) = Attack::Push.blow().arc() else { return };
    let mut sent = Vec::new();
    for (by, body, _, fighter, vitals) in &everyone {
        if fighter.swing != Some(Attack::Push) || !fighter.striking() || vitals.is_down() || body.freeze > 0.0 {
            continue;
        }
        let reach = reach * arms.get(by).map_or(1.0, |arms| arms.outfit.reaches());
        for mut shot in &mut shots {
            let gap = shot.at - body.at;
            let ahead = gap.xz().length() < 0.6 || body.forward().angle_to(gap.xz()).abs() < half;
            if shot.side == fighter.side || gap.xz().length() > reach + 0.5 || !(-0.5..2.7).contains(&gap.y) || !ahead {
                continue;
            }
            let owner = shot.by();
            let home = everyone.get(owner).map_or(shot.at - shot.way, |(_, body, ..)| body.at + Vec3::Y);
            returned.write(Returned { by, at: shot.at, whom: owner });
            shot.send_back(by, fighter.side, home);
            sent.push(by);
        }
    }
    for by in sent {
        if let Ok((.., mut vitals)) = everyone.get_mut(by) {
            vitals.draw(RETURN_SAP);
        }
    }
}

/// What a perfect dodge gives, and what it leaves open.
pub fn dodge(mut everyone: Everyone, mut dodged: MessageWriter<Dodged>) {
    let mut slips = Vec::new();
    for (who, body, _, mut fighter, mut vitals) in &mut everyone {
        let Some((whom, shot)) = fighter.slipped.take() else { continue };
        vitals.draw(DODGE_SAP);
        fighter.boons.zero = true;
        dodged.write(Dodged { by: who, at: body.at + Vec3::Y, whom });
        // A shot leaves its owner too far to make use of it.
        if !shot {
            slips.push(whom);
        }
    }
    for whom in slips {
        let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(whom) else { continue };
        fighter.marks.open = OPEN;
        if !fighter.tough {
            fighter.swing = None;
            fighter.flinch = OPEN;
        }
    }
}

/// A burst of fire made by a spell. It shatters ice, ignites whoever bleeds and feeds whirlwinds.
struct Fire {
    by: Entity,
    at: Vec3,
    reach: f32,
    damage: f32,
    blast: Blasts,
    /// The hot ground of the explosion that threw this one.
    thrown_by: Option<Entity>,
}

#[derive(Clone, Copy, PartialEq)]
enum Blasts {
    /// Of a spell.
    Plain,
    /// Of one who was killed.
    Chain,
    /// Of what an explosion threw, which throws nothing and leaves nothing.
    Spark,
    /// Weaker at its edge, and it does not spare its caster unless they fall with it.
    Meteor { spares: bool },
}

/// What a tick has found to be done, gathered first and then done in order.
#[derive(Default)]
struct Due {
    drinks: Vec<(Entity, Entity, f32)>,
    lost: Vec<(Entity, Vec3, f32)>,
    bleeds: Vec<(Entity, Entity, f32)>,
    burns: Vec<(Entity, Entity, f32)>,
    slams: Vec<(Entity, Entity, Vec3)>,
    heals: Vec<(Entity, Entity, f32)>,
    /// Burning ground: whose, where, how wide, and what it takes each second.
    burning: Vec<(Entity, Vec3, f32, f32)>,
    fires: Vec<Fire>,
    shatters: Vec<(Entity, Entity, Vec3)>,
    ignites: Vec<(Entity, Entity, Vec3)>,
}

/// Moves what the spells left in the world and on people, then lets the reactions happen.
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    mut fields: Query<(Entity, &mut Field)>,
    mut news: MessageWriter<Struck>,
    mut reacted: MessageWriter<Reacted>,
    mut bursts: MessageWriter<Burst>,
    mut deeds: MessageWriter<Deed>,
) {
    let dt = time.delta_secs();
    // Those whose wind throws harder, and whose walls hurt more.
    let knowing = |skill| everyone.iter().filter(|(.., fighter, _)| fighter.knows(skill)).map(|(who, ..)| who).collect::<Vec<Entity>>();
    let walls = Walls { strong: knowing(Skill::StrongWind), hard: knowing(Skill::HardWalls) };
    let might = |who: Entity| arms.get(who).map_or(1.0, Arms::might);
    let standing = foes(&everyone, &gaits);
    let mut due = Due::default();

    // What is on people.
    on_people(&mut commands, &mut everyone, &arms, &gaits, &place, &standing, &walls, &mut deeds, &mut due, dt);
    for &(owner, by, drunk) in &due.drinks {
        newspells::mend(&mut everyone, owner, by, drunk);
    }
    for &(by, at, amount) in &due.lost {
        let near = within(&standing, at, BLOOD_REACH).min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));
        if let Some((foe, _)) = near {
            wear_down(foe, by, Seed::Bloom, amount, &mut everyone, &mut news);
        }
    }
    for &(who, by, damage) in &due.bleeds {
        bleed_out(who, by, damage, &mut everyone, &mut news);
    }
    for &(who, by, damage) in &due.burns {
        wear_down(who, by, Seed::Ember, damage, &mut everyone, &mut news);
    }
    for &(who, by, at) in &due.slams {
        let harder = if walls.hard.contains(&by) { gale::HARD_WALLS.0 } else { 1.0 };
        Harm::new(by, Seed::Gale, SLAMS * might(by) * harder).land(who, &mut everyone, &mut news);
        jolt(who, &mut everyone);
        reacted.write(Reacted { kind: Reaction::Slam, at: at + Vec3::Y, by, victim: Some(who) });
        reward(by, &mut everyone);
    }

    // What is in the world.
    let embers: Vec<Vec3> = fields.iter().filter(|(_, field)| matches!(field.kind, Kind::Embers | Kind::Cinders)).map(|(_, field)| field.at).collect();
    for (entity, mut field) in &mut fields {
        field.age += dt;
        let (by, at, power) = (field.by, field.at, field.power);
        match field.kind {
            Kind::Brambles => catch(&field, &standing, &mut everyone),
            Kind::Lotus => bloom(&mut field, &standing, &mut everyone, &mut due.heals, dt),
            Kind::FireSeed if field.age >= field.lasts => due.fires.push(Fire { by, at, reach: FIRE, damage: FIRE_HURTS * power, blast: Blasts::Plain, thrown_by: None }),
            Kind::Embers if field.half > 0.0 => due.burning.push((by, at, HOT_REACH, field.half)),
            Kind::Cinders => due.burning.push((by, at, CINDER, CINDERS_HURT * power)),
            Kind::Spark if field.age >= field.lasts => due.fires.push(Fire { by, at, reach: SPARKS.1, damage: field.power, blast: Blasts::Spark, thrown_by: field.thrown_by }),
            Kind::Meteor => {
                if let Some((at, reach, damage)) = meteor::fall(&mut field, &everyone) {
                    due.fires.push(Fire { by, at, reach, damage, blast: Blasts::Meteor { spares: field.burning }, thrown_by: None });
                }
            }
            Kind::Bud if field.age >= field.lasts => sleeping::open(by, at, field.half, &standing, &mut everyone),
            Kind::Whirlwind => whirl(entity, &mut field, &standing, &embers, &mut everyone, &mut due.ignites, &mut news, &mut reacted, &mut deeds, dt),
            _ => {}
        }
        if field.age >= field.lasts {
            commands.entity(entity).despawn();
        }
    }

    for &(by, hero, amount) in &due.heals {
        newspells::mend(&mut everyone, by, hero, amount);
    }
    scorch(&mut due, &standing, &mut everyone, &mut news, dt);
    for fire in std::mem::take(&mut due.fires) {
        explode(&mut commands, fire, &place, &standing, &mut everyone, &mut fields, &mut due, &mut news, &mut reacted, &mut bursts, &mut deeds);
    }

    // A dive whose wind crosses hot ground raises a short storm of its own.
    let gusts: Vec<(Entity, Vec3, f32)> = fields
        .iter()
        .filter(|(_, field)| field.kind == Kind::Gust && field.age == 0.0 && embers.iter().any(|ember| ember.distance(field.at) < WHIRL))
        .map(|(_, field)| (field.by, field.at, field.power))
        .collect();
    for (by, at, power) in gusts {
        commands.spawn(Field { burning: true, ..Field::new(Kind::Whirlwind, by, at, BURNS_ON, power) });
        reacted.write(Reacted { kind: Reaction::Firestorm, at, by, victim: None });
        reward(by, &mut everyone);
    }

    for &(who, by, at) in &due.shatters {
        shatter(who, by, at, might(by), &standing, &mut everyone, &mut news, &mut reacted, &mut deeds);
    }
    for &(who, by, at) in &due.ignites {
        ignite(who, by, at, &mut everyone, &mut news, &mut reacted);
    }
}

/// Those whose wind throws harder, and whose walls hurt more.
struct Walls {
    strong: Vec<Entity>,
    hard: Vec<Entity>,
}

/// Lets the marks on people run, and gathers what they set off. Whoever is thrown into something is
/// stunned here.
#[allow(clippy::too_many_arguments)]
fn on_people(
    commands: &mut Commands,
    everyone: &mut Everyone,
    arms: &Query<&Arms>,
    gaits: &Query<&Gait>,
    place: &Place,
    standing: &[(Entity, Vec3, f32)],
    walls: &Walls,
    deeds: &mut MessageWriter<Deed>,
    due: &mut Due,
    dt: f32,
) {
    let (strong, hard) = (&walls.strong, &walls.hard);
    for (who, mut body, _, mut fighter, vitals) in everyone {
        let fighter = &mut *fighter;
        let marks = &mut fighter.marks;
        // A killing blow may still set things off.
        if let Some((by, drunk)) = marks.drunk.take() {
            due.drinks.push((marks.lotus_by.unwrap_or(by), by, drunk));
        }
        if let Some(by) = marks.chain.take() {
            due.fires.push(Fire { by, at: body.at, reach: CHAIN.1, damage: CHAIN.0, blast: Blasts::Chain, thrown_by: None });
        }
        if std::mem::take(&mut marks.woke) {
            fighter.held = 0.0;
        }
        if let Some(by) = marks.blood_by.take() {
            due.lost.push((by, body.at, std::mem::take(&mut marks.blood)));
        }
        cinders::trail(commands, who, body.at, fighter, arms, dt);
        let marks = &mut fighter.marks;
        if let Some(by) = marks.shattered.take() {
            due.shatters.push((who, by, body.at));
        }
        if let Some(by) = marks.lit.take() {
            due.ignites.push((who, by, body.at));
        }
        let set_off = marks.set_off.take();
        if let Some(stuck) = &mut marks.seed {
            stuck.left -= dt;
            let (by, damage) = match set_off {
                Some(by) => (by, SET_OFF),
                None => (stuck.by, BY_ITSELF),
            };
            if set_off.is_some() || stuck.left <= 0.0 || vitals.is_down() {
                due.fires.push(Fire { by, at: body.at, reach: FIRE, damage: damage * stuck.power, blast: Blasts::Plain, thrown_by: None });
                marks.seed = None;
            }
        }
        if vitals.is_down() {
            *marks = Marks::default();
            continue;
        }
        for timer in [&mut marks.frozen, &mut marks.mired, &mut marks.lotus, &mut marks.open, &mut marks.asleep, &mut marks.drowsy, &mut marks.dozy, &mut marks.iced, &mut marks.hangs, &mut marks.alight, &mut marks.kindled] {
            *timer = (*timer - dt).max(0.0);
        }
        marks.pulled = marks.pulled.and_then(|(by, left)| (left > dt).then_some((by, left - dt)));
        marks.meteored = marks.meteored.and_then(|(by, left)| (left > dt).then_some((by, left - dt)));
        if marks.blaze > 0.0 {
            marks.blaze = (marks.blaze - dt).max(0.0);
            due.burns.push((who, marks.blaze_by.unwrap_or(who), gale::blaze_hurts() * dt));
        }
        if marks.frozen == 0.0 {
            (marks.rolled, marks.unspread, marks.slide) = (false, false, None);
        }
        marks.provoked = marks.provoked.and_then(|(by, left)| (left > dt).then_some((by, left - dt)));
        marks.hooked &= marks.bleeding > 0.0;
        marks.blasted = marks.blasted.and_then(|(by, left)| (left > dt).then_some((by, left - dt)));
        if marks.bleeding > 0.0 {
            let lasted = dt.min(marks.bleeding);
            marks.bleeding -= lasted;
            due.bleeds.push((who, marks.cut_by.unwrap_or(who), marks.gash * lasted));
        }
        if let Some((by, left)) = marks.thrown {
            // Thrown this tick: a strong wind carries further.
            if left == THROWN && strong.contains(&by) && !fighter.tough {
                body.shove *= gale::STRONG_WIND;
            }
            marks.thrown = (left > dt).then_some((by, left - dt));
            let speed = body.shove.length();
            if speed > SLAM_SPEED && fighter.side == Side::Foes && !fighter.tough {
                let way = body.shove / speed;
                let girth = gaits.get(who).map_or(0.3, |gait| gait.radius);
                let into = |(other, at, wide): &(Entity, Vec3, f32)| {
                    let gap = (*at - body.at).xz();
                    *other != who && gap.length() < girth + wide + 0.25 && gap.normalize_or_zero().dot(way) > 0.5
                };
                if place.0.blocked(body.at.xz() + way * 0.3, girth) || standing.iter().any(into) {
                    marks.thrown = None;
                    fighter.flinch = STUN + if hard.contains(&by) { gale::HARD_WALLS.1 } else { 0.0 };
                    if marks.frozen > 0.0 && marks.froze_by.is_some_and(|froze| froze != by) {
                        deeds.write(Deed::new(Combo::Avalanche, [by, marks.froze_by.unwrap_or(by)], body.at));
                    }
                    fighter.swing = None;
                    body.shove = Vec2::ZERO;
                    due.slams.push((who, by, body.at));
                }
            }
        }
    }
}

/// Brambles catch whoever touches them: slowed and bleeding.
fn catch(field: &Field, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone) {
    let (by, at, power) = (field.by, field.at, field.power);
    for (foe, there, girth) in standing {
        let gap = (*there - at).xz();
        let off = gap - field.way * gap.dot(field.way).clamp(-field.half, field.half);
        if off.length() > THICK + girth || (there.y - at.y).abs() > 2.0 {
            continue;
        }
        let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(*foe) else { continue };
        if fighter.answers == Answer::Briar {
            fighter.answered += 1;
            continue;
        }
        fighter.marks.mired = 0.2;
        let long = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.gashes());
        if let Ok((.., mut fighter, _)) = everyone.get_mut(*foe) {
            fighter.marks.gashed(by, GASH * power * long);
        }
    }
}

/// A lotus heals the heroes on it as long as it has something left.
fn bloom(field: &mut Field, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, heals: &mut Vec<(Entity, Entity, f32)>, dt: f32) {
    let (by, at, power) = (field.by, field.at, field.power);
    let (overflows, drowses) = everyone.get(by).map_or((false, false), |(_, _, _, fighter, _)| (fighter.knows(Skill::Overflow), fighter.knows(Skill::DrowsyPollen)));
    for (hero, body, _, fighter, vitals) in &*everyone {
        let gap = body.at - at;
        let room = vitals.health < vitals.health_most || overflows && fighter.boons.skin < SKIN;
        let hurt = fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && room;
        if hurt && field.left > 0.0 && gap.xz().length() < field.half && gap.y.abs() < 1.5 {
            let gives = (LOTUS_GIVES * power * dt).min(field.left);
            heals.push((by, hero, gives));
            field.left -= gives;
        }
    }
    if drowses {
        for (foe, _) in within(standing, at, field.half) {
            if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(foe) {
                fighter.marks.drowsy = DROWSY;
            }
        }
    }
}

/// A whirlwind pulls, hurts and catches fire.
#[allow(clippy::too_many_arguments)]
fn whirl(
    wind: Entity,
    field: &mut Field,
    standing: &[(Entity, Vec3, f32)],
    embers: &[Vec3],
    everyone: &mut Everyone,
    ignites: &mut Vec<(Entity, Entity, Vec3)>,
    news: &mut MessageWriter<Struck>,
    reacted: &mut MessageWriter<Reacted>,
    deeds: &mut MessageWriter<Deed>,
    dt: f32,
) {
    let (by, at, power) = (field.by, field.at, field.power);
    let width = if field.half > 0.0 { field.half } else { WHIRL };
    let windy = width / WHIRL;
    if !field.burning && embers.iter().any(|ember| ember.distance(at) < WHIRL) {
        field.burning = true;
        field.lasts = field.lasts.max(field.age + BURNS_ON);
        reacted.write(Reacted { kind: Reaction::Firestorm, at, by, victim: None });
        reward(by, everyone);
    }
    // A bell close by rings the wind apart.
    for (foe, _) in within(standing, at, width + RINGS_AWAY) {
        if let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(foe)
            && fighter.answers == Answer::Bell
            && fighter.marks.frozen == 0.0
        {
            fighter.answered += 1;
            field.lasts = field.age;
        }
    }
    for (foe, there) in within(standing, at, PULLS * windy) {
        if field.age >= field.lasts {
            break;
        }
        if let Ok((_, mut body, _, mut fighter, vitals)) = everyone.get_mut(foe)
            && fighter.answers == Answer::Heavy
            && !vitals.is_down()
        {
            fighter.answered += 1;
            body.shove = Vec2::ZERO;
        } else if let Ok((_, mut body, _, fighter, vitals)) = everyone.get_mut(foe)
            && !fighter.tough
            && !vitals.is_down()
        {
            let gap = (at - there).xz();
            body.shove = gap.normalize_or_zero() * ((gap.length() - 0.5).max(0.0) * 4.0).min(PULL_SPEED);
            if let Ok((.., mut fighter, _)) = everyone.get_mut(foe) {
                fighter.marks.pulled = Some((by, PULLED));
            }
        }
    }
    let hurts = (WHIRL_HURTS + if field.burning { WHIRL_BURNS } else { 0.0 }) * power * dt;
    let mut held = Vec::new();
    // Those bleeding from another hero's brambles.
    let mut thorned: (usize, Option<Entity>) = (0, None);
    for (foe, _) in within(standing, at, width) {
        held.push(foe);
        if let Some((cut_by, _)) = everyone.get(foe).ok().and_then(|(.., fighter, _)| fighter.marks.wound())
            && cut_by != by
        {
            thorned = (thorned.0 + 1, Some(cut_by));
        }
        wear_down(foe, by, if field.burning { Seed::Ember } else { Seed::Gale }, hurts, everyone, news);
        // On fire, it also reaches the bleeding.
        if field.burning && everyone.get(foe).is_ok_and(|(_, _, _, fighter, _)| fighter.marks.bleeding > 0.0) {
            ignites.push((foe, by, at));
        }
    }
    if let (3.., Some(other)) = thorned {
        deeds.write(Deed::new(Combo::Thornstorm, [by, other], at));
    }
    gale::carry(by, Some(wind), &held, everyone);
}

/// Bleeding from brambles, which feeds whoever grew them if they are hungry.
fn bleed_out(who: Entity, by: Entity, damage: f32, everyone: &mut Everyone, news: &mut MessageWriter<Struck>) {
    let before = everyone.get(who).map_or(0.0, |(.., vitals)| vitals.health);
    wear_down(who, by, Seed::Thorn, damage, everyone, news);
    let lost = before - everyone.get(who).map_or(before, |(.., vitals)| vitals.health);
    if everyone.get(by).is_ok_and(|(.., fighter, vitals)| fighter.knows(Skill::HungryBrambles) && !vitals.is_down())
        && let Ok((.., mut fighter, mut vitals)) = everyone.get_mut(by)
    {
        fighter.boons.drinks(vitals.heal_counted(lost * HUNGRY), by);
    }
}

/// Burning ground hurts once, however many patches lie there.
fn scorch(due: &mut Due, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, news: &mut MessageWriter<Struck>, dt: f32) {
    for (foe, at, girth) in standing {
        let mut hottest: Vec<(Entity, f32)> = Vec::new();
        for (by, patch, reach, rate) in &due.burning {
            if at.xz().distance(patch.xz()) < reach + girth && (at.y - patch.y).abs() < 2.0 {
                match hottest.iter_mut().find(|(other, _)| other == by) {
                    Some(found) => found.1 = found.1.max(*rate),
                    None => hottest.push((*by, *rate)),
                }
            }
        }
        for (by, rate) in hottest {
            wear_down(*foe, by, Seed::Ember, rate * dt, everyone, news);
            if let Ok((.., mut fighter, _)) = everyone.get_mut(*foe) {
                fighter.marks.alight = 0.5;
            }
            let Ok((_, _, _, fighter, _)) = everyone.get(*foe) else { continue };
            if fighter.marks.bleeding > 0.0 {
                due.ignites.push((*foe, by, *at));
            }
            if fighter.marks.frozen > 0.0 {
                due.shatters.push((*foe, by, *at));
            }
        }
    }
}

/// One burst of fire, with all it sets off.
#[allow(clippy::too_many_arguments)]
fn explode(
    commands: &mut Commands,
    fire: Fire,
    place: &Place,
    standing: &[(Entity, Vec3, f32)],
    everyone: &mut Everyone,
    fields: &mut Query<(Entity, &mut Field)>,
    due: &mut Due,
    news: &mut MessageWriter<Struck>,
    reacted: &mut MessageWriter<Reacted>,
    bursts: &mut MessageWriter<Burst>,
    deeds: &mut MessageWriter<Deed>,
) {
    let Ok((_, body, _, caster, vitals)) = everyone.get(fire.by) else { return };
    let (wide, hot, sparks, fuse) = (caster.fires(), caster.knows(Skill::HotGround), caster.knows(Skill::Sparks), caster.knows(Skill::EndlessFuse));
    let (caster_at, up, own) = (body.at, !vitals.is_down(), caster.heft(Seed::Ember, vitals));
    let reach = fire.reach * wide;
    let (mut caught, mut twice) = (0, false);
    let (mut gathered, mut puller, mut shared) = (0, None, None);
    for (foe, at) in within(standing, fire.at, reach) {
        let Ok((_, _, _, mut fighter, vitals)) = everyone.get_mut(foe) else { continue };
        if vitals.is_down() {
            continue;
        }
        caught += 1;
        if let Some((by, _)) = fighter.marks.pulled {
            (gathered, puller) = (gathered + 1, Some(by));
        }
        if matches!(fire.blast, Blasts::Meteor { .. }) {
            if let Some((other, _)) = fighter.marks.meteored.filter(|(other, _)| *other != fire.by) {
                shared = Some(other);
            }
            fighter.marks.meteored = Some((fire.by, SHOWER));
        }
        if fighter.tough {
            twice |= fighter.marks.blasted.is_some_and(|(by, _)| by == fire.by);
            fighter.marks.blasted = Some((fire.by, FUSE_AGAIN));
        }
        if fighter.marks.frozen > 0.0 {
            due.shatters.push((foe, fire.by, at));
        }
        if fighter.marks.bleeding > 0.0 {
            due.ignites.push((foe, fire.by, at));
        }
        let towards = (at - fire.at).xz().normalize_or_zero();
        let damage = match fire.blast {
            Blasts::Meteor { .. } => meteor::weakened(fire.damage, at, fire.at, reach),
            _ => fire.damage,
        };
        Harm { towards, shove: 6.0, ..Harm::new(fire.by, Seed::Ember, damage) }.land(foe, everyone, news);
    }
    if let (4.., Some(puller)) = (gathered, puller) {
        deeds.write(Deed::new(Combo::Bomb, [fire.by, puller], fire.at));
    }
    if let Some(other) = shared {
        deeds.write(Deed::new(Combo::MeteorShower, [fire.by, other], fire.at));
    }
    // Once for each cast, whatever it throws after.
    let ground = fire.thrown_by.filter(|ground| fields.get_mut(*ground).is_ok_and(|(_, field)| !field.gave));
    let mut gave = false;
    if fuse
        && (caught >= FUSE_FOES || twice)
        && (fire.thrown_by.is_none() || ground.is_some())
        && let Ok((.., mut vitals)) = everyone.get_mut(fire.by)
    {
        vitals.sap = (vitals.sap + FUSE_SAP).min(SAP_MOST);
        gave = true;
        if let Some(Ok((_, mut field))) = ground.map(|ground| fields.get_mut(ground)) {
            field.gave = true;
        }
    }
    // The rock also falls on whoever called it.
    if fire.blast == (Blasts::Meteor { spares: false }) && up && caster_at.distance(fire.at) < reach {
        meteor::falls_on_caller(fire.by, fire.at, own, everyone, news);
    }
    let mut storms = false;
    for (_, mut field) in fields {
        if field.kind == Kind::Whirlwind && !field.burning && field.age < field.lasts && field.at.distance(fire.at) < WHIRL {
            field.burning = true;
            field.lasts = field.lasts.max(field.age + BURNS_ON);
            storms = true;
            reacted.write(Reacted { kind: Reaction::Firestorm, at: field.at, by: fire.by, victim: None });
        }
    }
    if storms {
        reward(fire.by, everyone);
    }
    if fire.blast == Blasts::Spark {
        bursts.write(Burst { at: fire.at, strong: false });
        return;
    }
    let embers = commands.spawn(Field { half: if hot { HOT_GROUND } else { 0.0 }, gave, ..Field::new(Kind::Embers, fire.by, fire.at, HOT, 1.0) }).id();
    if sparks {
        let turn = fire.at.x * 3.1 + fire.at.z * 1.7;
        for i in 0..3 {
            let way = Vec2::from_angle(turn + i as f32 * std::f32::consts::TAU / 3.0) * SPARKS.2;
            let there = fire.at + Vec3::new(way.x, 0.0, way.y);
            let there = there.with_y(place.0.floor(there.x, there.z, fire.at.y + 0.5));
            commands.spawn(Field { thrown_by: Some(embers), ..Field::new(Kind::Spark, fire.by, there, SPARK_FLIES, fire.damage * SPARKS.0) });
        }
    }
    bursts.write(Burst { at: fire.at, strong: true });
}

/// Ice breaks: it hurts the frozen one and those around.
#[allow(clippy::too_many_arguments)]
fn shatter(who: Entity, by: Entity, at: Vec3, might: f32, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, news: &mut MessageWriter<Struck>, reacted: &mut MessageWriter<Reacted>, deeds: &mut MessageWriter<Deed>) {
    // Once, even if two set it off at the same time.
    let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(who) else { return };
    if fighter.marks.frozen == 0.0 {
        return;
    }
    let spreads = !fighter.marks.unspread;
    if let Some((cut_by, _)) = fighter.marks.wound().filter(|(cut_by, _)| *cut_by != by) {
        deeds.write(Deed::new(Combo::WinterGarden, [by, cut_by], at));
    }
    (fighter.marks.frozen, fighter.held, fighter.chill) = (0.0, 0.0, 0.0);
    Harm::new(by, Seed::Frost, SHATTERS * might).land(who, everyone, news);
    jolt(who, everyone);
    if spreads && everyone.get(by).is_ok_and(|(.., fighter, _)| fighter.knows(Skill::SpreadingCold))
        && let Ok((.., mut fighter, _)) = everyone.get_mut(who)
    {
        fighter.marks.spreads = Some(by);
    }
    for (other, there) in within(standing, at, SPLINTERED).filter(|(other, _)| *other != who) {
        let towards = (there - at).xz().normalize_or_zero();
        Harm { towards, shove: 4.0, ..Harm::new(by, Seed::Frost, SPLINTERS * might) }.land(other, everyone, news);
    }
    reacted.write(Reacted { kind: Reaction::Shatter, at: at + Vec3::Y, by, victim: Some(who) });
    reward(by, everyone);
}

/// The rest of the bleeding burns at once.
fn ignite(who: Entity, by: Entity, at: Vec3, everyone: &mut Everyone, news: &mut MessageWriter<Struck>, reacted: &mut MessageWriter<Reacted>) {
    let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(who) else { return };
    let rest = fighter.marks.bleeding * fighter.marks.gash;
    if rest <= 0.0 || fighter.marks.kindled > 0.0 {
        return;
    }
    (fighter.marks.bleeding, fighter.marks.kindled) = (0.0, IGNITES_AGAIN);
    let tinder = everyone.get(by).is_ok_and(|(_, _, _, fighter, _)| fighter.knows(Skill::Tinder));
    Harm::new(by, Seed::Ember, rest * if tinder { TINDER } else { IGNITES }).land(who, everyone, news);
    jolt(who, everyone);
    reacted.write(Reacted { kind: Reaction::Ignite, at: at + Vec3::Y, by, victim: Some(who) });
    reward(by, everyone);
}

impl Fighter {
    /// The sap of one hit of the swing numbered `swing`.
    pub(crate) fn taps(&mut self, vitals: &mut Vitals, swing: u32, attack: Attack) {
        if self.side != Side::Heroes {
            return;
        }
        let place = &mut self.drawn[swing as usize % 4];
        if place.0 != swing {
            *place = (swing, 0);
        }
        if place.1 < COUNTS {
            place.1 += 1;
            vitals.draw(drawn_by(attack));
        }
    }
}

#[cfg(test)]
#[path = "spell_tests.rs"]
mod tests;
