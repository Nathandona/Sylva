//! How some enemies take spells. At most one answer for each kind, said once in words by the client.

use sylva_worldgen::Dweller;

/// Fire hurts paper this much more.
pub const BURNS_MORE: f32 = 1.5;
/// Ice holds a ram this much shorter, and a lizard this much longer.
pub const THAWS: f32 = 0.5;
pub const STAYS: f32 = 1.6;
/// How far beyond its own middle a whirlwind is scattered by a bell, in metres.
pub const RINGS_AWAY: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Answer {
    #[default]
    None,
    /// Crane: paper, fire hurts it more.
    Tinder,
    /// Thistle: brambles do not catch it, it is one.
    Briar,
    /// Boulder: too heavy for a whirlwind to pull.
    Heavy,
    /// Ram: breaks out of ice early.
    Hothead,
    /// Lizard: cold blood, ice holds it longer.
    Cold,
    /// Whirl: fire feeds its brazier.
    Fed,
    /// Bell: its ringing blows whirlwinds away.
    Bell,
}

pub fn of(kind: Dweller) -> Answer {
    match kind {
        Dweller::Crane | Dweller::Glimmer => Answer::Tinder,
        Dweller::Thistle => Answer::Briar,
        Dweller::Boulder => Answer::Heavy,
        Dweller::Ram => Answer::Hothead,
        Dweller::Lizard | Dweller::Shellcap => Answer::Cold,
        Dweller::Whirl => Answer::Fed,
        Dweller::Bell => Answer::Bell,
        _ => Answer::None,
    }
}

impl Answer {
    /// How long ice holds, compared to the usual.
    pub fn ice(self) -> f32 {
        match self {
            Answer::Hothead => THAWS,
            Answer::Cold => STAYS,
            _ => 1.0,
        }
    }

    /// How much fire hurts, compared to the usual. Below 0 it feeds.
    pub fn fire(self) -> f32 {
        match self {
            Answer::Tinder => BURNS_MORE,
            Answer::Fed => -1.0,
            _ => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arms::Seed, spell::{Field, Kind}, testing::*};
    use bevy_ecs::prelude::*;

    fn cast(app: &mut bevy_app::App, hero: Entity, seed: Seed) {
        let mut arms = app.world_mut().get_mut::<crate::arms::Arms>(hero).unwrap();
        arms.gear.slots = 3;
        arms.found.toggle(seed);
        arms.plant(seed);
        app.world_mut().get_mut::<crate::fight::Vitals>(hero).unwrap().sap = 100.0;
        wish(app, hero, |i| i.cast = Some(0));
    }

    #[test]
    fn fire_feeds_a_whirl_and_bites_a_crane() {
        assert_eq!(of(Dweller::Whirl).fire(), -1.0);
        assert!(of(Dweller::Crane).fire() > 1.0);
        let (mut app, hero, spawn) = arena();
        let whirl = dummy(&mut app, spawn, Dweller::Whirl, 7.0);
        app.world_mut().get_mut::<crate::fight::Vitals>(whirl).unwrap().health = 10.0;
        cast(&mut app, hero, Seed::Ember);
        run(&mut app, 120);
        assert!(vitals(&app, whirl).health > 10.0);
        assert!(fighter(&app, whirl).answered > 0);
    }

    #[test]
    fn a_ram_thaws_early() {
        let (mut app, hero, spawn) = arena();
        let ram = dummy(&mut app, spawn, Dweller::Ram, 7.0);
        cast(&mut app, hero, Seed::Frost);
        run(&mut app, 90);
        assert!(fighter(&app, ram).answered > 0);
        assert!(fighter(&app, ram).held < crate::spell::FROZEN * THAWS);
    }

    #[test]
    fn a_bell_rings_a_whirlwind_away() {
        let (mut app, hero, spawn) = arena();
        dummy(&mut app, spawn, Dweller::Bell, 8.0);
        cast(&mut app, hero, Seed::Gale);
        run(&mut app, 60);
        assert!(!app.world_mut().query::<&Field>().iter(app.world()).any(|field| field.kind == Kind::Whirlwind));
    }
}
