//! The shield of the knight. Held up it stops what comes from the front, for stamina. Raised at
//! the last moment it is a parry, which costs nothing and throws the attacker off balance. Letting
//! go after either strikes back. What cannot be stopped is told by `forest::blockable`.
//!
//! The key is read in `fight::act`, blows meet the shield in `fight::Wound::land`, and what a stop
//! does to the one who struck is here.

use crate::skills::Skill;
use crate::{
    Body,
    arms::{Arms, Attack},
    fight::{Everyone, FLINCH, Side, Struck, Vitals},
    forest::blockable,
    spell::{self, OPEN},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};

/// A blow that lands this soon after the shield went up is parried.
pub const PARRY: f32 = 0.2;
/// How much longer that moment lasts with the knack of spring.
pub const SPRING: f32 = 1.5;
/// The shield must have been down this long for the next raise to parry: no parrying by
/// tapping as fast as one can.
pub const FRESH: f32 = 0.45;
/// A tap keeps it up this long.
pub const LEAST: f32 = 0.25;
/// How long after a stop letting go still strikes back.
pub const EARNED: f32 = 1.2;
/// Share of walking speed left behind a raised shield, and of the stamina that comes back.
pub const WALKS: f32 = 0.4;
pub const BREATHES: f32 = 0.4;
/// A blow is in front if the way it goes and the way the hero looks are this much against each
/// other (the dot product of the two is under it).
const COVERS: f32 = -0.25;
/// Stamina a block costs: this much, and more for each point of the blow's plain damage.
pub const COSTS: (f32, f32) = (4.0, 0.65);
/// Share of a blow felt when there was not the stamina to stop it, and how much longer than a
/// flinch the hero reels.
pub const BROKEN: f32 = 0.5;
const REELS: f32 = 1.6;
/// What a stop gives: sap, and for a parry how much of the balance bar it fills.
pub const BLOCK_SAP: f32 = 5.0;
pub const PARRY_SAP: f32 = 20.0;
pub const PARRY_BALANCE: f32 = 55.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stopped {
    Block,
    Parry,
    /// Too tired to hold it: the guard fell.
    Broke,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shield {
    pub up: bool,
    /// Seconds it has been up.
    pub since: f32,
    /// Seconds since it came down.
    rest: f32,
    /// This raise may parry.
    fresh: bool,
    /// What letting go strikes back with, who was stopped, and for how long still.
    pub earned: Option<(Attack, Entity, f32)>,
    /// A press that waits for its turn.
    pub(crate) wanted: f32,
    /// What was stopped this tick.
    #[serde(skip)]
    stopped: Vec<(Entity, Attack, Stopped)>,
    /// The knack of spring on the sword, and the share a light shield takes off a block.
    pub(crate) spring: bool,
    pub(crate) light: f32,
    /// What mastery changes: every raise can parry, and the guard covers all sides.
    pub(crate) quick: bool,
    pub(crate) all: bool,
    /// Seconds left of the lotus on it: it covers all sides, and what it stops heals.
    pub ward: f32,
}

impl Shield {
    /// See `Fighter::only_shown`.
    pub(crate) fn forget(&mut self) {
        self.rest = 0.0;
    }

    pub(crate) fn pass(&mut self, dt: f32) {
        self.wanted = (self.wanted - dt).max(0.0);
        self.ward = (self.ward - dt).max(0.0);
        if self.up {
            self.since += dt;
        } else {
            self.rest += dt;
        }
        if let Some((.., left)) = &mut self.earned {
            *left -= dt;
            if *left <= 0.0 {
                self.earned = None;
            }
        }
    }

    pub(crate) fn raise(&mut self, fresh: bool) {
        self.fresh = fresh || self.quick || self.rest >= FRESH;
        (self.up, self.since, self.wanted, self.earned) = (true, 0.0, 0.0, None);
    }

    pub(crate) fn lower(&mut self) {
        if self.up {
            (self.up, self.rest) = (false, 0.0);
        }
    }

    /// Never raised yet: the first one can parry.
    pub(crate) fn rested() -> Self {
        Self { rest: FRESH, ..Self::default() }
    }

    /// Whether what lands now is parried, with a window `wider` than the usual.
    pub fn parries(&self, wider: f32) -> bool {
        self.up && self.fresh && self.since <= PARRY * wider
    }
}

/// Whether a blow that goes `towards` a hero comes from in front of them.
pub fn covers(body: &Body, towards: Vec2) -> bool {
    body.forward().dot(towards) < COVERS
}

/// What a blow meets.
pub(crate) enum Meets {
    /// Nothing: it lands as usual.
    Nothing,
    /// The guard breaks: only this share of it is felt.
    Breaks(f32),
    /// The shield stops it whole.
    Stops,
}

/// What the shield of `body` does about a blow of `by`.
pub(crate) fn meet(shield: &mut Shield, body: &mut Body, vitals: &mut Vitals, by: Entity, attack: Attack, towards: Vec2) -> Meets {
    if !shield.up || !blockable(attack) || !(covers(body, towards) || shield.ward > 0.0 || shield.all) {
        return Meets::Nothing;
    }
    let parried = shield.parries(if shield.spring { SPRING } else { 1.0 });
    let how = if parried {
        vitals.draw(PARRY_SAP);
        shield.earned = Some((Attack::Riposte, by, EARNED));
        Stopped::Parry
    } else {
        let cost = (COSTS.0 + COSTS.1 * attack.blow().damage) * (1.0 - shield.light);
        if vitals.stamina < cost {
            vitals.spend(cost);
            shield.lower();
            shield.earned = None;
            shield.stopped.push((by, attack, Stopped::Broke));
            return Meets::Breaks(BROKEN);
        }
        vitals.spend(cost);
        vitals.draw(BLOCK_SAP);
        // A parry that was earned is not traded for a bash.
        if !matches!(shield.earned, Some((Attack::Riposte, ..))) {
            shield.earned = Some((Attack::Bash, by, EARNED));
        }
        Stopped::Block
    };
    vitals.calm = 0.0;
    let blow = attack.blow();
    body.freeze = blow.freeze;
    body.shove = towards * blow.shove * if parried { 0.0 } else { 0.25 };
    shield.stopped.push((by, attack, how));
    Meets::Stops
}

/// How long a hero reels when their guard is broken.
pub(crate) fn reeling() -> f32 {
    FLINCH * REELS
}

/// What is told of a stopped blow, instead of a wound: nothing that a wound sets off follows.
pub(crate) fn warded(by: Entity, victim: Entity, body: &Body, towards: Vec2) -> Struck {
    let ahead = body.forward() * 0.5;
    let at = body.at + Vec3::new(ahead.x, 1.0, ahead.y);
    Struck { by, victim, at, towards, attack: Attack::Warded, seeds: Default::default(), deadly: false, behind: false }
}

/// A blow met a shield.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Guarded {
    pub by: Entity,
    /// Who struck.
    pub whom: Entity,
    pub at: Vec3,
    pub attack: Attack,
    pub how: Stopped,
}

/// What a stop does to the one who struck: a parry leaves them open, and reeling unless they are
/// tough. Their balance takes it in `balance::weigh`.
pub fn answer(mut everyone: Everyone, arms: Query<&Arms>, mut told: MessageWriter<Guarded>, mut news: MessageWriter<Struck>) {
    let mut stops = Vec::new();
    for (who, body, _, mut fighter, _) in &mut everyone {
        let at = body.at + Vec3::Y;
        for (whom, attack, how) in std::mem::take(&mut fighter.shield.stopped) {
            stops.push(Guarded { by: who, whom, at, attack, how });
        }
    }
    for stop in stops {
        told.write(stop);
        if stop.how == Stopped::Parry
            && let Ok((.., mut fighter, _)) = everyone.get_mut(stop.by)
        {
            fighter.boons.zero = true;
        }
        if stop.how != Stopped::Broke
            && let Ok(arms) = arms.get(stop.by)
        {
            let (warded, drowses) = everyone.get(stop.by).map_or((false, false), |(_, _, _, fighter, _)| (fighter.shield.ward > 0.0, fighter.knows(Skill::DrowsyPollen)));
            if warded {
                crate::newspells::mend(&mut everyone, stop.by, stop.by, spell::WARD_HEALS);
                if drowses && let Ok((_, _, _, mut fighter, _)) = everyone.get_mut(stop.whom) {
                    fighter.marks.drowsy = crate::newspells::DROWSY;
                }
            }
            // A shot leaves its owner out of reach.
            if !spell::is_shot(stop.attack) {
                spell::warded_off(&stop, arms.seeds, arms.might(), &mut everyone, &mut news);
            }
        }
        let Ok((_, _, _, mut fighter, vitals)) = everyone.get_mut(stop.whom) else { continue };
        if fighter.side != Side::Foes || vitals.is_down() || stop.how != Stopped::Parry || spell::is_shot(stop.attack) {
            continue;
        }
        fighter.marks.open = OPEN;
        if !fighter.tough {
            fighter.swing = None;
            fighter.flinch = OPEN;
        }
    }
}

#[cfg(test)]
#[path = "shield_tests.rs"]
mod tests;
