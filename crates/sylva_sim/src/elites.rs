//! Elites: an ordinary enemy grown larger, with one rule of its own, a balance bar and a better
//! reward. The hollow's elite is the stalker, which was there first.

use crate::{
    Body, Gait, Intent, Player,
    arms::{Arms, Attack, Seeds},
    fight::{Fighter, Side, Struck, Vitals},
    foe::{Brain, Foe, Mood, foe},
    magic::Blast,
    packs::{Called, Guard},
};
use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use sylva_worldgen::Dweller;

/// Compared to an ordinary one: health, power of its blows, width, and seconds until it comes back.
pub const HARDY: f32 = 3.0;
const FIERCE: u32 = 6;
/// A plated one is only hurt from behind or when open: it needs less of it.
const PLATED_HARDY: f32 = 1.8;
pub const LARGE: f32 = 1.3;
const RETURNS: f32 = 120.0;
/// Briar: how hard its burst hits, and seconds of warning.
pub const BURSTS: f32 = 25.0;
pub const FUSE: f32 = 1.2;
/// Twin: the share of its health below which it folds a double, and the share the double has.
pub const DOUBLES: f32 = 0.5;
const DOUBLE_HEALTH: f32 = 0.3;
/// Thief: sap taken by a blow.
pub const STEALS: f32 = 30.0;
/// Venom: seconds its cuts bleed.
pub const VENOM: f32 = 4.0;
/// Ember: how hard the ground hits after a burrow, and seconds of warning.
const SCORCHES: f32 = 20.0;
const SMOKES: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Rule {
    /// Thistle: bursts in thorns when it dies.
    Bursts,
    /// Boulder: hurt only from behind, or when it is open.
    Plated,
    /// Crane: folds a paper double when it is half beaten.
    Twins,
    /// Ram: charges a second time.
    Again,
    /// Bell: its blows steal sap.
    Thief,
    /// Scorpion: its blows leave a wound that bleeds.
    Venom,
    /// Lizard: the ground where it comes out catches fire a moment later.
    Scorch,
    /// Whirl: shots are swept aside unless it is about to strike.
    Gusty,
    /// Puffball: its clouds drift after their prey.
    Drifts,
    /// Shellcap: snaps back at whoever strikes its shut cap.
    Spites,
    /// Glimmer: after each blow, a light bursts where its prey stood.
    Echoes,
    /// No trick of its own: the wanted who bear a role (`reasons.rs`).
    Plain,
}

#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Elite {
    pub rule: Rule,
    /// What happens once in a life was done.
    spent: bool,
    /// The next blow is a second one.
    second: bool,
}

impl Elite {
    pub fn of(kind: Dweller) -> Option<Self> {
        let rule = match kind {
            Dweller::Thistle => Rule::Bursts,
            Dweller::Boulder => Rule::Plated,
            Dweller::Crane => Rule::Twins,
            Dweller::Ram => Rule::Again,
            Dweller::Bell => Rule::Thief,
            Dweller::Scorpion => Rule::Venom,
            Dweller::Lizard => Rule::Scorch,
            Dweller::Whirl => Rule::Gusty,
            Dweller::Puffball => Rule::Drifts,
            Dweller::Shellcap => Rule::Spites,
            Dweller::Glimmer => Rule::Echoes,
            _ => return None,
        };
        Some(Self::with(rule))
    }

    /// Any rule on any kind, but for `Again` and `Scorch`, which need a charge and a burrow.
    pub fn with(rule: Rule) -> Self {
        Self { rule, spent: false, second: false }
    }

    pub(crate) fn guards(&self, guard: &mut Guard) {
        guard.plated = self.rule == Rule::Plated;
        guard.windy = self.rule == Rule::Gusty;
    }
}

/// Larger, hardier and fiercer, once.
pub fn raise(mut new: Query<(&Elite, &mut Fighter, &mut Vitals, &mut Arms, &mut Gait), Added<Elite>>) {
    for (elite, mut fighter, mut vitals, mut arms, mut gait) in &mut new {
        fighter.tough = true;
        let hardy = if matches!(elite.rule, Rule::Plated | Rule::Spites) { PLATED_HARDY } else { HARDY };
        *vitals = Vitals::foe(vitals.returns_to(), (vitals.health_most * hardy).round(), RETURNS);
        arms.gear.power += FIERCE;
        gait.radius *= LARGE;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rules(
    mut commands: Commands,
    mut elites: Query<(Entity, &Foe, &mut Elite, &Body, &mut Intent, &Fighter, &Vitals, &Arms, Option<&Brain>)>,
    mut heroes: Query<(&mut Fighter, &mut Vitals), (With<Player>, Without<Elite>)>,
    mut struck: MessageReader<Struck>,
) {
    let mut dead = Vec::new();
    for hit in struck.read() {
        // What a shield stopped carries nothing with it.
        if hit.attack != Attack::Warded && let (Ok((.., elite, _, _, _, _, _, _)), Ok((mut fighter, mut vitals))) = (elites.get(hit.by), heroes.get_mut(hit.victim)) {
            match elite.rule {
                Rule::Thief => vitals.sap = (vitals.sap - STEALS).max(0.0),
                Rule::Venom => fighter.cut(Some(hit.by), VENOM),
                _ => {}
            }
        }
        if hit.deadly {
            dead.push(hit.victim);
        }
    }
    for (me, Foe(kind), mut elite, body, mut intent, fighter, vitals, arms, brain) in &mut elites {
        match elite.rule {
            Rule::Bursts if dead.contains(&me) => {
                commands.spawn(Blast::warned(me, Side::Foes, Seeds::default(), body.at, BURSTS * arms.might(), FUSE));
            }
            Rule::Twins => {
                if vitals.is_down() || vitals.health >= vitals.health_most {
                    elite.spent = false;
                } else if !elite.spent && vitals.health < vitals.health_most * DOUBLES && brain.is_some_and(|brain| brain.mood != Mood::Rest) {
                    elite.spent = true;
                    let at = body.at + Vec3::new(body.forward().y, 0.0, -body.forward().x) * 2.0;
                    let mut double = commands.spawn(foe(*kind, at, 4001));
                    let health = (vitals.health_most / HARDY * DOUBLE_HEALTH).round();
                    let mut brain = Brain::new(at, 4001);
                    brain.mood = Mood::Hunt;
                    double.insert((brain, Called, Vitals::foe(at, health, f32::MAX)));
                }
            }
            Rule::Again => {
                let Some(blow) = fighter.swing.filter(|attack| *attack == Attack::Butt).map(Attack::blow) else { continue };
                if fighter.since < blow.windup {
                    elite.spent = false;
                } else if !elite.spent && fighter.since > blow.windup + blow.strike + blow.recover * 0.5 {
                    elite.spent = true;
                    elite.second = !elite.second;
                    intent.attack |= elite.second;
                }
            }
            Rule::Scorch => {
                let out = fighter.swing == Some(Attack::Burrow) && fighter.striking();
                if out && !elite.spent {
                    commands.spawn(Blast::warned(me, Side::Foes, Seeds::default(), body.at, SCORCHES * arms.might(), SMOKES));
                }
                elite.spent = out;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arms::Seeds, magic::Blast, testing::*};
    use bevy_math::Vec2;

    fn elite(app: &mut bevy_app::App, who: Entity, kind: Dweller) {
        app.world_mut().entity_mut(who).insert(Elite::of(kind).unwrap());
        app.update();
    }

    fn hit(app: &mut bevy_app::App, by: Entity, victim: Entity, deadly: bool) {
        app.world_mut().write_message(Struck { by, victim, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Gust, seeds: Seeds::default(), deadly, behind: false });
        app.update();
    }

    #[test]
    fn every_ordinary_enemy_of_the_day_has_an_elite_with_its_own_rule() {
        use Dweller::*;
        let rules: Vec<Rule> = [Thistle, Boulder, Crane, Ram, Bell, Scorpion, Lizard, Whirl, Puffball, Shellcap, Glimmer].map(|kind| Elite::of(kind).unwrap().rule).into();
        assert!(rules.iter().enumerate().all(|(i, rule)| !rules[..i].contains(rule)));
        assert!(Elite::of(Elder).is_none() && Elite::of(Stalker).is_none());
    }

    #[test]
    fn an_elite_is_larger_and_hardier() {
        let (mut app, _, spawn) = arena();
        let ram = dummy(&mut app, spawn, Dweller::Ram, 8.0);
        elite(&mut app, ram, Dweller::Ram);
        assert_eq!(vitals(&app, ram).health, (crate::foe::health(Dweller::Ram) * HARDY).round());
        assert!(fighter(&app, ram).tough);
    }

    #[test]
    fn a_thistle_bursts_and_a_bell_steals() {
        let (mut app, hero, spawn) = arena();
        let thistle = dummy(&mut app, spawn, Dweller::Thistle, 8.0);
        elite(&mut app, thistle, Dweller::Thistle);
        hit(&mut app, hero, thistle, true);
        app.update();
        assert!(app.world_mut().query::<&Blast>().iter(app.world()).any(Blast::warns));

        let bell = dummy(&mut app, spawn, Dweller::Bell, 14.0);
        elite(&mut app, bell, Dweller::Bell);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 50.0;
        hit(&mut app, bell, hero, false);
        app.update();
        assert_eq!(vitals(&app, hero).sap, 50.0 - STEALS);
    }

    #[test]
    fn a_plated_boulder_is_hurt_from_behind_or_when_open() {
        let mut guard = Guard { plated: true, ..Default::default() };
        let forward = Vec2::Y;
        assert!(guard.stops(Attack::Bolt, -forward, forward, false, false));
        assert!(guard.stops(Attack::Roots, -forward, forward, false, false));
        assert!(!guard.stops(Attack::Bolt, forward, forward, false, false));
        assert!(!guard.stops(Attack::Bolt, -forward, forward, true, false));
    }

    #[test]
    fn a_whirl_sweeps_shots_aside_until_it_winds_up() {
        let mut guard = Guard { windy: true, ..Default::default() };
        assert!(guard.stops(Attack::Bolt, Vec2::Y, Vec2::Y, false, false));
        assert!(!guard.stops(Attack::Bolt, Vec2::Y, Vec2::Y, false, true));
        assert!(!guard.stops(Attack::Slash, Vec2::Y, Vec2::Y, false, false));
    }

    #[test]
    fn a_ram_charges_a_second_time() {
        let (mut app, _, spawn) = arena();
        let ram = dummy(&mut app, spawn, Dweller::Ram, 5.0);
        elite(&mut app, ram, Dweller::Ram);
        wish(&mut app, ram, |i| i.attack = true);
        let mut starts = 0;
        let mut since = f32::MAX;
        for _ in 0..600 {
            app.update();
            let fighter = fighter(&app, ram);
            if fighter.swing == Some(Attack::Butt) {
                starts += (fighter.since < since) as usize;
                since = fighter.since;
            }
        }
        assert_eq!(starts, 2);
    }
}
