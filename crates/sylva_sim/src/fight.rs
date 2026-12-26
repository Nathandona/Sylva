//! Attacks, wounds, death. Every attack warns, strikes, then leaves its owner open.

use crate::{
    Body, Gait, Intent, Place,
    arms::{Arms, Attack, Seed, Seeds, Shape},
    magic,
    movement::{ROLL_TIME, heading, turn_towards},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Heroes,
    Foes,
}

pub const FLINCH: f32 = 0.36;
/// A foe that was just made to flinch holds firm for a while, so it cannot be locked in place.
const FIRM: f32 = 1.3;
const TOUGH_FIRM: f32 = 6.0;
/// A boulder that hits a tree is stunned for this long.
const STUNNED: f32 = 1.8;
/// No second wound this soon after one, for heroes.
const MERCY: f32 = 0.6;
/// Share of a roll during which nothing touches the hero.
const DODGE: f32 = 0.65;
/// A press made this early still counts.
const EARLY: f32 = 0.25;
const TIRED: f32 = 5.0;
const ANGER: f32 = 1.3;
const WALK: f32 = 4.2;
/// After pushing an enemy back, casts even at close range for this long.
const PUSHED: f32 = 1.1;
/// Frost slows for this long, and frozen roots hold for this long.
const CHILL: f32 = 2.2;
const HOLD: f32 = 1.5;
const CHILLED_PACE: f32 = 0.5;
/// How long it takes to come back from death.
pub const ARRIVAL: f32 = 1.6;

#[derive(Component, Debug)]
pub struct Fighter {
    pub side: Side,
    pub swing: Option<Attack>,
    /// Seconds since the current swing began.
    pub since: f32,
    /// Seconds left of a flinch.
    pub flinch: f32,
    /// Rarely flinches, is never thrown or held, and gets faster when badly hurt.
    pub tough: bool,
    firm: f32,
    mercy: f32,
    struck: Vec<Entity>,
    aim: f32,
    /// Who the attack is meant for.
    pub(crate) target: Option<Entity>,
    /// How long the attack was held back, 0 to 1.
    pub charge: f32,
    released: bool,
    /// Seconds left of being slowed, and of being held in place.
    pub chill: f32,
    pub held: f32,
    pushed: f32,
    /// Light attacks made in this chain, and how long it can go on.
    step: u8,
    chain: f32,
    wants_blow: Option<bool>,
    wants_roll: bool,
    patience: f32,
}

impl Fighter {
    pub fn new(side: Side) -> Self {
        Self {
            side,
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
            chill: 0.0,
            held: 0.0,
            pushed: 0.0,
            step: 0,
            chain: 0.0,
            wants_blow: None,
            wants_roll: false,
            patience: 0.0,
        }
    }

    pub fn tough(self, tough: bool) -> Self {
        Self { tough, ..self }
    }

    pub fn winding_up(&self) -> bool {
        self.swing.is_some_and(|a| self.since < a.blow().windup)
    }

    /// The weapon has come round to the front, where it can touch someone.
    fn reaches(&self) -> bool {
        self.striking() && self.swing.is_some_and(|a| self.since >= a.blow().windup + (a.blow().strike * 0.4).min(0.06))
    }

    pub fn is_angry(&self, vitals: &Vitals) -> bool {
        self.tough && vitals.health < vitals.health_most * 0.5
    }

    pub(crate) fn can_be_hurt_by(&self, side: Side, body: &Body, vitals: &Vitals) -> bool {
        let dodging = body.roll > ROLL_TIME * (1.0 - DODGE);
        self.side != side && !vitals.is_down() && vitals.arriving == 0.0 && self.mercy == 0.0 && !dodging
    }

    pub fn striking(&self) -> bool {
        self.swing.is_some_and(|a| (a.blow().windup..a.blow().windup + a.blow().strike).contains(&self.since))
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Vitals {
    pub health: f32,
    pub health_most: f32,
    pub stamina: f32,
    pub stamina_most: f32,
    /// Seconds since the last effort, and since the last wound.
    rested: f32,
    pub calm: f32,
    /// Seconds since death.
    pub down: f32,
    /// Seconds left of the return from death. Nothing can be done or suffered meanwhile.
    pub arriving: f32,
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
            rested: 0.0,
            calm: 100.0,
            down: 0.0,
            arriving: 0.0,
            returns_to,
            returns_after,
        }
    }

    pub fn hero(spawn: Vec3) -> Self {
        Self::new(100.0, spawn, 2.4)
    }

    pub fn foe(home: Vec3, health: f32, returns_after: f32) -> Self {
        Self::new(health, home, returns_after)
    }

    pub fn is_down(&self) -> bool {
        self.health <= 0.0
    }

    pub(crate) fn heal(&mut self, health: f32) {
        self.health = (self.health + health).min(self.health_most);
    }

    fn spend(&mut self, effort: f32) {
        self.stamina = (self.stamina - effort).max(0.0);
        self.rested = 0.0;
    }
}

/// A blow that landed. Clients show it, they never decide it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Struck {
    pub by: Entity,
    pub victim: Entity,
    pub at: Vec3,
    /// Way the blow was going.
    pub towards: Vec2,
    pub attack: Attack,
    pub seeds: Seeds,
    pub deadly: bool,
}

/// A blow about to land on someone.
pub(crate) struct Wound {
    pub by: Entity,
    pub attack: Attack,
    pub seeds: Seeds,
    pub damage: f32,
    pub towards: Vec2,
    /// Half the width of the victim.
    pub girth: f32,
}

impl Wound {
    /// Health a bloom seed gives back to the attacker.
    pub fn heals(&self) -> f32 {
        if self.seeds.has(Seed::Bloom) { self.damage * 0.25 } else { 0.0 }
    }

    pub fn land(&self, victim: Entity, body: &mut Body, fighter: &mut Fighter, vitals: &mut Vitals) -> Struck {
        let (blow, towards) = (self.attack.blow(), self.towards);
        vitals.health = (vitals.health - self.damage).max(0.0);
        vitals.calm = 0.0;
        let deadly = vitals.is_down();
        // Warned blows are not stopped by light ones, only by heavy ones.
        let stands_firm = fighter.side == Side::Foes && (fighter.winding_up() || fighter.firm > 0.0 || fighter.tough || fighter.swing == Some(Attack::Tumble));
        let breaks = blow.breaks && !(fighter.tough && fighter.firm > 0.0);
        if deadly || breaks || (blow.staggers && !stands_firm) {
            fighter.flinch = FLINCH;
            fighter.swing = None;
            fighter.firm = if fighter.tough { TOUGH_FIRM } else { FLINCH + FIRM };
            body.shove = towards * blow.shove * if fighter.tough { 0.2 } else { 1.0 };
        } else {
            body.shove = towards * blow.shove * if fighter.tough { 0.05 } else if stands_firm { 0.3 } else { 1.0 };
        }
        if self.seeds.has(Seed::Frost) {
            fighter.chill = CHILL;
            if self.attack == Attack::Roots && !fighter.tough {
                fighter.held = HOLD;
                body.shove = Vec2::ZERO;
            }
        }
        if fighter.side == Side::Heroes {
            fighter.mercy = MERCY;
            body.roll = 0.0;
        }
        body.freeze = blow.freeze;
        let at = body.at + Vec3::Y * 1.1 - Vec3::new(towards.x, 0.0, towards.y) * self.girth;
        Struck { by: self.by, victim, at, towards, attack: self.attack, seeds: self.seeds, deadly }
    }
}

pub(crate) type Everyone<'w, 's, F = ()> =
    Query<'w, 's, (Entity, &'static mut Body, &'static mut Intent, &'static mut Fighter, &'static mut Vitals), F>;

fn angle_between(a: f32, b: f32) -> f32 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

pub fn act(time: Res<Time>, mut everyone: Everyone, mut arms: Query<(&mut Arms, &Gait)>, place: Res<Place>) {
    let dt = time.delta_secs();
    let standing: Vec<(Entity, Side, Vec2)> = everyone
        .iter()
        .filter(|(_, _, _, _, vitals)| !vitals.is_down() && vitals.arriving == 0.0)
        .map(|(entity, body, _, fighter, _)| (entity, fighter.side, body.at.xz()))
        .collect();

    for (entity, mut body, mut intent, mut fighter, mut vitals) in &mut everyone {
        let Ok((mut arms, gait)) = arms.get_mut(entity) else { continue };
        if let Some(seed) = intent.plant.take() {
            if arms.found.has(seed) {
                arms.seeds.toggle(seed);
            }
        }
        if body.freeze > 0.0 {
            continue;
        }
        let (intent, fighter) = (&mut *intent, &mut *fighter);
        for timer in [&mut fighter.flinch, &mut fighter.firm, &mut fighter.mercy, &mut fighter.chain, &mut fighter.patience, &mut fighter.chill, &mut fighter.held, &mut fighter.pushed] {
            *timer = (*timer - dt).max(0.0);
        }
        // Cold slows everything, the attack included.
        body.pace = if fighter.chill > 0.0 { CHILLED_PACE } else { 1.0 };
        let slowed = dt * (0.5 + 0.5 * body.pace) * if fighter.is_angry(&vitals) { ANGER } else { 1.0 };
        vitals.rested += dt;
        vitals.calm += dt;
        vitals.arriving = (vitals.arriving - dt).max(0.0);
        if vitals.is_down() || vitals.arriving > 0.0 {
            *intent = Intent::default();
            fighter.swing = None;
            fighter.wants_blow = None;
            fighter.wants_roll = false;
            body.driven = Some(Vec2::ZERO);
            continue;
        }
        if vitals.rested > 0.5 {
            vitals.stamina = (vitals.stamina + 40.0 * dt).min(vitals.stamina_most);
        }
        // Wounds close once left in peace.
        if vitals.calm > if fighter.side == Side::Heroes { 6.0 } else { 12.0 } {
            vitals.health = (vitals.health + 7.0 * dt).min(vitals.health_most);
        }

        if intent.attack || intent.heavy {
            fighter.wants_blow = Some(intent.heavy);
            fighter.wants_roll = false;
            fighter.patience = EARLY;
        }
        if intent.roll {
            fighter.wants_roll = true;
            fighter.wants_blow = None;
            fighter.patience = EARLY;
        }
        (intent.attack, intent.heavy, intent.roll) = (false, false, false);

        if fighter.swing.is_some() {
            fighter.since += slowed;
        }
        if fighter.held > 0.0 {
            fighter.swing = None;
            body.driven = Some(Vec2::ZERO);
            continue;
        }
        // Held back at the end of the windup, the attack grows.
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            if blow.charge > 0.0 && !fighter.released && fighter.since >= blow.windup && intent.heavy_held {
                fighter.since = blow.windup - 0.0001;
                fighter.charge = (fighter.charge + dt / blow.charge).min(1.0);
                vitals.rested = 0.0;
            }
        }
        // A tree ends a boulder's roll, and leaves it dazed.
        if fighter.swing == Some(Attack::Tumble) && fighter.striking() {
            let ahead = body.at.xz() + body.forward() * 0.2;
            if place.0.solids.iter().any(|solid| solid.at.distance(ahead) < solid.radius + gait.radius) {
                fighter.swing = None;
                fighter.flinch = STUNNED;
                fighter.firm = 0.0;
                body.shove = body.forward() * -5.0;
            }
        }
        // How far into the swing: a chain or a roll may start before it is quite over.
        let (mut may_chain, mut may_roll, mut waiting) = (true, true, false);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            let landed = blow.windup + blow.strike;
            may_chain = fighter.since > landed + blow.recover * 0.4;
            may_roll = fighter.since < blow.windup * if blow.charge > 0.0 { 1.0 } else { 0.6 } || fighter.since > landed;
            waiting = true;
            if fighter.since > landed + blow.recover {
                fighter.swing = None;
                waiting = false;
            }
        }
        if fighter.flinch > 0.0 {
            body.driven = Some(Vec2::ZERO);
            continue;
        }
        // A press made during a swing waits for its turn, otherwise it is soon forgotten.
        if fighter.patience == 0.0 && !waiting {
            fighter.wants_blow = None;
            fighter.wants_roll = false;
        }

        if fighter.wants_roll && may_roll && body.can_roll() && vitals.stamina > TIRED {
            vitals.spend(20.0);
            fighter.swing = None;
            fighter.wants_roll = false;
            intent.roll = true;
        } else if let Some(heavy) = fighter.wants_blow
            && may_chain
            && body.grounded
            && body.roll == 0.0
            && vitals.stamina > TIRED
        {
            let here = body.at.xz();
            let foes = || standing.iter().filter(|(_, side, _)| *side != fighter.side).map(|(foe, _, at)| (*foe, *at - here));
            let looks = intent.face.or(intent.look).or((intent.walk.length_squared() > 0.01).then_some(intent.walk));
            let aim = looks.map_or(body.yaw, heading);
            let close = fighter.pushed == 0.0 && foes().any(|(_, gap)| gap.length() < 1.9 && angle_between(heading(gap), aim) < 1.4);
            if fighter.chain == 0.0 {
                fighter.step = 0;
            }
            let attack = arms.weapon.attack(heavy, fighter.step, close);
            let blow = attack.blow();
            // Turns to the enemy closest to where the attack is aimed.
            let (reach, half) = match blow.shape {
                Shape::Arc { reach, half } => (reach + 1.8, half),
                Shape::Shot { range, .. } => (range + 1.0, 0.4),
                Shape::Roots { long, .. } => (long, 0.4),
            };
            let target = foes()
                .map(|(foe, gap)| (foe, gap, angle_between(heading(gap), aim)))
                .filter(|(_, gap, off)| gap.length() < reach && *off < half)
                .min_by(|a, b| (a.1.length() * (1.0 + a.2 * 3.0)).total_cmp(&(b.1.length() * (1.0 + b.2 * 3.0))));
            fighter.target = target.map(|(foe, ..)| foe);
            fighter.aim = target.map_or(aim, |(_, gap, _)| heading(gap));
            vitals.spend(blow.stamina);
            fighter.swing = Some(attack);
            fighter.since = 0.0;
            fighter.charge = 0.0;
            fighter.released = false;
            fighter.struck.clear();
            fighter.wants_blow = None;
            fighter.chain = blow.windup + blow.strike + blow.recover + 0.35;
            match attack {
                Attack::Push => fighter.pushed = PUSHED,
                _ if heavy => fighter.step = 0,
                _ => fighter.step = (fighter.step + 1) % 3,
            }
        }

        body.driven = fighter.swing.map(|attack| {
            let blow = attack.blow();
            // Casting does not stop the feet.
            let wanted = intent.walk.clamp_length_max(1.0) * WALK * blow.glide * body.pace;
            let glide = |body: &Body, rate: f32| wanted + (body.velocity.xz() - wanted) * (-rate * dt).exp();
            if fighter.since < blow.windup {
                // A foe follows its prey at first, then commits: that is the time to dodge.
                // A hero aims until the last moment, and freely while charging.
                let follows = fighter.side == Side::Heroes || fighter.since < blow.windup * 0.6;
                let charging = fighter.charge > 0.0 && fighter.target.is_none();
                if follows && let Some(face) = intent.face.or(intent.look.filter(|_| charging)) {
                    fighter.aim = heading(face);
                }
                let quick = if fighter.side == Side::Foes { 7.0 } else { 20.0 };
                body.yaw = turn_towards(body.yaw, fighter.aim, quick * dt);
                glide(&body, 10.0)
            } else if fighter.since < blow.windup + blow.strike {
                if blow.glide > 0.0 { glide(&body, 10.0) } else { body.forward() * blow.lunge }
            } else {
                glide(&body, 14.0)
            }
        });
    }
}

pub fn strike(
    mut commands: Commands,
    mut everyone: Everyone,
    arms: Query<&Arms>,
    gaits: Query<&Gait>,
    mut news: MessageWriter<Struck>,
) {
    let mut blows = Vec::new();
    for (by, body, _, mut fighter, vitals) in &mut everyone {
        let Some(attack) = fighter.swing else { continue };
        if !fighter.reaches() || vitals.is_down() || body.freeze > 0.0 {
            continue;
        }
        let seeds = arms.get(by).map_or(Seeds::default(), |arms| arms.seeds);
        if let Shape::Arc { reach, half } = attack.blow().shape {
            blows.push((by, fighter.side, body.at, body.yaw, body.forward(), attack, seeds, reach, half, fighter.struck.clone()));
        } else if !fighter.released {
            magic::cast(&mut commands, by, &body, &fighter, seeds, attack);
        }
        fighter.released = true;
    }

    for (by, side, from, yaw, forward, attack, seeds, reach, half, already) in blows {
        let blow = attack.blow();
        let (mut landed, mut healed) = (Vec::new(), 0.0);
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let gap = body.at - from;
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let away = gap.xz().length();
            let ahead = away < 0.6 || angle_between(heading(gap.xz()), yaw) < half;
            if already.contains(&victim) || !fighter.can_be_hurt_by(side, &body, &vitals) {
                continue;
            }
            if away > reach + girth || gap.y.abs() > 1.7 || !ahead {
                continue;
            }
            landed.push(victim);
            let towards = (gap.xz().normalize_or(forward) + forward).normalize_or(forward);
            let wound = Wound { by, attack, seeds, damage: blow.damage, towards, girth };
            news.write(wound.land(victim, &mut body, &mut fighter, &mut vitals));
            healed += wound.heals();
        }
        if !landed.is_empty()
            && let Ok((_, mut body, _, mut fighter, mut vitals)) = everyone.get_mut(by)
        {
            body.freeze = blow.freeze;
            fighter.struck.extend(landed);
            vitals.heal(healed);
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
        *fighter = Fighter { tough: fighter.tough, ..Fighter::new(fighter.side) };
        *vitals = Vitals::new(vitals.health_most, home, vitals.returns_after);
        vitals.arriving = ARRIVAL;
    }
}
