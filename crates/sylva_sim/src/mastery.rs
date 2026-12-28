//! Mastery through feats. Each weapon has four feats that ask for skill, never for a number of
//! kills. A feat done opens a choice of one of two changes to how that weapon plays. A first
//! choice is made anywhere out of a fight; changing or taking it back is done at a great tree.
//!
//! The changes are bits on the `Fighter` (`perks`), set here each tick from what is chosen and
//! what is in hand. What a blow or a dodge gives back is done here; what changes a move is read
//! where the move is made.

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Attack, Weapon},
    elites::Elite,
    fight::{BLEEDING, Fighter, Struck, Vitals},
    foe::Foe,
    numbers::ROLL_COST,
    loot::REST_REACH,
    shield::{Guarded, Stopped},
    spell::{Dodged, OPEN, Reacted, Returned},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3Swizzles};

pub const FEATS: usize = 12;
/// Seconds without a blow after which a fight is over, and what was counted in it starts again.
const FIGHT: f32 = 6.0;
/// Seconds without a blow before a first choice can be made away from a great tree.
const OUT: f32 = 3.0;
/// Seconds what a perfect dodge sets up waits for its blow.
const PRIMED: f32 = 3.0;
/// What the changes give back.
const MENDS: f32 = 14.0;
const PARRY_MENDS: f32 = 18.0;
const SAP_BACK: f32 = 30.0;
const BACK_BREATH: f32 = 8.0;
/// How long roots hold the first they catch, and how far a parry knocks back and how fast.
const ROOTED: f32 = 1.2;
const WAVE: (f32, f32) = (3.5, 9.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Feat {
    /// Staff: send back three shots in one fight.
    Return,
    /// Staff: set off three reactions in one fight.
    React,
    /// Staff: hit three enemies with one spell or heavy attack.
    Three,
    /// Staff: fell an elite or a guardian without a wound.
    Untouched,
    /// Daggers: slip ten blows with perfect dodges.
    Slip,
    /// Daggers: strike five backs without being hit.
    Backs,
    /// Daggers: cross two enemies with one dash.
    Cross,
    /// Daggers: fell an elite or a guardian without a wound.
    Ghost,
    /// Sword: parry three times in one fight.
    Parries,
    /// Sword: fell a tough enemy with a riposte or a bash.
    Answer,
    /// Sword: stop ten blows in one fight without the guard breaking.
    Wall,
    /// Sword: parry a guardian.
    Giant,
}

impl Feat {
    pub const ALL: [Feat; FEATS] = [Feat::Return, Feat::React, Feat::Three, Feat::Untouched, Feat::Slip, Feat::Backs, Feat::Cross, Feat::Ghost, Feat::Parries, Feat::Answer, Feat::Wall, Feat::Giant];

    pub fn weapon(self) -> Weapon {
        Weapon::HELD[self as usize / 4]
    }

    /// The four of a weapon.
    pub fn of(weapon: Weapon) -> impl Iterator<Item = Feat> {
        Feat::ALL.into_iter().filter(move |feat| feat.weapon() == weapon)
    }

    /// How many times it asks.
    pub fn asks(self) -> u8 {
        match self {
            Feat::Return | Feat::React | Feat::Three | Feat::Parries => 3,
            Feat::Slip | Feat::Wall => 10,
            Feat::Backs => 5,
            Feat::Cross => 2,
            Feat::Untouched | Feat::Ghost | Feat::Answer | Feat::Giant => 1,
        }
    }
}

/// The two changes each feat opens, in the order of the feats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perk {
    Burst,
    Mend,
    SapBack,
    Breathe,
    Pierce,
    Rooted,
    Steadfast,
    Primed,
    SlipBreath,
    SlipBack,
    BackBleed,
    BackBreath,
    FreeDash,
    DashWind,
    AnyRoll,
    Harvest,
    Reparry,
    ParryWave,
    Whirl,
    Leap,
    AllSides,
    Stride,
    BashOpens,
    ParryMends,
}

impl Perk {
    pub const ALL: [Perk; FEATS * 2] = [
        Perk::Burst, Perk::Mend, Perk::SapBack, Perk::Breathe, Perk::Pierce, Perk::Rooted, Perk::Steadfast, Perk::Primed,
        Perk::SlipBreath, Perk::SlipBack, Perk::BackBleed, Perk::BackBreath, Perk::FreeDash, Perk::DashWind, Perk::AnyRoll, Perk::Harvest,
        Perk::Reparry, Perk::ParryWave, Perk::Whirl, Perk::Leap, Perk::AllSides, Perk::Stride, Perk::BashOpens, Perk::ParryMends,
    ];

    pub fn of(feat: Feat) -> [Perk; 2] {
        let first = feat as usize * 2;
        [Perk::ALL[first], Perk::ALL[first + 1]]
    }
}

/// What a hero has done and chosen.
#[derive(Component, Clone, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Mastery {
    /// One bit for each feat done.
    pub done: u16,
    /// What was chosen of each feat: 0 nothing, 1 or 2.
    pub picks: [u8; FEATS],
    /// How far each one is.
    pub counts: [u8; FEATS],
    /// Was hurt in this fight.
    hurt: bool,
    /// The swing that is being counted, and whom it has hit.
    #[serde(skip)]
    swing: (u32, Vec<Entity>),
}

impl Mastery {
    pub fn has_done(&self, feat: Feat) -> bool {
        self.done & 1 << feat as u16 != 0
    }

    pub fn pick(&self, feat: Feat) -> u8 {
        self.picks[feat as usize]
    }

    /// How far a feat is, of what it asks.
    pub fn progress(&self, feat: Feat) -> (u8, u8) {
        let asks = feat.asks();
        (if self.has_done(feat) { asks } else { self.counts[feat as usize].min(asks) }, asks)
    }

    /// The changes that act with this weapon in hand, one bit for each.
    pub fn perks(&self, weapon: Weapon) -> u32 {
        Feat::of(weapon)
            .filter(|feat| self.has_done(*feat) && self.pick(*feat) > 0)
            .fold(0, |bits, feat| bits | 1 << Perk::of(feat)[(self.pick(feat) - 1).min(1) as usize] as u32)
    }

    /// Takes a choice if it may be made: `at_tree` by a great tree, `calm` out of a fight.
    pub fn choose(&mut self, feat: Feat, pick: u8, at_tree: bool, calm: bool) -> bool {
        let may = self.has_done(feat) && pick <= 2 && (at_tree || calm && self.pick(feat) == 0);
        if may {
            self.picks[feat as usize] = pick;
        }
        may
    }

    /// Counts towards a feat, or sets how far it is. True when that does it.
    fn reach(&mut self, feat: Feat, count: u8) -> bool {
        self.counts[feat as usize] = count;
        let done = count >= feat.asks() && !self.has_done(feat);
        if done {
            self.done |= 1 << feat as u16;
        }
        done
    }

    /// The fight is over: what is counted in one starts again.
    fn rest(&mut self) {
        for feat in [Feat::Return, Feat::React, Feat::Parries, Feat::Wall] {
            self.counts[feat as usize] = 0;
        }
        self.hurt = false;
    }
}

/// A feat was just done.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Earned {
    pub by: Entity,
    pub feat: Feat,
}

impl Fighter {
    pub fn has(&self, perk: Perk) -> bool {
        self.perks & 1 << perk as u32 != 0
    }
}

/// Takes choices, and puts on each hero what acts with the weapon in hand.
pub fn equip(
    mut commands: Commands,
    place: Res<Place>,
    mut heroes: Query<(Entity, &Body, &Arms, &mut Intent, &mut Fighter, Option<&mut Mastery>), With<Player>>,
) {
    for (who, body, arms, mut intent, mut fighter, mastery) in &mut heroes {
        let Some(mut mastery) = mastery else {
            commands.entity(who).insert(Mastery::default());
            continue;
        };
        if let Some((feat, pick)) = intent.choose.take()
            && let Some(feat) = Feat::ALL.get(feat as usize)
        {
            let at_tree = body.at.distance(place.0.around(body.at).rest) < REST_REACH;
            mastery.choose(*feat, pick, at_tree, body.quiet > OUT);
        }
        if body.quiet > FIGHT {
            mastery.rest();
        }
        let perks = mastery.perks(arms.weapon());
        if fighter.perks != perks {
            fighter.perks = perks;
        }
    }
}

/// Counts what each hero does towards their feats, and gives what their changes give back.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn count(
    mut heroes: Query<(Entity, &Arms, &mut Mastery), With<Player>>,
    mut bodies: Query<(&mut Body, &mut Fighter, &mut Vitals, Option<&Foe>, Has<Elite>)>,
    mut struck: MessageReader<Struck>,
    mut dodged: MessageReader<Dodged>,
    mut returned: MessageReader<Returned>,
    mut reacted: MessageReader<Reacted>,
    mut guarded: MessageReader<Guarded>,
    mut earned: MessageWriter<Earned>,
) {
    let struck: Vec<Struck> = struck.read().copied().collect();
    let dodged: Vec<Entity> = dodged.read().map(|dodge| dodge.by).collect();
    let returned: Vec<Entity> = returned.read().map(|back| back.by).collect();
    let reacted: Vec<Entity> = reacted.read().map(|reaction| reaction.by).collect();
    let guarded: Vec<Guarded> = guarded.read().copied().collect();
    for (who, arms, mut mastery) in &mut heroes {
        let weapon = arms.weapon();
        let mut done = Vec::new();
        let mut count = |mastery: &mut Mastery, feat: Feat, to: Option<u8>| {
            // A feat is of the weapon it is done with.
            let to = to.unwrap_or_else(|| mastery.counts[feat as usize].saturating_add(1));
            if feat.weapon() == weapon && mastery.reach(feat, to) {
                done.push(feat);
            }
        };
        for _ in returned.iter().filter(|by| **by == who) {
            count(&mut mastery, Feat::Return, None);
            if let Ok((_, fighter, mut vitals, ..)) = bodies.get_mut(who)
                && fighter.has(Perk::Mend)
            {
                vitals.win_back(MENDS);
            }
        }
        for _ in reacted.iter().filter(|by| **by == who) {
            count(&mut mastery, Feat::React, None);
            if let Ok((_, fighter, mut vitals, ..)) = bodies.get_mut(who) {
                if fighter.has(Perk::SapBack) {
                    vitals.draw(SAP_BACK);
                }
                if fighter.has(Perk::Breathe) {
                    vitals.stamina = vitals.stamina_most;
                }
            }
        }
        for _ in dodged.iter().filter(|by| **by == who) {
            count(&mut mastery, Feat::Slip, None);
            if let Ok((_, mut fighter, mut vitals, ..)) = bodies.get_mut(who) {
                if fighter.has(Perk::SlipBreath) {
                    vitals.stamina = (vitals.stamina + ROLL_COST).min(vitals.stamina_most);
                }
                if fighter.has(Perk::Primed) || fighter.has(Perk::SlipBack) {
                    fighter.primed = PRIMED;
                }
            }
        }
        for stop in guarded.iter().filter(|stop| stop.by == who) {
            if stop.how == Stopped::Broke {
                mastery.counts[Feat::Wall as usize] = 0;
                continue;
            }
            count(&mut mastery, Feat::Wall, None);
            if stop.how != Stopped::Parry {
                continue;
            }
            count(&mut mastery, Feat::Parries, None);
            if bodies.get(stop.whom).is_ok_and(|(.., foe, _)| foe.is_some_and(|foe| foe.0.guards())) {
                count(&mut mastery, Feat::Giant, None);
            }
            let Ok((body, fighter, mut vitals, ..)) = bodies.get_mut(who) else { continue };
            if fighter.has(Perk::ParryMends) {
                vitals.win_back(PARRY_MENDS);
            }
            if fighter.has(Perk::ParryWave) {
                let (from, side) = (body.at, fighter.side);
                for (mut body, mut other, vitals, ..) in &mut bodies {
                    let gap = (body.at - from).xz();
                    if other.side != side && !vitals.is_down() && !other.tough && gap.length() < WAVE.0 {
                        body.shove = gap.normalize_or(Vec2::Y) * WAVE.1;
                        (other.swing, other.flinch) = (None, other.flinch.max(0.3));
                    }
                }
            }
        }
        for blow in &struck {
            if blow.victim == who {
                if blow.attack != Attack::Warded {
                    mastery.hurt = true;
                    mastery.counts[Feat::Backs as usize] = 0;
                }
                continue;
            }
            if blow.by != who {
                continue;
            }
            let Ok((_, fighter, ..)) = bodies.get(who) else { continue };
            let (swings, perks) = (fighter.swings, fighter.perks);
            let has = |perk: Perk| perks & 1 << perk as u32 != 0;
            if mastery.swing.0 != swings {
                mastery.swing = (swings, Vec::new());
            }
            let first = mastery.swing.1.is_empty();
            if !mastery.swing.1.contains(&blow.victim) {
                mastery.swing.1.push(blow.victim);
            }
            let reached = mastery.swing.1.len() as u8;
            if blow.attack.is_heavy() || matches!(blow.attack, Attack::Spell | Attack::Hex) {
                count(&mut mastery, Feat::Three, Some(reached));
            }
            if blow.attack == Attack::Dash {
                count(&mut mastery, Feat::Cross, Some(reached));
            }
            if blow.behind {
                count(&mut mastery, Feat::Backs, None);
            }
            let Ok((_, mut victim, _, foe, elite)) = bodies.get_mut(blow.victim) else { continue };
            let strong = elite || victim.tough || foe.is_some_and(|foe| foe.0.guards());
            if blow.deadly {
                if strong && !mastery.hurt {
                    count(&mut mastery, Feat::Untouched, None);
                    count(&mut mastery, Feat::Ghost, None);
                }
                if strong && matches!(blow.attack, Attack::Riposte | Attack::Bash) {
                    count(&mut mastery, Feat::Answer, None);
                }
            }
            if has(Perk::Rooted) && blow.attack == Attack::Roots && first && !victim.tough {
                victim.held = victim.held.max(ROOTED);
            }
            if has(Perk::BashOpens) && blow.attack == Attack::Bash {
                victim.marks.open = OPEN;
            }
            if has(Perk::BackBleed) && blow.behind {
                victim.cut(Some(who), BLEEDING);
            }
            let Ok((_, _, mut vitals, ..)) = bodies.get_mut(who) else { continue };
            let mut breath = 0.0;
            if has(Perk::BackBreath) && blow.behind {
                breath += BACK_BREATH;
            }
            // Once for the dash, whoever it crosses.
            if has(Perk::FreeDash) && blow.attack == Attack::Dash && first {
                breath += Attack::Dash.blow().stamina;
            }
            if has(Perk::Harvest) && blow.deadly {
                breath = vitals.stamina_most;
            }
            vitals.stamina = (vitals.stamina + breath).min(vitals.stamina_most);
        }
        for feat in done {
            earned.write(Earned { by: who, feat });
        }
    }
}

#[cfg(test)]
#[path = "mastery_tests.rs"]
mod tests;
