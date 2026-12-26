//! Attacks, wounds, death. Every attack warns, strikes, then leaves its owner open.

use crate::{
    Body, Gait, Intent, Place, Player,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Three quick blows that follow each other.
    Sweep,
    Backhand,
    Overhead,
    /// Slow and strong. Nothing stands firm against it.
    Slam,
    /// The hollow's swipe.
    Claw,
}

/// Times in seconds, lengths in metres.
pub struct Blow {
    pub windup: f32,
    pub strike: f32,
    pub recover: f32,
    reach: f32,
    /// Half of the angle covered, in radians.
    arc: f32,
    damage: f32,
    shove: f32,
    /// Speed of the step forward while striking.
    lunge: f32,
    stamina: f32,
    freeze: f32,
}

impl Attack {
    #[rustfmt::skip]
    pub fn blow(self) -> &'static Blow {
        match self {
            Attack::Sweep => &Blow { windup: 0.16, strike: 0.12, recover: 0.28, reach: 2.2, arc: 1.25, damage: 14.0, shove: 3.5, lunge: 4.0, stamina: 10.0, freeze: 0.05 },
            Attack::Backhand => &Blow { windup: 0.13, strike: 0.12, recover: 0.28, reach: 2.2, arc: 1.25, damage: 14.0, shove: 3.5, lunge: 4.0, stamina: 10.0, freeze: 0.05 },
            Attack::Overhead => &Blow { windup: 0.22, strike: 0.10, recover: 0.38, reach: 2.4, arc: 0.7, damage: 22.0, shove: 7.0, lunge: 6.0, stamina: 12.0, freeze: 0.08 },
            Attack::Slam => &Blow { windup: 0.42, strike: 0.10, recover: 0.50, reach: 2.6, arc: 0.9, damage: 40.0, shove: 9.0, lunge: 6.0, stamina: 26.0, freeze: 0.12 },
            Attack::Claw => &Blow { windup: 0.70, strike: 0.14, recover: 0.80, reach: 2.0, arc: 1.0, damage: 18.0, shove: 7.0, lunge: 5.5, stamina: 0.0, freeze: 0.07 },
        }
    }

    pub fn is_heavy(self) -> bool {
        self == Attack::Slam
    }

    fn then(self) -> Attack {
        match self {
            Attack::Sweep => Attack::Backhand,
            Attack::Backhand => Attack::Overhead,
            _ => Attack::Sweep,
        }
    }
}

pub const FLINCH: f32 = 0.36;
/// A foe that was just made to flinch holds firm for a while, so it cannot be locked in place.
const FIRM: f32 = 1.3;
/// No second wound this soon after one, for heroes.
const MERCY: f32 = 0.6;
/// Share of a roll during which nothing touches the hero.
const DODGE: f32 = 0.65;
/// A press made this early still counts.
const EARLY: f32 = 0.25;
const TIRED: f32 = 5.0;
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
    firm: f32,
    mercy: f32,
    struck: Vec<Entity>,
    aim: f32,
    /// Next light attack of the chain, and how long it stays available.
    next: Attack,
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
            firm: 0.0,
            mercy: 0.0,
            struck: Vec::new(),
            aim: 0.0,
            next: Attack::Sweep,
            chain: 0.0,
            wants_blow: None,
            wants_roll: false,
            patience: 0.0,
        }
    }

    pub fn winding_up(&self) -> bool {
        self.swing.is_some_and(|a| self.since < a.blow().windup)
    }

    /// The weapon has come round to the front, where it can touch someone.
    fn reaches(&self) -> bool {
        self.striking() && self.swing.is_some_and(|a| self.since >= a.blow().windup + a.blow().strike * 0.4)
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

    pub fn foe(home: Vec3) -> Self {
        Self::new(72.0, home, 25.0)
    }

    pub fn is_down(&self) -> bool {
        self.health <= 0.0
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
    pub deadly: bool,
}

type Everyone<'w, 's, F = ()> =
    Query<'w, 's, (Entity, &'static mut Body, &'static mut Intent, &'static mut Fighter, &'static mut Vitals), F>;

fn angle_between(a: f32, b: f32) -> f32 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}

pub fn act(time: Res<Time>, mut everyone: Everyone) {
    let dt = time.delta_secs();
    let standing: Vec<(Side, Vec2)> =
        everyone.iter().filter(|(_, _, _, _, v)| !v.is_down()).map(|(_, b, _, f, _)| (f.side, b.at.xz())).collect();

    for (_, mut body, mut intent, mut fighter, mut vitals) in &mut everyone {
        if body.freeze > 0.0 {
            continue;
        }
        let (intent, fighter) = (&mut *intent, &mut *fighter);
        for timer in [&mut fighter.flinch, &mut fighter.firm, &mut fighter.mercy, &mut fighter.chain, &mut fighter.patience] {
            *timer = (*timer - dt).max(0.0);
        }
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
            fighter.since += dt;
        }
        // How far into the swing: a chain or a roll may start before it is quite over.
        let (mut may_chain, mut may_roll, mut waiting) = (true, true, false);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            let landed = blow.windup + blow.strike;
            may_chain = fighter.since > landed + blow.recover * 0.4;
            may_roll = fighter.since < blow.windup * 0.6 || fighter.since > landed;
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
            let attack = match (fighter.side, heavy) {
                (Side::Foes, _) => Attack::Claw,
                (_, true) => Attack::Slam,
                _ if fighter.chain > 0.0 => fighter.next,
                _ => Attack::Sweep,
            };
            let blow = attack.blow();
            vitals.spend(blow.stamina);
            fighter.swing = Some(attack);
            fighter.since = 0.0;
            fighter.struck.clear();
            fighter.wants_blow = None;
            fighter.next = attack.then();
            fighter.chain = blow.windup + blow.strike + blow.recover + 0.35;

            let wanted = intent.face.or((intent.walk.length_squared() > 0.01).then_some(intent.walk));
            fighter.aim = wanted.map_or(body.yaw, heading);
            // Without a locked enemy, turn to the closest one roughly ahead.
            if intent.face.is_none() {
                let ahead = standing
                    .iter()
                    .filter(|(side, _)| *side != fighter.side)
                    .map(|(_, at)| *at - body.at.xz())
                    .filter(|gap| gap.length() < 4.0 && angle_between(heading(*gap), fighter.aim) < 1.3)
                    .min_by(|a, b| a.length().total_cmp(&b.length()));
                if let Some(gap) = ahead {
                    fighter.aim = heading(gap);
                }
            }
        }

        body.driven = fighter.swing.map(|attack| {
            let blow = attack.blow();
            if fighter.since < blow.windup {
                // A foe follows its prey at first, then commits: that is the time to dodge.
                if fighter.side == Side::Foes
                    && fighter.since < blow.windup * 0.6
                    && let Some(face) = intent.face
                {
                    fighter.aim = heading(face);
                }
                let quick = if fighter.side == Side::Foes { 7.0 } else { 20.0 };
                body.yaw = turn_towards(body.yaw, fighter.aim, quick * dt);
                body.velocity.xz() * (-10.0 * dt).exp()
            } else if fighter.since < blow.windup + blow.strike {
                body.forward() * blow.lunge
            } else {
                body.velocity.xz() * (-14.0 * dt).exp()
            }
        });
    }
}

pub fn strike(mut everyone: Everyone, gaits: Query<&Gait>, mut news: MessageWriter<Struck>) {
    let blows: Vec<_> = everyone
        .iter()
        .filter(|(_, body, _, fighter, vitals)| fighter.reaches() && !vitals.is_down() && body.freeze <= 0.0)
        .filter_map(|(entity, body, _, fighter, _)| {
            Some((entity, fighter.side, body.at, body.yaw, body.forward(), fighter.swing?, fighter.struck.clone()))
        })
        .collect();

    for (by, side, from, yaw, forward, attack, already) in blows {
        let blow = attack.blow();
        let mut landed = Vec::new();
        for (victim, mut body, _, mut fighter, mut vitals) in &mut everyone {
            let gap = body.at - from;
            let girth = gaits.get(victim).map_or(0.3, |gait| gait.radius);
            let away = gap.xz().length();
            let ahead = away < 0.6 || angle_between(heading(gap.xz()), yaw) < blow.arc;
            let safe = vitals.arriving > 0.0 || fighter.mercy > 0.0 || body.roll > ROLL_TIME * (1.0 - DODGE);
            if fighter.side == side || vitals.is_down() || already.contains(&victim) || safe {
                continue;
            }
            if away > blow.reach + girth || gap.y.abs() > 1.7 || !ahead {
                continue;
            }
            landed.push(victim);
            vitals.health = (vitals.health - blow.damage).max(0.0);
            vitals.calm = 0.0;
            let deadly = vitals.is_down();
            let towards = (gap.xz().normalize_or(forward) + forward).normalize_or(forward);
            // Warned blows are not stopped by light ones, only by heavy ones.
            let stands_firm = fighter.side == Side::Foes && (fighter.winding_up() || fighter.firm > 0.0);
            if deadly || attack.is_heavy() || !stands_firm {
                fighter.flinch = FLINCH;
                fighter.swing = None;
                fighter.firm = FLINCH + FIRM;
                body.shove = towards * blow.shove;
            } else {
                body.shove = towards * blow.shove * 0.3;
            }
            if fighter.side == Side::Heroes {
                fighter.mercy = MERCY;
                body.roll = 0.0;
            }
            body.freeze = blow.freeze;
            let at = body.at + Vec3::Y * 1.1 - Vec3::new(towards.x, 0.0, towards.y) * girth;
            news.write(Struck { by, victim, at, towards, attack, deadly });
        }
        if !landed.is_empty()
            && let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(by)
        {
            body.freeze = blow.freeze;
            fighter.struck.extend(landed);
        }
    }
}

/// The dead come back: heroes soon and where they set out, foes later and at home.
pub fn fall_and_return(time: Res<Time>, place: Res<Place>, mut everyone: Everyone, heroes: Query<(), With<Player>>) {
    for (entity, mut body, _, mut fighter, mut vitals) in &mut everyone {
        if !vitals.is_down() {
            continue;
        }
        vitals.down += time.delta_secs();
        if vitals.down < vitals.returns_after {
            continue;
        }
        let home = vitals.returns_to;
        *body = Body::new(home.with_y(place.0.floor(home.x, home.z, home.y)));
        *fighter = Fighter::new(fighter.side);
        *vitals = if heroes.contains(entity) { Vitals::hero(home) } else { Vitals::foe(home) };
        vitals.arriving = ARRIVAL;
    }
}
