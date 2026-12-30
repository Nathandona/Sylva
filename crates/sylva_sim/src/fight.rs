//! Attacks, wounds, death. Every attack warns, strikes, then leaves its owner open.

use crate::{
    Body, Gait, Intent, Place,
    answers::Answer,
    balance::Balance,
    packs::Guard,
    arms::{Arms, Attack, Knack, Seed, Seeds, Shape, Temper, Weapon},
    forest,
    gardener,
    magic,
    named::{self, SHELL_AT, SHELL_LASTS, SHELL_LEFT},
    spell::{self, Flight, Marks, PERFECT, Refused, Why},
    movement::{ROLL_TIME, heading, turn_towards},
    mastery::Perk,
    shield::{self, Meets, Shield},
    numbers::{BREATH, ROLL_COST, force},
    risk::{ALONE, DRINK_PACE, Rally},
    newspells::Boons,
    frostthorn::HUNGRY,
    skills::{Skill, Spell},
    wear::{Charm, DEW, OPENING, Outfit, Wear},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Side {
    Heroes,
    Foes,
}

pub const FLINCH: f32 = 0.36;
/// Stamina comes back this long after the last thing that cost some.
const RECOVERS_AFTER: f32 = 0.5;
/// Past this long nothing asks how long ago someone was struck.
const SETTLED: f32 = 30.0;
/// A foe that was just made to flinch holds firm for a while, so it cannot be locked in place.
/// Tough ones are only brought down by their balance (`balance.rs`).
const FIRM: f32 = 1.3;
/// A boulder that hits a tree is stunned for this long.
const STUNNED: f32 = 1.8;
/// No second wound this soon after one, for heroes.
const MERCY: f32 = 0.6;
/// Share of a roll during which nothing touches the hero.
const DODGE: f32 = 0.65;
/// How far an enemy leaps aside, compared to the roll of a hero.
const ASIDE: f32 = 0.6;
/// A shot this close that comes straight on is pushed rather than answered with a bolt.
const INCOMING: f32 = 4.0;
/// A press made this early still counts.
const EARLY: f32 = 0.25;
pub const TIRED: f32 = 5.0;
const ANGER: f32 = 1.3;
const WALK: f32 = 4.2;
/// Share of its windup during which an enemy still follows its prey.
const COMMITS: f32 = 0.6;
/// After pushing an enemy back, casts even at close range for this long.
const PUSHED: f32 = 1.1;
/// Frost slows for this long, and frozen roots hold for this long.
const CHILL: f32 = 2.2;
const HOLD: f32 = 1.5;
const CHILLED_PACE: f32 = 0.5;
/// Heroes shake the cold off sooner than enemies do.
const HERO_CHILL: f32 = 1.3;
/// A blade in the back hurts this much more.
pub const FROM_BEHIND: f32 = 2.0;
/// Share of it that a bloom seed gives back.
const DRINKS: f32 = 0.4;
/// Cuts of a thorn seed bleed: health lost each second, and for how long.
const BLEEDS: f32 = 5.0;
const HERO_BLEEDS: f32 = 3.0;
pub(crate) const BLEEDING: f32 = 3.0;
/// How much further a riposte goes when it leaps to whoever was parried.
const LEAPS_TO: f32 = 2.4;
/// How far a dash goes at least and at most, and how far behind its target it ends.
const DASH: (f32, f32) = (4.0, 7.5);
const PAST: f32 = 1.7;
/// How much harder a gale seed throws back, how much further its roots run, and how close an enemy
/// must be for the lion to roar rather than leap.
const THROWS: f32 = 5.0;
pub(crate) const CARRIES: f32 = 1.5;
const NEAR_LION: f32 = 4.2;
/// The shortest and the longest leap of a stalker, and the share of it spent before it can hurt.
pub(crate) const POUNCE: (f32, f32) = (2.0, 8.0);
const ALOFT: f32 = 0.85;
/// Where a cut brings its owner, in metres from the target, and how fast at most.
const CLOSE: f32 = 1.35;
const LEAP: f32 = 27.0;
/// Below this share of its health someone is nearly dead, and a reaper hurts this much more.
const NEARLY_DEAD: f32 = 0.35;
const REAPS: f32 = 1.5;
/// Sunder: how much more those without balance are hurt. Nectar: health for each chain ended.
const SUNDERS: f32 = 1.35;
const NECTAR: f32 = 5.0;
/// Health that a kill gives to a harvester.
pub(crate) const HARVEST: f32 = 8.0;
/// Share of a blow that an ember seed spreads around it, and damage of the blast of a kill by daggers.
const BLASTS: f32 = 0.45;
const LAST_BLAST: f32 = 18.0;
/// How long it takes to come back from death.
pub const ARRIVAL: f32 = 1.6;

#[derive(Component, Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fighter {
    pub side: Side,
    /// Asleep under ground a lamp holds (`places/mine.rs`): nothing reaches it.
    pub buried: bool,
    pub swing: Option<Attack>,
    /// Seconds since the current swing began.
    pub since: f32,
    /// Seconds left of a flinch.
    pub flinch: f32,
    /// Never flinches from a blow, is never thrown or held, and gets faster when badly hurt.
    pub tough: bool,
    firm: f32,
    mercy: f32,
    #[serde(skip)]
    struck: Vec<Entity>,
    pub(crate) aim: f32,
    /// Who the attack is meant for.
    #[serde(skip)]
    pub(crate) target: Option<Entity>,
    /// How long the attack was held back, 0 to 1.
    pub charge: f32,
    pub(crate) released: bool,
    /// The key of a charged attack is still held: nothing has left yet.
    holding: bool,
    /// Seconds left of being slowed, and of being held in place.
    pub chill: f32,
    pub held: f32,
    /// Seconds left of bleeding, and who caused it.
    pub bleeds: f32,
    #[serde(skip)]
    cut_by: Option<Entity>,
    /// The last one to hurt them: a fall is theirs.
    #[serde(skip)]
    pub(crate) hurt_by: Option<Entity>,
    /// Metres the next dash will cross, and where it began.
    dash: f32,
    dash_from: Vec3,
    pushed: f32,
    /// The last attack was a dash: the next cut is for whoever it went through.
    passed: bool,
    /// Light attacks made in this chain, and how long it can go on.
    step: u8,
    chain: f32,
    wants_blow: Option<bool>,
    wants_roll: bool,
    patience: f32,
    /// What they wear, as of this tick.
    wears: Outfit,
    /// Seconds left in which an attack still follows a roll, and how hard the current one hits.
    opening: f32,
    pub(crate) force: f32,
    /// What spells and reactions left on them.
    pub marks: Marks,
    /// The seed of the spell being cast, and the move of the daggers that follows some.
    pub casting: Option<Spell>,
    pub flight: Option<Flight>,
    wants_cast: Option<Spell>,
    /// Attacks so far, and how many hits of the latest ones gave sap.
    pub(crate) swings: u32,
    pub(crate) drawn: [(u32, u8); 4],
    /// Whether this roll or dash already dodged something, and what it just slipped out of: who, and
    /// whether it was a shot.
    dodged: bool,
    /// Drinking or helping a friend up: they only walk.
    pub(crate) sipping: bool,
    #[serde(skip)]
    pub(crate) slipped: Option<(Entity, bool)>,
    /// The bar of the tough ones, what keeps blows out, and how spells are taken.
    pub balance: Balance,
    pub guard: Guard,
    pub answers: Answer,
    /// Times an answer took effect, for the client to tell.
    pub answered: u32,
    /// The knight's, up or down.
    pub shield: Shield,
    /// The changes of mastery that act now, set by `mastery::equip`.
    /// The skills taken and the spells on the three keys, put here by `skills::equip`.
    pub skills: u64,
    pub spells: [Option<Spell>; 3],
    /// What spells left for a while on a hero.
    pub boons: Boons,
    /// A statue of ice, which only looks like a hero.
    pub decoy: bool,
    /// An eggshell cloak that has not shut since the last rest.
    egg: bool,
    pub perks: u32,
    /// Seconds left in which what a perfect dodge set up waits for its blow.
    pub(crate) primed: f32,
}

impl Fighter {
    /// Nothing hurts them: a wandering light.
    pub(crate) fn untouchable(mut self) -> Self {
        self.mercy = f32::INFINITY;
        self
    }

    /// Neither pushes nor is pushed.
    pub(crate) fn weightless(&self) -> bool {
        self.mercy == f32::INFINITY
    }

    /// Wears the lamp that enemies see from further off.
    pub(crate) fn lamp(&self) -> bool {
        self.wears.wears(Wear::LampHat)
    }

    /// Drops what only the rules ask of an enemy, and counts its blows in coarser steps: a guest
    /// draws it and never plays it, and what has not changed is not sent again. The guest fills
    /// in the time between two steps.
    pub fn only_shown(&mut self) {
        const STEP: f32 = 0.25;
        self.since = if self.swing.is_some() { (self.since / STEP).floor() * STEP } else { 0.0 };
        self.flinch = (self.flinch * 10.0).ceil() / 10.0;
        (self.firm, self.chain, self.patience) = (0.0, 0.0, 0.0);
        self.balance.forget();
        self.shield.forget();
    }

    pub fn new(side: Side) -> Self {
        Self {
            side,
            buried: false,
            swing: None,
            since: 0.0,
            flinch: 0.0,
            tough: false,
            firm: 0.0,
            mercy: 0.0,
            struck: Vec::new(),
            aim: 0.0,
            target: None,
            charge: 0.0,
            released: false,
            holding: false,
            chill: 0.0,
            held: 0.0,
            bleeds: 0.0,
            cut_by: None,
            hurt_by: None,
            dash: 0.0,
            dash_from: Vec3::ZERO,
            pushed: 0.0,
            passed: false,
            step: 0,
            chain: 0.0,
            wants_blow: None,
            wants_roll: false,
            patience: 0.0,
            wears: Outfit::default(),
            opening: 0.0,
            force: 1.0,
            marks: Marks::default(),
            casting: None,
            flight: None,
            wants_cast: None,
            skills: 0,
            spells: [None; 3],
            boons: Boons::default(),
            decoy: false,
            egg: false,
            swings: 0,
            drawn: [(0, 0); 4],
            dodged: false,
            sipping: false,
            slipped: None,
            balance: Balance::default(),
            guard: Guard::default(),
            answers: Answer::None,
            answered: 0,
            shield: Shield::rested(),
            perks: 0,
            primed: 0.0,
        }
    }

    /// Opens a cut that goes on hurting for this long.
    pub(crate) fn cut(&mut self, by: Option<Entity>, seconds: f32) {
        (self.bleeds, self.cut_by) = (seconds, by);
    }

    pub fn answering(self, answers: Answer) -> Self {
        Self { answers, ..self }
    }

    /// What fire does to them: damage, or health given back if below 0.
    pub(crate) fn burns(&mut self, damage: f32) -> f32 {
        let share = self.answers.fire();
        self.answered += (share != 1.0) as u32;
        damage * share
    }

    pub fn tough(self, tough: bool) -> Self {
        Self { tough, ..self }
    }

    /// Starts an attack that nobody asked for.
    pub(crate) fn begin(&mut self, attack: Attack) {
        (self.swing, self.since, self.flinch) = (Some(attack), 0.0, 0.0);
        (self.charge, self.released, self.passed) = (0.0, false, false);
        self.struck.clear();
    }

    /// A guardian in the middle of its change: it cannot be touched.
    pub fn waking(&self) -> bool {
        self.swing == Some(Attack::Wake) || self.buried
    }

    pub fn winding_up(&self) -> bool {
        self.swing.is_some_and(|a| self.since < a.blow().windup)
    }

    /// The weapon has come round to the front, where it can touch someone.
    fn reaches(&self) -> bool {
        self.striking()
            && self.swing.is_some_and(|a| {
                let from = if a.leaps() { a.blow().strike * ALOFT } else { (a.blow().strike * 0.4).min(0.06) };
                self.since >= a.blow().windup + from
            })
    }

    /// Where a leap comes down, and how much of the way there it is: below 0 before it leaves.
    pub fn lands(&self, body: &Body) -> Option<(Vec3, f32)> {
        let attack = self.swing.filter(|attack| attack.leaps())?;
        let blow = attack.blow();
        let share = (self.since - blow.windup) / blow.strike;
        let from = if share < 0.0 { body.at } else { self.dash_from };
        (share < 1.0).then(|| (from + Vec3::new(body.forward().x, 0.0, body.forward().y) * self.dash, share))
    }

    pub fn is_angry(&self, vitals: &Vitals) -> bool {
        self.tough && vitals.health < vitals.health_most * 0.5
    }

    pub(crate) fn can_be_hurt_by(&self, side: Side, body: &Body, vitals: &Vitals) -> bool {
        let dodging = body.roll > ROLL_TIME * (1.0 - DODGE);
        self.side != side && !vitals.is_down() && vitals.arriving == 0.0 && self.mercy == 0.0 && !dodging && !self.dashing() && !self.waking() && self.boons.shelled == 0.0
    }

    /// Turns a leap that has committed towards another spot, to come down there.
    pub(crate) fn redirect(&mut self, body: &mut Body, to: Vec2) {
        let Some(blow) = self.swing.filter(|attack| attack.leaps()).map(Attack::blow) else { return };
        let left = ((blow.windup + blow.strike - self.since) / blow.strike).min(1.0);
        let gap = to - body.at.xz();
        if left < 0.15 || gap == Vec2::ZERO {
            return;
        }
        self.dash = gap.length() / left;
        self.aim = heading(gap);
        body.yaw = self.aim;
        // Where it is said to come down is measured from here.
        if self.since >= blow.windup {
            let ahead = body.forward() * self.dash;
            self.dash_from = Vec3::new(to.x - ahead.x, self.dash_from.y, to.y - ahead.y);
        }
    }

    /// Burrowing: out of reach until just before it comes out.
    pub fn under(&self) -> bool {
        let blow = Attack::Burrow.blow();
        self.swing == Some(Attack::Burrow) && (blow.windup * COMMITS..blow.windup + blow.strike * ALOFT).contains(&self.since)
    }

    /// For those who take no turn of their own.
    pub(crate) fn mercy_runs_out(&mut self, dt: f32) {
        self.mercy = (self.mercy - dt).max(0.0);
    }

    /// A roll that ran into something, as into a tree: the one who rolled stops and is dazed.
    pub(crate) fn dazed(&mut self, seconds: f32) {
        (self.swing, self.flinch, self.firm) = (None, seconds, 0.0);
    }

    /// Notes a blow or a shot of `by` that a roll or a dash has just slipped out of.
    pub(crate) fn slips(&mut self, by: Entity, side: Side, body: &Body, vitals: &Vitals, shot: bool) {
        let blow = Attack::Dash.blow();
        let rolls = body.roll > ROLL_TIME - PERFECT;
        let dashes = self.swing == Some(Attack::Dash) && (blow.windup..blow.windup + PERFECT).contains(&self.since);
        if self.side == Side::Heroes && side != self.side && !vitals.is_down() && vitals.arriving == 0.0 && self.mercy == 0.0 && !self.dodged && (rolls || dashes) {
            self.dodged = true;
            self.slipped = Some((by, shot));
        }
    }

    /// An attack, a roll or a spell was asked for and waits for its turn.
    pub(crate) fn wants_to_act(&self) -> bool {
        self.wants_blow.is_some() || self.wants_roll || self.wants_cast.is_some()
    }

    pub(crate) fn wants_roll(&self) -> bool {
        self.wants_roll
    }

    /// Too fast to be touched, or to be stopped by anyone in the way.
    pub fn dashing(&self) -> bool {
        // From just before it leaves until just after it lands.
        let blow = Attack::Dash.blow();
        let landed = blow.windup + blow.strike;
        // While the key is still held, the hero has not left.
        self.under() || self.flight.is_some() || self.swing == Some(Attack::Dash) && !self.holding && (blow.windup - 0.05..landed + 0.08).contains(&self.since)
    }

    pub fn striking(&self) -> bool {
        self.swing.is_some_and(|a| (a.blow().windup..a.blow().windup + a.blow().strike).contains(&self.since))
    }
}

#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Vitals {
    pub health: f32,
    pub health_most: f32,
    pub stamina: f32,
    pub stamina_most: f32,
    /// What spells are cast with, up to `spell::SAP_MOST`. Only fighting well draws it.
    pub sap: f32,
    /// Seconds since the last effort, and since the last wound.
    rested: f32,
    pub calm: f32,
    /// Seconds since death.
    pub down: f32,
    /// Seconds left of the return from death. Nothing can be done or suffered meanwhile.
    pub arriving: f32,
    /// How much any healing gives, compared to the usual.
    drinks: f32,
    /// Health does not go under this: a phase of the Gardener ends there.
    pub floor: f32,
    /// How much sap fighting well gives, compared to the usual.
    draws: f32,
    /// What was lost a moment ago, and a bloom seed may give back.
    rally: Rally,
    /// Health an Old oak adds to the most one has.
    #[serde(default)]
    grown: f32,
    /// Health the Glass heart holds back of the most one has.
    pub cut: f32,
    returns_to: Vec3,
    returns_after: f32,
}

impl Vitals {
    fn new(health: f32, returns_to: Vec3, returns_after: f32) -> Self {
        Self {
            health,
            health_most: health,
            stamina: 100.0,
            stamina_most: 100.0,
            sap: 0.0,
            rested: 0.0,
            calm: 100.0,
            down: 0.0,
            arriving: 0.0,
            drinks: 1.0,
            floor: 0.0,
            draws: 1.0,
            rally: Rally::new(health),
            grown: 0.0, cut: 0.0,
            returns_to,
            returns_after,
        }
    }

    pub fn hero(spawn: Vec3) -> Self {
        Self::new(100.0, spawn, ALONE)
    }

    pub fn foe(home: Vec3, health: f32, returns_after: f32) -> Self {
        Self::new(health, home, returns_after)
    }

    /// Seconds until the dead come back.
    pub(crate) fn returns_in(&self) -> f32 {
        self.returns_after - self.down
    }

    /// Beaten for good.
    pub(crate) fn never_returns(&mut self) {
        self.returns_after = f32::MAX;
    }

    pub fn returns_to(&self) -> Vec3 {
        self.returns_to
    }

    pub fn return_to(&mut self, place: Vec3) {
        self.returns_to = place;
    }

    pub fn is_down(&self) -> bool {
        self.health <= 0.0
    }

    /// The most health one has of one's own, without what the skills add or take: the one to keep.
    pub fn whole(&self) -> f32 {
        self.health_most + self.cut - self.grown
    }

    /// Holds back this share of the most health one has, or gives it back.
    /// Also adds what an old oak grows.
    pub(crate) fn cut_back(&mut self, share: f32, grown: f32) {
        let whole = self.whole();
        let cut = (whole * share).round();
        if cut != self.cut || grown != self.grown {
            (self.health_most, self.cut, self.grown) = (whole + grown - cut, cut, grown);
            self.health = self.health.min(self.health_most);
        }
    }

    /// Those of a statue: it stands until broken, and never returns.
    pub(crate) fn decoy(health: f32, at: Vec3) -> Self {
        Self::new(health, at, f32::INFINITY)
    }

    /// Heals, and says by how much it did.
    pub(crate) fn heal_counted(&mut self, health: f32) -> f32 {
        let before = self.health;
        self.heal(health);
        self.health - before
    }

    pub(crate) fn heal(&mut self, health: f32) {
        self.rally.note(self.health);
        let before = self.health;
        self.health = (self.health + health * self.drinks).min(self.health_most);
        self.rally.healed(self.health - before, self.health);
    }

    /// Healing that only gives back what was lost a moment ago: that of a bloom seed in a weapon.
    pub(crate) fn win_back(&mut self, health: f32) {
        let held = self.rally.held(self.health);
        self.heal((health * self.drinks).min(held) / self.drinks);
    }

    /// Health that a bloom seed could still give back.
    pub fn winnable(&self) -> f32 {
        self.rally.held(self.health).min(self.health_most - self.health).max(0.0)
    }

    pub(crate) fn remember(&mut self, dt: f32) {
        self.rally.note(self.health);
        self.rally.pass(dt);
    }

    /// How long the dead lie before they come back.
    pub(crate) fn wait(&mut self, seconds: f32) {
        self.returns_after = seconds;
    }

    /// How much longer than usual a hero lies there, for a friend to come.
    pub fn waits(&self) -> f32 {
        (self.returns_after - ALONE).max(0.0)
    }

    /// Breath does not come back for a while, as after an effort.
    pub(crate) fn winded(&mut self) {
        self.rested = 0.0;
    }

    pub(crate) fn draw(&mut self, sap: f32) {
        self.sap = (self.sap + sap * self.draws).min(spell::SAP_MOST);
    }

    pub(crate) fn spend(&mut self, effort: f32) {
        self.stamina = (self.stamina - effort).max(0.0);
        self.rested = 0.0;
    }
}

/// A blow that landed. Clients show it, they never decide it.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Struck {
    pub by: Entity,
    pub victim: Entity,
    pub at: Vec3,
    /// Way the blow was going.
    pub towards: Vec2,
    pub attack: Attack,
    pub seeds: Seeds,
    pub deadly: bool,
    /// A dagger in the back.
    pub behind: bool,
}

/// A blow about to land on someone.
pub(crate) struct Wound {
    pub by: Entity,
    pub attack: Attack,
    pub seeds: Seeds,
    pub knack: Option<Knack>,
    pub damage: f32,
    pub towards: Vec2,
    /// Half the width of the victim.
    pub girth: f32,
    /// The number of the attack, if it is the weapon itself: only then does it draw sap and set off
    /// what spells left.
    pub swing: Option<u32>,
}

/// Whether a blow that goes `towards` someone comes from where they do not look.
fn from_behind(body: &Body, towards: Vec2) -> bool {
    body.forward().dot(towards) > 0.45
}

impl Wound {
    /// Health a bloom seed wins back for the attacker.
    /// Daggers only drink from the back, but deeper.
    pub fn heals(&self, news: &Struck) -> f32 {
        let share = match self.attack.is_dagger() {
            true if news.behind => DRINKS * FROM_BEHIND,
            true => 0.0,
            false => 0.25,
        };
        // A blow that was stopped carries no seed.
        if news.seeds.has(Seed::Bloom) { self.damage * share * self.seeds.depth(Seed::Bloom) } else { 0.0 }
    }

    /// Health a harvester gets from a kill, which is not limited as that of a bloom seed is.
    pub fn reaps(&self, news: &Struck) -> f32 {
        let fed = if self.knack == Some(Knack::Nectar) && self.attack.ends_chain() { NECTAR } else { 0.0 };
        fed + if news.deadly && self.knack == Some(Knack::Harvest) { HARVEST } else { 0.0 }
    }

    /// Damage of the blast this sets off. Blasts only set off others by killing.
    /// Daggers are quick: only their last cut and their kills do it.
    pub fn blasts(&self, news: &Struck) -> Option<f32> {
        let share = match self.attack {
            _ if !news.seeds.has(Seed::Ember) => return None,
            Attack::Blast => 0.0,
            attack if (attack.is_dagger() || attack.is_sword()) && !attack.ends_chain() && !attack.is_heavy() => 0.0,
            _ => BLASTS,
        };
        let kill = if news.deadly && (self.attack.is_dagger() || self.attack.is_sword() || self.attack == Attack::Blast) { LAST_BLAST } else { 0.0 };
        let damage = self.damage * share + kill;
        (damage > 0.0).then_some(damage * self.seeds.depth(Seed::Ember))
    }

    pub fn land(&self, victim: Entity, body: &mut Body, fighter: &mut Fighter, vitals: &mut Vitals) -> Struck {
        let (blow, towards) = (self.attack.blow(), self.towards);
        let behind = self.attack.is_dagger() && from_behind(body, towards);
        let open = fighter.balance.down > 0.0 || fighter.marks.open > 0.0 || fighter.marks.frozen > 0.0 || fighter.flinch > FLINCH;
        let winding = fighter.winding_up();
        if self.swing.is_some() && fighter.side == Side::Foes && fighter.guard.stops(self.attack, towards, body.forward(), open, winding) {
            vitals.calm = 0.0;
            fighter.hurt_by = Some(self.by);
            body.freeze = blow.freeze;
            let at = body.at + Vec3::Y * 1.1 - Vec3::new(towards.x, 0.0, towards.y) * (self.girth + 0.3);
            return Struck { by: self.by, victim, at, towards, attack: self.attack, seeds: Seeds::default(), deadly: false, behind: false };
        }
        // A shield may stop it, or give way.
        let mut felt = 1.0;
        if fighter.side == Side::Heroes {
            match shield::meet(&mut fighter.shield, body, vitals, self.by, self.attack, towards) {
                Meets::Nothing => {}
                Meets::Breaks(share) => (felt, fighter.flinch, fighter.swing) = (share, shield::reeling(), None),
                Meets::Stops => {
                    fighter.hurt_by = Some(self.by);
                    return shield::warded(self.by, victim, body, towards);
                }
            }
        }
        let weak = vitals.health < vitals.health_most * NEARLY_DEAD;
        let reaped = if weak && self.knack == Some(Knack::Reaper) { REAPS } else { 1.0 };
        let sunders = if self.knack == Some(Knack::Sunder) && fighter.balance.down > 0.0 { SUNDERS } else { 1.0 };
        let damage = self.damage * sunders * fighter.wears.feels(vitals.health >= vitals.health_most, fighter.swing.is_some()) * reaped * felt * if behind { FROM_BEHIND } else { 1.0 };
        let fed = self.attack == Attack::Blast && self.seeds.has(Seed::Ember) && fighter.answers.fire() < 0.0;
        let damage = if self.attack == Attack::Blast && self.seeds.has(Seed::Ember) { fighter.burns(damage) } else { damage } * fighter.balance.hurts();
        if fed {
            vitals.health = (vitals.health - damage).min(vitals.health_most);
            return Struck { by: self.by, victim, at: body.at + Vec3::Y, towards, attack: self.attack, seeds: Seeds::default(), deadly: false, behind: false };
        }
        if fighter.side == Side::Heroes {
            fighter.pricks(self.by);
        }
        if fighter.side == Side::Heroes && fighter.boons.stops > 0.0 {
            fighter.boons.stops = 0.0;
            return shield::warded(self.by, victim, body, towards);
        }
        let taken = fighter.marks.suffer(self.by, damage) * fighter.eased();
        let taken = fighter.boons.soak(taken);
        let taken = fighter.shares(taken);
        vitals.health = (vitals.health - taken).max(vitals.floor);
        if self.swing.is_some() {
            // The knight's last cut also breaks what a spell set up: not every stop earns a heavy one.
            let heavy = self.attack.is_heavy() || self.attack == Attack::Cleave;
            fighter.marks.struck(self.by, heavy, self.seeds.has(Seed::Ember), from_behind(body, towards));
        }
        // A spell that is not let go yet is lost, whatever the wound.
        let steadfast = fighter.has(Perk::Steadfast) && fighter.swing == Some(Attack::Spell);
        if fighter.swing == Some(Attack::Spell) && fighter.winding_up() && !steadfast {
            fighter.swing = None;
        }
        vitals.calm = 0.0;
        fighter.hurt_by = Some(self.by);
        // A shell shuts round whoever is left nearly dead, or dead.
        if fighter.egg && vitals.health <= vitals.health_most * SHELL_AT {
            vitals.health = vitals.health.max(SHELL_LEFT);
            (fighter.egg, fighter.bleeds) = (false, 0.0);
            (fighter.boons.shelled, fighter.boons.shell_floor) = (SHELL_LASTS, vitals.health);
        }
        let deadly = vitals.is_down();
        // Warned blows are not stopped by light ones, only by heavy ones.
        let stands_firm = fighter.side == Side::Foes && (fighter.winding_up() || fighter.firm > 0.0 || fighter.tough || fighter.swing == Some(Attack::Tumble))
            || fighter.wears.wears(Wear::BarkHat) && fighter.swing.is_some();
        let breaks = blow.breaks && !fighter.tough;
        if deadly || (breaks || blow.staggers && !stands_firm) && !steadfast {
            fighter.flinch = FLINCH.max(if felt < 1.0 { shield::reeling() } else { 0.0 });
            fighter.swing = None;
            fighter.firm = FLINCH + FIRM;
            body.shove = towards * blow.shove * if fighter.tough { 0.2 } else { 1.0 };
        } else {
            body.shove = towards * blow.shove * if fighter.tough { 0.05 } else if stands_firm { 0.3 } else { 1.0 };
        }
        if self.seeds.has(Seed::Gale) && !fighter.tough {
            body.shove += towards * THROWS * self.seeds.depth(Seed::Gale);
            if fighter.side == Side::Foes {
                fighter.marks.throw(self.by);
            }
        }
        body.shove *= fighter.wears.thrown();
        if self.seeds.has(Seed::Frost) {
            let depth = self.seeds.depth(Seed::Frost);
            fighter.chill = if fighter.side == Side::Heroes { HERO_CHILL } else { CHILL * depth };
            if self.attack == Attack::Roots && !fighter.tough {
                fighter.held = HOLD * depth;
                body.shove = Vec2::ZERO;
            }
        }
        if self.knack == Some(Knack::Winter) && self.attack.ends_chain() {
            fighter.chill = CHILL;
            if !fighter.tough {
                fighter.held = HOLD;
            }
        }
        if self.knack == Some(Knack::Rime) && self.attack.is_heavy() && !fighter.tough {
            (fighter.chill, fighter.held) = (CHILL, HOLD);
            body.shove = Vec2::ZERO;
        }
        if self.knack == Some(Knack::Barbed) && self.attack.ends_chain() {
            fighter.cut(Some(self.by), BLEEDING);
        }
        if self.knack == Some(Knack::Squall) && self.attack.ends_chain() && !fighter.tough {
            body.shove += towards * THROWS;
        }
        // What the weapon has just set, and nothing that was there before.
        if self.seeds.has(Seed::Frost) {
            let rimed = self.knack == Some(Knack::Rime) && self.attack.is_heavy();
            let winter = self.knack == Some(Knack::Winter) && self.attack.ends_chain();
            let roots = self.attack == Attack::Roots;
            let holds = !fighter.tough && (roots || winter || rimed);
            fighter.marks.frosted = Some((self.by, fighter.chill, if holds { fighter.held } else { 0.0 }));
        }
        // Claws cut heroes too, where thorns grow.
        if self.seeds.has(Seed::Thorn) && (self.attack.is_dagger() || matches!(self.attack, Attack::Cleave | Attack::Riposte) || fighter.side == Side::Heroes && self.attack.is_swing() && self.attack != Attack::Blast) {
            fighter.cut(Some(self.by), BLEEDING * self.seeds.depth(Seed::Thorn));
        }
        if fighter.side == Side::Heroes {
            fighter.mercy = MERCY;
            body.roll = 0.0;
        }
        if fighter.boons.shelled > 0.0 {
            fighter.bleeds = 0.0;
        }
        body.freeze = blow.freeze;
        let at = body.at + Vec3::Y * 1.1 - Vec3::new(towards.x, 0.0, towards.y) * self.girth;
        Struck { by: self.by, victim, at, towards, attack: self.attack, seeds: self.seeds, deadly, behind }
    }
}

pub(crate) type Everyone<'w, 's, F = ()> =
    Query<'w, 's, (Entity, &'static mut Body, &'static mut Intent, &'static mut Fighter, &'static mut Vitals), F>;

fn angle_between(a: f32, b: f32) -> f32 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

pub fn act(time: Res<Time>, mut everyone: Everyone, arms: Query<(&Arms, &Gait)>, place: Res<Place>, shots: Query<&magic::Shot>, rolls: (Query<&gardener::Stroke>, Query<&gardener::Hex>), mut refused: MessageWriter<Refused>) {
    let dt = time.delta_secs();
    let standing: Vec<(Entity, Side, Vec2)> = everyone
        .iter()
        .filter(|(_, _, _, fighter, vitals)| !vitals.is_down() && vitals.arriving == 0.0 && !fighter.buried)
        .map(|(entity, body, _, fighter, _)| (entity, fighter.side, body.at.xz()))
        .collect();

    for (entity, mut body, mut intent, mut fighter, mut vitals) in &mut everyone {
        let Ok((arms, gait)) = arms.get(entity) else { continue };
        if body.freeze > 0.0 {
            continue;
        }
        let (intent, fighter) = (&mut *intent, &mut *fighter);
        let slowed = pass_time(&mut body, fighter, &mut vitals, arms, dt);
        if vitals.is_down() || vitals.arriving > 0.0 {
            lie_down(&mut body, intent, fighter);
            continue;
        }
        recover(fighter, &mut vitals, arms, dt);

        let slot = intent.cast.take();
        // The move of a spell goes on to its end, led by `spell::cast`.
        if fighter.flight.is_some() {
            (intent.attack, intent.heavy, intent.roll) = (false, false, false);
            continue;
        }
        // The knight's heavy key raises the shield instead of striking.
        let knight = fighter.side == Side::Heroes && arms.weapon() == Weapon::Sword;
        listen(entity, &body, intent, fighter, &vitals, arms, knight, slot, &mut refused);

        if fighter.swing.is_some() {
            fighter.since += slowed * arms.gear.speed() * fighter.haste();
        }
        if fighter.held > 0.0 {
            fighter.swing = None;
            body.driven = Some(Vec2::ZERO);
            continue;
        }
        hold_and_tumble(&mut body, intent, fighter, &mut vitals, arms, gait, &place, dt);
        let (may_chain, may_roll, waiting) = progress(fighter);
        if fighter.flinch > 0.0 {
            body.driven = Some(Vec2::ZERO);
            continue;
        }
        if knight {
            guard(&body, intent, fighter, &mut vitals, arms, &standing);
        }
        // A press made during a swing waits for its turn, otherwise it is soon forgotten.
        if fighter.patience == 0.0 && !waiting {
            fighter.wants_blow = None;
            fighter.wants_roll = false;
            fighter.wants_cast = None;
        }

        let wears = arms.outfit;
        if fighter.wants_roll && (may_roll || fighter.has(Perk::AnyRoll)) && body.can_roll() && (vitals.stamina > TIRED || fighter.boons.free_rolls > 0) {
            fighter.pays_roll(&mut vitals, ROLL_COST * wears.rolls_for());
            fighter.opening = ROLL_TIME + OPENING;
            fighter.swing = None;
            fighter.wants_roll = false;
            fighter.dodged = false;
            intent.roll = true;
        } else if let Some(spell) = fighter.wants_cast
            && may_chain
            && body.grounded
            && body.roll == 0.0
        {
            begin_spell(entity, spell, &body, intent, fighter, arms, &standing, &mut refused);
        } else if let Some(heavy) = fighter.wants_blow
            && may_chain
            && body.grounded
            && body.roll == 0.0
            && vitals.stamina > TIRED
        {
            begin_attack(heavy, &body, intent, fighter, &mut vitals, arms, &standing, &shots, &rolls);
        }

        follow_dash(&mut body, fighter, &standing, dt);
        aim_leap(&body, fighter, &standing);
        drive(&mut body, intent, fighter, arms, &standing, slowed, dt);
    }
}

/// Those standing: who they are, their side and where.
type Standing = [(Entity, Side, Vec2)];

/// Runs the timers, and puts on the body what cold, clothes and spells make of its pace. Returns
/// how much of the tick goes by for an attack.
fn pass_time(body: &mut Body, fighter: &mut Fighter, vitals: &mut Vitals, arms: &Arms, dt: f32) -> f32 {
    fighter.shield.pass(dt);
    (fighter.shield.spring, fighter.shield.light) = (arms.gear.knack == Some(Knack::Spring), arms.gear.tempered(Temper::Light));
    (fighter.shield.quick, fighter.shield.all) = (fighter.has(Perk::Reparry), fighter.has(Perk::AllSides));
    fighter.primed = (fighter.primed - dt).max(0.0);
    fighter.boons.pass(dt);
    for timer in [&mut fighter.flinch, &mut fighter.firm, &mut fighter.mercy, &mut fighter.chain, &mut fighter.patience, &mut fighter.chill, &mut fighter.held, &mut fighter.pushed, &mut fighter.opening] {
        *timer = (*timer - dt).max(0.0);
    }
    if arms.outfit.charmed(Charm::Warmth) {
        fighter.chill = (fighter.chill - dt).max(0.0);
    }
    // Cold slows everything, the attack included.
    let cold = if fighter.chill > 0.0 { CHILLED_PACE } else { 1.0 };
    let wears = arms.outfit;
    (fighter.wears, vitals.drinks, vitals.draws) = (wears, wears.drinks(), wears.draws());
    fighter.egg = wears.wears(Wear::EggshellCloak) && !arms.cracked;
    body.lily = wears.wears(Wear::LilyBoots);
    (body.pace, body.rolls, body.rooted) = (cold * wears.pace() * fighter.marks.slowed() * fighter.marks.dozes() * fighter.boons.pace() * if fighter.sipping { DRINK_PACE } else { 1.0 }, if fighter.side == Side::Foes { ASIDE } else { wears.rolls() }, wears.wears(Wear::BarkBoots));
    let slowed = dt * (0.5 + 0.5 * cold) * if fighter.is_angry(&vitals) { ANGER } else { 1.0 };
    // Neither is read past a few seconds, and one that stops growing need not be sent again.
    vitals.rested = (vitals.rested + dt).min(RECOVERS_AFTER * 2.0);
    vitals.calm = (vitals.calm + dt).min(SETTLED.max(vitals.calm));
    vitals.arriving = (vitals.arriving - dt).max(0.0);
    slowed
}

fn lie_down(body: &mut Body, intent: &mut Intent, fighter: &mut Fighter) {
    *intent = Intent::default();
    fighter.swing = None;
    fighter.wants_blow = None;
    fighter.wants_roll = false;
    fighter.wants_cast = None;
    fighter.flight = None;
    fighter.shield = Shield::rested();
    body.driven = Some(Vec2::ZERO);
}

/// Breath comes back, and the wounds of enemies close.
fn recover(fighter: &Fighter, vitals: &mut Vitals, arms: &Arms, dt: f32) {
    let wears = arms.outfit;
    if vitals.rested > RECOVERS_AFTER {
        let held = if fighter.shield.up { shield::BREATHES } else { 1.0 };
        vitals.stamina = (vitals.stamina + BREATH * wears.breath() * held * dt).min(vitals.stamina_most);
    }
    // Wounds of enemies close once left in peace. Those of heroes never do, see `risk.rs`.
    if fighter.side == Side::Foes && vitals.calm > 12.0 {
        vitals.health = (vitals.health + 7.0 * dt).min(vitals.health_most);
    }
}

/// Takes in what was just pressed: what is wanted waits for its turn.
#[allow(clippy::too_many_arguments)]
fn listen(entity: Entity, body: &Body, intent: &mut Intent, fighter: &mut Fighter, vitals: &Vitals, arms: &Arms, knight: bool, slot: Option<u8>, refused: &mut MessageWriter<Refused>) {
    if body.roll == 0.0 && !fighter.dashing() {
        fighter.dodged = false;
    }
    if knight {
        if intent.attack || intent.roll || intent.jump || slot.is_some() || fighter.flinch > 0.0 {
            fighter.shield.lower();
            fighter.shield.wanted = 0.0;
        }
        if std::mem::take(&mut intent.heavy) {
            fighter.shield.wanted = EARLY;
            (fighter.wants_blow, fighter.wants_roll, fighter.wants_cast) = (None, false, None);
        }
    } else {
        fighter.shield.lower();
        fighter.shield.earned = None;
    }
    if intent.attack || intent.heavy {
        fighter.wants_cast = None;
        fighter.wants_blow = Some(intent.heavy);
        fighter.wants_roll = false;
        fighter.patience = EARLY;
    }
    if intent.roll {
        fighter.wants_roll = true;
        fighter.wants_blow = None;
        fighter.wants_cast = None;
        fighter.patience = EARLY;
    }
    let casts = fighter.side == Side::Heroes && Weapon::HELD.contains(&arms.weapon());
    if let Some(spell) = slot.filter(|_| casts).and_then(|slot| fighter.spells.get(slot as usize).copied().flatten()) {
        if vitals.sap < spell.cost(fighter.skills) {
            refused.write(Refused { by: entity, why: Why::Sap });
        } else {
            (fighter.wants_cast, fighter.wants_blow, fighter.wants_roll) = (Some(spell), None, false);
            fighter.patience = EARLY;
        }
    }
    (intent.attack, intent.heavy, intent.roll) = (false, false, false);
}

/// A held attack grows, and a tree ends a boulder's roll.
#[allow(clippy::too_many_arguments)]
fn hold_and_tumble(body: &mut Body, intent: &Intent, fighter: &mut Fighter, vitals: &mut Vitals, arms: &Arms, gait: &Gait, place: &Place, dt: f32) {
    // Held back at the end of the windup, the attack grows.
    if let Some(attack) = fighter.swing {
        let blow = attack.blow();
        if blow.charge > 0.0 && !fighter.released && fighter.since >= blow.windup && intent.heavy_held {
            fighter.since = blow.windup - 0.0001;
            fighter.charge = (fighter.charge + dt / blow.charge * if arms.gear.knack == Some(Knack::Spring) { 2.0 } else { 1.0 }).min(1.0);
            vitals.rested = 0.0;
        }
    }
    fighter.holding = fighter.swing.is_some_and(|attack| attack.blow().charge > 0.0 && !fighter.released && intent.heavy_held && fighter.since <= attack.blow().windup);
    // A tree ends a boulder's roll, and leaves it dazed.
    if fighter.swing == Some(Attack::Tumble) && fighter.striking() {
        let ahead = body.at.xz() + body.forward() * 0.2;
        if place.0.blocked(ahead, gait.radius) {
            fighter.swing = None;
            fighter.flinch = STUNNED;
            fighter.firm = 0.0;
            body.shove = body.forward() * -5.0;
        }
    }
}

/// How far into the swing: whether a chain or a roll may start before it is quite over, and whether
/// one must wait. A swing that is over ends here.
fn progress(fighter: &mut Fighter) -> (bool, bool, bool) {
    let (mut may_chain, mut may_roll, mut waiting) = (true, true, false);
    if let Some(attack) = fighter.swing {
        let blow = attack.blow();
        let landed = blow.windup + blow.strike;
        may_chain = fighter.since > landed + blow.recover * 0.4;
        may_roll = fighter.since < blow.windup * if blow.charge > 0.0 || attack == Attack::Spell { 1.0 } else { 0.6 } || fighter.since > landed;
        waiting = true;
        if fighter.since > landed + blow.recover {
            fighter.swing = None;
            waiting = false;
        }
    }
    (may_chain, may_roll, waiting)
}

/// The knight's shield, and the answer to what it stopped.
fn guard(body: &Body, intent: &Intent, fighter: &mut Fighter, vitals: &mut Vitals, arms: &Arms, standing: &Standing) {
    let wears = arms.outfit;
    // Let go: a stop is answered.
    if fighter.shield.up && !intent.heavy_held && fighter.shield.since >= shield::LEAST {
        if let Some((attack, whom, _)) = fighter.shield.earned.take().filter(|_| vitals.stamina > TIRED) {
            let gap = standing.iter().find(|(foe, ..)| *foe == whom).map(|(_, _, at)| *at - body.at.xz()).filter(|gap| gap.length() < 7.0);
            fighter.target = gap.map(|_| whom);
            fighter.aim = gap.map_or(body.yaw, heading);
            fighter.swings += 1;
            vitals.spend(attack.blow().stamina * arms.gear.effort() * wears.effort(true));
            fighter.force = force(&wears, &arms.gear, true, attack, fighter.opening > 0.0) * fighter.glass();
            fighter.opening = 0.0;
            fighter.begin(attack);
            fighter.chain = 0.0;
        }
        fighter.shield.lower();
    }
    // The guard may cut a swing short before it strikes, or after.
    let free = fighter.swing.is_none_or(|attack| {
        let blow = attack.blow();
        attack != Attack::Spell && (fighter.since < blow.windup * 0.6 || fighter.since > blow.windup + blow.strike)
    });
    let asked = fighter.shield.wanted > 0.0 || intent.heavy_held && fighter.swing.is_none();
    if !fighter.shield.up && asked && free && body.grounded && body.roll == 0.0 && !intent.roll && vitals.stamina > 0.0 {
        fighter.swing = None;
        fighter.shield.raise(false);
    }
}

/// The point someone looks at or walks towards, as a heading.
fn looks(intent: &Intent) -> Option<Vec2> {
    intent.face.or(intent.look).or((intent.walk.length_squared() > 0.01).then_some(intent.walk))
}

#[allow(clippy::too_many_arguments)]
fn begin_spell(entity: Entity, spell: Spell, body: &Body, intent: &Intent, fighter: &mut Fighter, arms: &Arms, standing: &Standing, refused: &mut MessageWriter<Refused>) {
    // Aims as attacks do, as far as a spell goes.
    let here = body.at.xz();
        let aim = looks(intent).map_or(body.yaw, heading);
    let target = standing
        .iter()
        .filter(|(_, side, _)| *side != fighter.side)
        .map(|(foe, _, at)| (*foe, *at - here, angle_between(heading(*at - here), aim)))
        .filter(|(_, gap, off)| gap.length() < spell::FAR && *off < 0.4)
        .min_by(|a, b| (a.1.length() * (1.0 + a.2 * 3.0)).total_cmp(&(b.1.length() * (1.0 + b.2 * 3.0))));
    fighter.wants_cast = None;
    if target.is_none() && arms.weapon() == Weapon::Daggers && spell.needs_someone(Weapon::Daggers) {
        refused.write(Refused { by: entity, why: Why::Nobody });
    } else {
        fighter.target = target.map(|(foe, ..)| foe);
        fighter.aim = target.map_or(aim, |(_, gap, _)| heading(gap));
        fighter.casting = Some(spell);
        fighter.swing = Some(Attack::Spell);
        (fighter.since, fighter.charge, fighter.released) = (0.0, 0.0, false);
        (fighter.passed, fighter.chain) = (false, 0.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn begin_attack(
    heavy: bool,
    body: &Body,
    intent: &Intent,
    fighter: &mut Fighter,
    vitals: &mut Vitals,
    arms: &Arms,
    standing: &Standing,
    shots: &Query<&magic::Shot>,
    rolls: &(Query<&gardener::Stroke>, Query<&gardener::Hex>),
) {
    let wears = arms.outfit;
    let here = body.at.xz();
    let foes = || standing.iter().filter(|(_, side, _)| *side != fighter.side).map(|(foe, _, at)| (*foe, *at - here));
        let crossed = fighter.target.filter(|_| fighter.passed && !heavy && fighter.chain > 0.0);
    let crossed = foes().find(|(foe, gap)| Some(*foe) == crossed && gap.length() < 4.5);
    let aim = crossed.map(|(_, gap)| heading(gap)).unwrap_or(looks(intent).map_or(body.yaw, heading));
    let far = wears.reaches();
    let arm = if arms.weapon() == Weapon::Mane { NEAR_LION } else { 1.9 };
    let close = fighter.pushed == 0.0 && foes().any(|(_, gap)| gap.length() < arm && angle_between(heading(gap), aim) < 1.4);
    // A shot about to arrive calls for the push too, which sends it back.
    let incoming = (arms.weapon() == Weapon::Staff && !heavy)
        .then(|| {
            let coming = shots.iter().filter(|shot| shot.side != fighter.side).map(|shot| (shot.at.xz() - here, shot.way.xz()));
            // So does whatever the Gardener sends rolling over its garden.
            let rolling = rolls.0.iter().filter_map(gardener::Stroke::rolling).chain(rolls.1.iter().filter_map(gardener::Hex::rolling));
            let coming = coming.chain(rolling.filter(|_| fighter.side == Side::Heroes).map(|(at, way)| (at - here, way)));
            coming.filter(|(gap, way)| gap.length() < INCOMING && way.normalize_or_zero().dot(-gap.normalize_or_zero()) > 0.8).map(|(gap, _)| gap).next()
        })
        .flatten();
    let close = close || incoming.is_some();
    if fighter.chain == 0.0 {
        fighter.step = 0;
    }
    let chosen = intent.art.filter(|_| fighter.side == Side::Foes);
    let mut attack = chosen.unwrap_or_else(|| arms.weapon().attack(heavy, fighter.step, close));
    // After a perfect dodge the next bolt is a great one.
    if fighter.has(Perk::Primed) && fighter.primed > 0.0 && matches!(attack, Attack::Bolt) {
        (attack, fighter.primed) = (Attack::GreatBolt, 0.0);
    }
    let blow = attack.blow();
    // Turns to the enemy closest to where the attack is aimed.
    let (reach, half) = match blow.shape {
        _ if attack == Attack::Dash => (DASH.1, 0.6),
        _ if attack.leaps() => (POUNCE.1 + 1.0, 0.6),
        Shape::Arc { reach, half } => (reach * far + if attack.is_dagger() { 2.5 } else { 1.8 }, half),
        Shape::Shot { range, .. } => (range * far + 1.0, 0.4),
        Shape::Roots { long, .. } => (long * far, 0.4),
    };
    let target = foes()
        .map(|(foe, gap)| (foe, gap, angle_between(heading(gap), aim)))
        .filter(|(_, gap, off)| gap.length() < reach && *off < half)
        .min_by(|a, b| (a.1.length() * (1.0 + a.2 * 3.0)).total_cmp(&(b.1.length() * (1.0 + b.2 * 3.0))));
    fighter.target = target.map(|(foe, ..)| foe);
    fighter.aim = target.map_or(aim, |(_, gap, _)| heading(gap));
    if let Some(gap) = incoming.filter(|_| attack == Attack::Push) {
        fighter.aim = heading(gap);
    }
    fighter.swings += 1;
    vitals.spend(blow.stamina * arms.gear.effort() * wears.effort(heavy));
    fighter.force = force(&wears, &arms.gear, heavy, attack, fighter.opening > 0.0) * fighter.glass();
    fighter.opening = 0.0;
    fighter.swing = Some(attack);
    fighter.since = 0.0;
    fighter.charge = 0.0;
    fighter.released = false;
    fighter.passed = attack == Attack::Dash;
    fighter.struck.clear();
    fighter.wants_blow = None;
    fighter.chain = blow.windup + blow.strike + blow.recover + 0.35;
    match attack {
        Attack::Push => fighter.pushed = PUSHED,
        _ if heavy => fighter.step = 0,
        _ => fighter.step = (fighter.step + 1) % 3,
    }
}

/// A dash is measured on its prey, then turns round behind them.
fn follow_dash(body: &mut Body, fighter: &mut Fighter, standing: &Standing, dt: f32) {
    if fighter.swing == Some(Attack::Dash) {
        let prey = fighter.target.and_then(|target| standing.iter().find(|(foe, ..)| *foe == target)).map(|(_, _, at)| *at - body.at.xz());
        if fighter.since < Attack::Dash.blow().windup {
            let free = DASH.0 + (DASH.1 - DASH.0) * fighter.charge;
            fighter.dash = prey.map_or(free, |gap| (gap.length() + PAST).clamp(DASH.0, DASH.1));
            fighter.dash_from = body.at;
            if let Some(gap) = prey {
                fighter.aim = heading(gap);
            }
        } else if !fighter.striking()
            && let Some(gap) = prey
        {
            // Turns round at once, blade ready for their back.
            body.yaw = turn_towards(body.yaw, heading(gap), 22.0 * dt);
        }
    }
}

fn aim_leap(body: &Body, fighter: &mut Fighter, standing: &Standing) {
    let leap = fighter.swing.filter(|attack| attack.leaps()).map(|attack| attack.blow().windup);
    if let Some(windup) = leap.filter(|windup| fighter.since < *windup) {
        // Aims at where its prey is, until it commits.
        if fighter.since < windup * COMMITS {
            let prey = fighter.target.and_then(|target| standing.iter().find(|(foe, ..)| *foe == target));
            fighter.dash = prey.map_or(4.0, |(_, _, at)| (at.distance(body.at.xz()) - 0.6).clamp(POUNCE.0, POUNCE.1));
        }
        fighter.dash_from = body.at;
    }
}

/// How the body moves while it attacks.
fn drive(body: &mut Body, intent: &Intent, fighter: &mut Fighter, arms: &Arms, standing: &Standing, slowed: f32, dt: f32) {
    let wears = arms.outfit;
    // Blades close the last steps by themselves, and stop short of walking into someone.
    let prey = fighter.target.and_then(|target| standing.iter().find(|(foe, ..)| *foe == target)).map(|(_, _, at)| at.distance(body.at.xz()));
    body.driven = fighter.swing.map(|attack| {
        let blow = attack.blow();
        // Casting does not stop the feet.
        let wanted = intent.walk.clamp_length_max(1.0) * WALK * wears.glides(blow.glide) * body.pace;
        // A faster strike still goes as far.
        let speed = arms.gear.speed();
        let glide = |body: &Body, rate: f32| wanted + (body.velocity.xz() - wanted) * (-rate * dt).exp();
        if fighter.since < blow.windup {
            // A foe follows its prey at first, then commits: that is the time to dodge.
            // A hero aims until the last moment, and freely while charging.
            let follows = fighter.side == Side::Heroes || fighter.since < blow.windup * forest::commits(attack, COMMITS);
            let charging = fighter.charge > 0.0 && fighter.target.is_none();
            let homes = attack == Attack::Dash && fighter.target.is_some();
            if follows && !homes && let Some(face) = intent.face.or(intent.look.filter(|_| charging)) {
                fighter.aim = heading(face);
            }
            let quick = if fighter.side == Side::Foes { 7.0 } else { 20.0 };
            body.yaw = turn_towards(body.yaw, fighter.aim, quick * dt);
            glide(&body, 10.0)
        } else if fighter.since < blow.windup + blow.strike {
            match () {
                _ if attack == Attack::Dash => body.forward() * fighter.dash / blow.strike * speed,
                // As fast as its time goes, so that anger or cold do not change where it lands.
                _ if attack.leaps() => body.forward() * fighter.dash / blow.strike * slowed / dt.max(1e-6),
                _ if let Some(far) = prey.filter(|_| fighter.side == Side::Foes)
                    && let Some(fast) = forest::closing(attack, far, (blow.windup + blow.strike - fighter.since).max(dt)) => body.forward() * fast,
                _ if attack.is_dagger() && prey.is_some() => body.forward() * ((prey.unwrap_or(0.0) - CLOSE) / ((blow.windup + blow.strike - fighter.since) / speed).max(dt)).clamp(0.0, LEAP),
                _ if blow.lunge > 0.0 || blow.glide == 0.0 => body.forward() * blow.lunge * speed * if attack == Attack::Riposte && fighter.has(Perk::Leap) { LEAPS_TO } else { 1.0 },
                _ => glide(&body, 10.0),
            }
        } else {
            glide(&body, 14.0)
        }
    });
    // Behind the shield one walks, and turns to what one looks at.
    if fighter.shield.up {
        if let Some(face) = intent.face.or(intent.look).or((intent.walk.length_squared() > 0.01).then_some(intent.walk)) {
            body.yaw = turn_towards(body.yaw, heading(face), 11.0 * dt);
        }
        let wanted = intent.walk.clamp_length_max(1.0) * WALK * if fighter.has(Perk::Stride) { 1.0 } else { shield::WALKS } * body.pace;
        body.driven = Some(wanted + (body.velocity.xz() - wanted) * (-14.0 * dt).exp());
    }
}

pub fn strike(
    mut commands: Commands,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    place: Res<Place>,
    mut news: MessageWriter<Struck>,
) {
    let mut blows = Vec::new();
    for (by, body, _, mut fighter, vitals) in &mut everyone {
        let Some(attack) = fighter.swing else { continue };
        if !fighter.reaches() || vitals.is_down() || body.freeze > 0.0 {
            continue;
        }
        let Ok(arms) = arms.get(by) else { continue };
        let seeds = arms.seeds;
        // Spells are let go by `spell::cast`.
        if matches!(attack, Attack::Spell | Attack::Wake | Attack::Lob | Attack::Downpour) {
            continue;
        }
        if let Shape::Arc { reach, half } = attack.blow().shape {
            blows.push((by, fighter.side, body.at, body.yaw, body.forward(), attack, seeds, reach * arms.outfit.reaches(), half, fighter.struck.clone(), fighter.charge, arms.might() * fighter.force * fighter.marks.weak(), arms.gear.knack, fighter.swings, false));
            // The sweeping riposte, and the blow that counts as from behind after a dodge.
            if let Some(last) = blows.last_mut() {
                if attack == Attack::Riposte && fighter.has(Perk::Whirl) {
                    last.8 = std::f32::consts::PI;
                }
                if attack.is_dagger() && fighter.has(Perk::SlipBack) && fighter.primed > 0.0 {
                    last.14 = true;
                }
            }
        } else if !fighter.released {
            magic::cast(&mut commands, by, &body, &fighter, arms, attack);
        }
        if (attack == Attack::CrossCut && seeds.has(Seed::Gale) || attack == Attack::Dash && fighter.has(Perk::DashWind)) && !fighter.released {
            magic::cast(&mut commands, by, &body, &fighter, arms, Attack::WindCut);
        }
        if attack == Attack::Dash && !fighter.released && seeds.has(Seed::Frost) {
            magic::freeze_path(&mut commands, by, fighter.side, seeds, fighter.dash_from, body.forward(), fighter.dash);
        }
        if matches!(attack, Attack::Riposte | Attack::Bash) && !fighter.released && seeds.has(Seed::Ember) {
            let ahead = body.at + Vec3::new(body.forward().x, 0.0, body.forward().y) * 2.0;
            spell::leaves_fire(&mut commands, by, ahead);
            commands.spawn(magic::Blast::new(by, fighter.side, seeds, ahead, Attack::Bash.blow().damage * 0.5 * arms.might()));
        }
        if !fighter.released && attack.is_heavy() {
            named::leave(&mut commands, by, &body, &fighter, arms, attack, (fighter.dash_from, fighter.dash));
        }
        if !fighter.released && attack.is_heavy() && fighter.knows(Skill::PunchingBag) {
            fighter.boons.punch = true;
        }
        fighter.released = true;
    }

    for (by, side, from, yaw, forward, attack, seeds, reach, half, already, charge, might, knack, swing, at_back) in blows {
        let blow = attack.blow();
        let (mut landed, mut healed, mut reaped, mut frozen) = (Vec::new(), 0.0, 0.0, 0.0f32);
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let gap = body.at - from;
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let away = gap.xz().length();
            let ahead = away < 0.6 || angle_between(heading(gap.xz()), yaw) < half;
            if already.contains(&victim) || away > reach + girth || gap.y.abs() > 1.7 || !ahead {
                continue;
            }
            // Inside a ring, or above a low sweep.
            if away < forest::safe_within(attack) || forest::cleared(&place.0, attack, &body) {
                continue;
            }
            if !fighter.can_be_hurt_by(side, &body, &vitals) {
                fighter.slips(by, side, &body, &vitals, false);
                continue;
            }
            landed.push(victim);
            let towards = (gap.xz().normalize_or(forward) + forward).normalize_or(forward);
            let wound = Wound { by, attack, seeds, knack, damage: blow.damage * might, towards, girth, swing: Some(swing) };
            let mut wound = wound;
            if attack == Attack::Dash {
                // Charged, it also cuts deeper.
                wound.damage *= 1.0 + charge;
                // It goes through people: what counts is the way it came.
                wound.towards = forward;
            }
            if at_back {
                wound.towards = body.forward();
            }
            let told = wound.land(victim, &mut body, &mut fighter, &mut vitals);
            news.write(told);
            healed += wound.heals(&told);
            reaped += wound.reaps(&told);
            frozen = frozen.max(fighter.wears.freezes());
            if let Some(damage) = wound.blasts(&told) {
                commands.spawn(magic::Blast::new(by, side, seeds, body.at, damage));
            }
        }
        if !landed.is_empty()
            && let Ok((_, mut body, _, mut fighter, mut vitals)) = everyone.get_mut(by)
        {
            body.freeze = blow.freeze;
            for _ in &landed {
                fighter.taps(&mut vitals, swing, attack);
            }
            fighter.struck.extend(landed);
            if at_back {
                fighter.primed = 0.0;
            }
            vitals.win_back(healed);
            vitals.heal(reaped);
            if frozen > 0.0 {
                fighter.chill = CHILL;
                if !fighter.tough {
                    fighter.held = frozen;
                }
            }
        }
    }
}

/// What charmed clothes answer to blows given and taken.
pub fn answer(mut news: MessageReader<Struck>, mut everyone: Query<(&Arms, &mut Fighter, &mut Vitals)>) {
    for hit in news.read() {
        let bramble = hit.attack.is_swing() && everyone.get(hit.victim).is_ok_and(|(arms, ..)| arms.outfit.charmed(Charm::Bramble));
        let Ok((arms, mut fighter, mut vitals)) = everyone.get_mut(hit.by) else { continue };
        if bramble && !vitals.is_down() {
            fighter.cut(Some(hit.victim), BLEEDING);
        }
        if hit.deadly && arms.outfit.charmed(Charm::Dew) {
            vitals.stamina = (vitals.stamina + DEW).min(vitals.stamina_most);
        }
    }
}

/// What boots and cloaks do to those a roll goes past.
pub fn tread(mut commands: Commands, mut everyone: Everyone, arms: Query<&Arms>, gaits: Query<&Gait>) {
    let mut rolls = Vec::new();
    for (by, body, _, fighter, vitals) in &everyone {
        if body.roll == 0.0 || body.freeze > 0.0 || vitals.is_down() {
            continue;
        }
        if fighter.wears.tears() > 0.0 {
            rolls.push((by, fighter.side, body.at, fighter.wears.tears()));
        }
        // It has only just begun.
        if body.roll == ROLL_TIME && fighter.wears.scorches() > 0.0 {
            let damage = Attack::Roots.blow().damage * fighter.wears.scorches() * arms.get(by).map_or(1.0, Arms::might);
            commands.spawn(magic::Blast::new(by, fighter.side, Seeds::default(), body.at, damage));
        }
    }
    for (by, side, at, seconds) in rolls {
        for (victim, body, _, mut fighter, vitals) in &mut everyone {
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let near = body.at.xz().distance(at.xz()) < girth + 0.6 && (body.at.y - at.y).abs() < 1.5;
            if near && fighter.side != side && !vitals.is_down() && vitals.arriving == 0.0 {
                fighter.cut(Some(by), seconds);
            }
        }
    }
}

/// Cuts that go on hurting. They may be the last ones.
pub fn bleed(time: Res<Time>, mut everyone: Everyone, mut news: MessageWriter<Struck>) {
    let dt = time.delta_secs();
    // Those whose thorns cut deeper or feed them.
    let thorned: Vec<(Entity, f32, bool)> = everyone.iter().filter(|(.., fighter, _)| fighter.knows(Skill::LongThorns) || fighter.knows(Skill::HungryBrambles)).map(|(who, .., fighter, _)| (who, fighter.gashes(), fighter.knows(Skill::HungryBrambles))).collect();
    let mut fed = Vec::new();
    for (victim, body, _, mut fighter, mut vitals) in &mut everyone {
        if fighter.bleeds <= 0.0 || vitals.is_down() || body.freeze > 0.0 || fighter.waking() || fighter.boons.shelled > 0.0 {
            continue;
        }
        fighter.bleeds -= dt;
        let by = fighter.cut_by.and_then(|by| thorned.iter().find(|(who, ..)| *who == by));
        let hurts = if fighter.side == Side::Heroes { HERO_BLEEDS } else { BLEEDS } * by.map_or(1.0, |by| by.1) * dt;
        if let Some((who, _, true)) = by {
            fed.push((*who, hurts.min(vitals.health) * HUNGRY));
        }
        vitals.health = (vitals.health - hurts).max(vitals.floor);
        vitals.calm = 0.0;
        if vitals.is_down() {
            let mut seeds = Seeds::default();
            seeds.toggle(Seed::Thorn);
            let by = fighter.cut_by.unwrap_or(victim);
            news.write(Struck { by, victim, at: body.at + Vec3::Y, towards: -body.forward(), attack: Attack::Slash, seeds, deadly: true, behind: false });
        }
    }
    for (who, health) in fed {
        if let Ok((.., mut fighter, mut vitals)) = everyone.get_mut(who)
            && !vitals.is_down()
        {
            fighter.boons.drinks(vitals.heal_counted(health), who);
        }
    }
}

/// The dead come back: heroes soon and where they set out, foes later and at home.
pub fn fall_and_return(time: Res<Time>, place: Res<Place>, mut everyone: Everyone) {
    for (_, mut body, _, mut fighter, mut vitals) in &mut everyone {
        if !vitals.is_down() {
            continue;
        }
        vitals.down += time.delta_secs();
        if vitals.down < vitals.returns_after {
            continue;
        }
        let home = vitals.returns_to;
        *body = Body::new(home.with_y(place.0.floor(home.x, home.z, home.y)));
        *fighter = Fighter { tough: fighter.tough, answers: fighter.answers, answered: fighter.answered, ..Fighter::new(fighter.side) };
        *vitals = Vitals { cut: vitals.cut, grown: vitals.grown, ..Vitals::new(vitals.health_most, home, vitals.returns_after) };
        vitals.arriving = ARRIVAL;
    }
}
