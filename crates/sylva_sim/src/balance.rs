//! Balance: the bar of guardians, stalkers and elites. Hard blows, reactions, perfect dodges and
//! shots sent back fill it, and it empties when they are left in peace. Full, they fall to their
//! knees: the moment to strike. Shield bearers have one too, which breaks their shield.

use crate::{
    Body,
    arms::Attack,
    fight::{Fighter, Side, Struck, Vitals},
    shield::{self, Guarded, Stopped},
    spell::{Dodged, Reacted, Returned},
};
use bevy_ecs::prelude::*;
use bevy_math::Vec2;
use bevy_time::Time;

pub const FULL: f32 = 100.0;
/// What fills it: a heavy blow, a light one or a spell, a reaction, a perfect dodge of its blow and
/// its own shot sent back.
pub const HEAVY: f32 = 25.0;
pub const LIGHT: f32 = 4.0;
/// The third cut of the knight weighs more than a light blow.
pub const CLEAVE: f32 = 15.0;
pub const REACTION: f32 = 35.0;
pub const DODGE: f32 = 30.0;
pub const RETURN: f32 = 30.0;
/// Seconds without any until it starts to empty, and how fast it does, per second.
pub const QUIET: f32 = 2.0;
pub const DRAINS: f32 = 20.0;
/// Seconds on its knees, and how much more everything hurts meanwhile.
pub const FALLEN: f32 = 3.0;
pub const HURTS: f32 = 1.4;
/// Seconds after getting up in which nothing fills the bar.
pub const FIRM: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Balance {
    pub fill: f32,
    /// Seconds left on its knees.
    pub down: f32,
    /// Seconds left in which it holds firm.
    pub firm: f32,
    quiet: f32,
}

impl Balance {
    /// See `Fighter::only_shown`.
    pub(crate) fn forget(&mut self) {
        (self.quiet, self.firm) = (0.0, 0.0);
    }

    pub fn add(&mut self, much: f32) {
        if self.down <= 0.0 && self.firm <= 0.0 {
            self.fill = (self.fill + much).min(FULL);
            self.quiet = 0.0;
        }
    }

    /// How much more a blow hurts right now.
    pub fn hurts(&self) -> f32 {
        if self.down > 0.0 { HURTS } else { 1.0 }
    }
}

/// What this blow of a hero is worth.
fn worth(attack: Attack) -> f32 {
    match attack {
        Attack::Roots | Attack::Dash | Attack::Riposte | Attack::Bash => HEAVY,
        Attack::Cleave => CLEAVE,
        Attack::Bolt | Attack::SecondBolt | Attack::GreatBolt | Attack::Push | Attack::Slash | Attack::BackSlash | Attack::CrossCut | Attack::Cut | Attack::BackCut | Attack::Spell => LIGHT,
        _ => 0.0,
    }
}

/// Fills the bars with what happened this tick, then topples those whose bar is full.
pub fn weigh(
    fights: Query<&crate::group::Fight>,
    time: Res<Time>,
    mut everyone: Query<(&mut Fighter, &mut Body, &Vitals)>,
    mut struck: MessageReader<Struck>,
    mut reacted: MessageReader<Reacted>,
    mut dodged: MessageReader<Dodged>,
    mut returned: MessageReader<Returned>,
    mut guarded: MessageReader<Guarded>,
) {
    let dt = time.delta_secs();
    let mut gains: Vec<(Entity, f32)> = Vec::new();
    gains.extend(struck.read().map(|hit| (hit.victim, worth(hit.attack))));
    gains.extend(reacted.read().filter_map(|told| Some((told.victim?, REACTION))));
    gains.extend(dodged.read().map(|told| (told.whom, DODGE)));
    gains.extend(returned.read().map(|told| (told.whom, RETURN)));
    gains.extend(guarded.read().filter(|told| told.how == Stopped::Parry).map(|told| (told.whom, shield::PARRY_BALANCE)));
    for (who, much) in gains {
        if let Ok((mut fighter, ..)) = everyone.get_mut(who)
            && fighter.side == Side::Foes
            && (fighter.tough || fighter.guard.shield)
            // Nothing reaches a guardian that is changing, and nothing may cut the change short.
            && !fighter.waking()
            && much > 0.0
        {
            fighter.balance.add(much / fights.get(who).map_or(1.0, |fight| fight.bar()));
        }
    }
    for (mut fighter, mut body, vitals) in &mut everyone {
        if fighter.side != Side::Foes || body.freeze > 0.0 {
            continue;
        }
        let fighter = &mut *fighter;
        let balance = &mut fighter.balance;
        if vitals.is_down() {
            *balance = Balance::default();
            continue;
        }
        balance.firm = (balance.firm - dt).max(0.0);
        balance.quiet += dt;
        if balance.down > 0.0 {
            balance.down -= dt;
            if balance.down <= 0.0 {
                *balance = Balance { firm: FIRM, ..Balance::default() };
                continue;
            }
        } else if balance.fill >= FULL {
            balance.down = FALLEN;
            fighter.swing = None;
            body.shove = Vec2::ZERO;
        } else if balance.quiet > QUIET {
            balance.fill = (balance.fill - DRAINS * dt).max(0.0);
        }
        if balance.down > 0.0 {
            // On its knees it can do nothing, and no blow of its own goes on.
            fighter.flinch = balance.down;
            fighter.swing = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{testing::*, arms::Seeds, spell::Dodged};
    use sylva_worldgen::Dweller;

    fn strike(app: &mut bevy_app::App, by: Entity, victim: Entity, attack: Attack) {
        app.world_mut().write_message(Struck { by, victim, at: Default::default(), towards: Vec2::Y, attack, seeds: Seeds::default(), deadly: false, behind: false });
        app.update();
    }

    #[test]
    fn heavy_blows_and_dodges_bring_the_tough_to_their_knees() {
        let (mut app, hero, spawn) = arena();
        let stalker = dummy(&mut app, spawn, Dweller::Stalker, 12.0);
        let hollow = dummy(&mut app, spawn, Dweller::Hollow, 20.0);
        for _ in 0..3 {
            strike(&mut app, hero, stalker, Attack::Roots);
            strike(&mut app, hero, hollow, Attack::Roots);
        }
        assert_eq!(fighter(&app, stalker).balance.down, 0.0);
        assert_eq!(fighter(&app, hollow).balance.fill, 0.0, "only the tough have a bar");
        app.world_mut().write_message(Dodged { by: hero, at: Default::default(), whom: stalker });
        app.update();
        assert!(fighter(&app, stalker).balance.down > FALLEN - 0.1);
        assert_eq!(fighter(&app, stalker).balance.hurts(), HURTS);
        run(&mut app, (FALLEN * 60.0) as usize + 5);
        let after = fighter(&app, stalker).balance;
        assert!(after.down == 0.0 && after.fill == 0.0 && after.firm > 0.0, "{after:?}");
        strike(&mut app, hero, stalker, Attack::Roots);
        assert_eq!(fighter(&app, stalker).balance.fill, 0.0, "it holds firm");
    }

    #[test]
    fn a_bar_left_alone_empties() {
        let (mut app, hero, spawn) = arena();
        let stalker = dummy(&mut app, spawn, Dweller::Stalker, 12.0);
        strike(&mut app, hero, stalker, Attack::Roots);
        run(&mut app, 100);
        assert_eq!(fighter(&app, stalker).balance.fill, HEAVY);
        run(&mut app, 180);
        assert_eq!(fighter(&app, stalker).balance.fill, 0.0);
    }

    #[test]
    fn a_fallen_guardian_changes_only_once_it_is_up() {
        let (mut app, _, spawn) = arena();
        let elder = facing(&mut app, spawn, Dweller::Elder, 8.0);
        run(&mut app, 30);
        {
            let mut fighter = app.world_mut().get_mut::<Fighter>(elder).unwrap();
            fighter.swing = None;
            fighter.balance.add(FULL);
        }
        run(&mut app, 2);
        let mut vitals = app.world_mut().get_mut::<Vitals>(elder).unwrap();
        (vitals.health, vitals.calm) = (vitals.health_most * 0.4, 0.0);
        run(&mut app, 30);
        assert!(!fighter(&app, elder).waking());
        run(&mut app, (FALLEN * 60.0) as usize);
        assert!(fighter(&app, elder).waking());
    }

    #[test]
    fn a_fallen_one_takes_more_and_does_not_act() {
        let (mut app, hero, spawn) = arena();
        let stalker = facing(&mut app, spawn, Dweller::Stalker, 2.0);
        app.world_mut().get_mut::<Fighter>(stalker).unwrap().balance.add(FULL);
        run(&mut app, 2);
        let full = vitals(&app, stalker).health;
        wish(&mut app, hero, |i| i.attack = true);
        run(&mut app, 60);
        let lost = full - vitals(&app, stalker).health;
        assert!((lost - 7.0 * HURTS).abs() < 0.1 || lost > 7.0, "{lost}");
        assert_eq!(vitals(&app, hero).health, vitals(&app, hero).health_most);
        assert!(fighter(&app, stalker).swing.is_none());
    }
}
