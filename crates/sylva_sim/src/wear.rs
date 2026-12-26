//! Clothes. Each piece gives one thing and takes another, and anyone can wear any of them, so none
//! is simply the best. A piece is found once and stays, like a seed.
//!
//! To add a piece: a `Wear`, its line in `Wear::spot`, its rule below, its words in `words.rs` and
//! its shape in `clothes.rs` (client).

use crate::arms::Seed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Hat,
    Cloak,
    Boots,
}

/// Silk is for those who cast, leather for those who roll, bark for those who stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    SilkHat,
    LeatherHat,
    BarkHat,
    LotusHat,
    SilkCloak,
    LeatherCloak,
    BarkCloak,
    RimeCloak,
    SilkBoots,
    LeatherBoots,
    BarkBoots,
}

/// Each piece of silk, and the rime cloak, make blows hurt this much more. The bark cloak leaves this
/// share of them.
pub const THIN: f32 = 0.15;
pub const THICK: f32 = 0.75;
/// How fast stamina comes back with a silk hat, and with a bark one.
pub const FRESH: f32 = 1.5;
pub const STIFLED: f32 = 0.7;
/// Share of the stamina that heavy attacks cost with a silk cloak.
pub const EASY: f32 = 0.6;
/// Silk boots keep at least this share of walking speed while attacking.
pub const LIGHT_FOOTED: f32 = 1.0;
/// Leather hat: the first attack this soon after a roll hurts more, the others hurt less.
pub const OPENING: f32 = 1.2;
pub const OPENS: f32 = 1.5;
pub const BLUNT: f32 = 0.85;
/// Share of the stamina that a roll costs with a leather cloak, and seconds until wounds close.
pub const NIMBLE: f32 = 0.5;
pub const CLOSES: f32 = 6.0;
pub const CLOSES_LATE: f32 = 12.0;
/// How far a roll goes with leather boots, and with bark ones. Leather ones are thrown further.
pub const FAR: f32 = 1.3;
pub const SHORT: f32 = 0.75;
pub const THROWN: f32 = 2.0;
/// Walking and running speed under a bark cloak.
pub const HEAVY: f32 = 0.88;
/// All healing with a lotus hat.
pub const DRINKS_DEEP: f32 = 1.5;
/// How long the rime cloak holds whoever strikes it up close.
pub const RIME_HOLDS: f32 = 1.0;

impl Wear {
    pub const ALL: [Wear; 11] = [
        Wear::SilkHat, Wear::LeatherHat, Wear::BarkHat, Wear::LotusHat, Wear::SilkCloak, Wear::LeatherCloak, Wear::BarkCloak, Wear::RimeCloak,
        Wear::SilkBoots, Wear::LeatherBoots, Wear::BarkBoots,
    ];

    pub fn spot(self) -> Spot {
        match self {
            Wear::SilkHat | Wear::LeatherHat | Wear::BarkHat | Wear::LotusHat => Spot::Hat,
            Wear::SilkCloak | Wear::LeatherCloak | Wear::BarkCloak | Wear::RimeCloak => Spot::Cloak,
            Wear::SilkBoots | Wear::LeatherBoots | Wear::BarkBoots => Spot::Boots,
        }
    }

    /// The seed that must grow in the region for its guardian to leave this.
    pub fn grows_with(self) -> Option<Seed> {
        match self {
            Wear::LotusHat => Some(Seed::Bloom),
            Wear::RimeCloak => Some(Seed::Frost),
            _ => None,
        }
    }
}

/// What someone has found to wear, and wears. Without anything, the clothes of a traveller, which
/// neither help nor hinder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outfit {
    found: [bool; Wear::ALL.len()],
    worn: [Option<Wear>; 3],
}

impl Outfit {
    pub fn has(&self, wear: Wear) -> bool {
        self.found[wear as usize]
    }

    pub fn at(&self, spot: Spot) -> Option<Wear> {
        self.worn[spot as usize]
    }

    pub fn wears(&self, wear: Wear) -> bool {
        self.at(wear.spot()) == Some(wear)
    }

    /// Says whether it is new. It is put on at once if nothing else is worn there.
    pub fn find(&mut self, wear: Wear) -> bool {
        let new = !std::mem::replace(&mut self.found[wear as usize], true);
        if new {
            self.worn[wear.spot() as usize].get_or_insert(wear);
        }
        new
    }

    /// Puts on what was found, or takes it off.
    pub fn change(&mut self, wear: Wear) {
        if self.has(wear) {
            self.worn[wear.spot() as usize] = (!self.wears(wear)).then_some(wear);
        }
    }

    fn pick(&self, wear: Wear, worn: f32) -> f32 {
        if self.wears(wear) { worn } else { 1.0 }
    }

    /// Share of a blow that is felt.
    pub fn feels(&self) -> f32 {
        let thin = [Wear::SilkHat, Wear::SilkCloak, Wear::SilkBoots, Wear::RimeCloak].into_iter().filter(|wear| self.wears(*wear)).count();
        (1.0 + THIN * thin as f32) * self.pick(Wear::BarkCloak, THICK)
    }

    pub fn thrown(&self) -> f32 {
        if self.wears(Wear::BarkBoots) { 0.0 } else { self.pick(Wear::LeatherBoots, THROWN) }
    }

    /// How fast stamina comes back.
    pub fn breath(&self) -> f32 {
        self.pick(Wear::SilkHat, FRESH) * self.pick(Wear::BarkHat, STIFLED)
    }

    /// Share of the usual stamina that an attack costs.
    pub fn effort(&self, heavy: bool) -> f32 {
        if heavy { self.pick(Wear::SilkCloak, EASY) } else { 1.0 }
    }

    pub fn rolls_for(&self) -> f32 {
        self.pick(Wear::LeatherCloak, NIMBLE)
    }

    pub fn rolls(&self) -> f32 {
        self.pick(Wear::LeatherBoots, FAR) * self.pick(Wear::BarkBoots, SHORT)
    }

    pub fn pace(&self) -> f32 {
        self.pick(Wear::BarkCloak, HEAVY)
    }

    /// How hard an attack hits, `opening` when a roll was just made.
    pub fn hits(&self, opening: bool) -> f32 {
        self.pick(Wear::LeatherHat, if opening { OPENS } else { BLUNT })
    }

    /// Seconds of peace before wounds close by themselves, if they do.
    pub fn closes(&self) -> Option<f32> {
        (!self.wears(Wear::LotusHat)).then_some(if self.wears(Wear::LeatherCloak) { CLOSES_LATE } else { CLOSES })
    }

    pub fn drinks(&self) -> f32 {
        self.pick(Wear::LotusHat, DRINKS_DEEP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_piece_in_each_place() {
        let mut outfit = Outfit::default();
        outfit.change(Wear::SilkHat);
        assert_eq!(outfit, Outfit::default(), "not found yet");
        assert!(outfit.find(Wear::SilkHat) && outfit.find(Wear::BarkHat) && !outfit.find(Wear::BarkHat));
        assert!(outfit.wears(Wear::SilkHat), "what is found does not replace what is worn");
        outfit.change(Wear::BarkHat);
        assert!(outfit.wears(Wear::BarkHat) && !outfit.wears(Wear::SilkHat));
        outfit.change(Wear::BarkHat);
        assert_eq!(outfit.at(Spot::Hat), None);
        Wear::ALL.into_iter().enumerate().for_each(|(i, wear)| assert_eq!(wear as usize, i));
    }

    use crate::{
        Body, Intent, Place, Player, SimPlugin,
        arms::{Arms, Attack, Weapon},
        fight::{Fighter, Side, Vitals},
        foe::{Brain, foe},
    };
    use bevy_app::App;
    use bevy_ecs::prelude::Entity;
    use bevy_math::{Vec2, Vec3};
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Clearing, Dweller};

    /// A hero in these clothes, and a hollow that does not think in front of them.
    fn scene(clothes: &[Wear]) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = Clearing::new(7);
        world.lairs.clear();
        let on_ground = |p: Vec3| p.with_y(world.terrain.surface(p.x, p.z));
        let (at, home) = (on_ground(world.spawn + Vec3::Z * 3.0), on_ground(world.spawn + Vec3::Z * 1.6));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let mut arms = Arms::new(Weapon::Staff);
        clothes.iter().for_each(|wear| { arms.outfit.find(*wear); });
        let hero = app.world_mut().spawn((Player(0), arms, Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        let foe = app.world_mut().spawn(foe(Dweller::Hollow, home, 3)).remove::<Brain>().id();
        app.update();
        (app, hero, foe)
    }

    /// Health lost to one swipe, whether the spell being cast went on, and how long the hollow is held.
    fn swiped(clothes: &[Wear]) -> (f32, bool, f32) {
        let (mut app, hero, foe) = scene(clothes);
        *app.world_mut().get_mut::<Intent>(foe).unwrap() = Intent { attack: true, face: Some(Vec2::Y), ..Default::default() };
        for tick in 0..120 {
            // Holds a charge back all along, away from the hollow.
            let mut intent = app.world_mut().get_mut::<Intent>(hero).unwrap();
            (intent.heavy, intent.heavy_held, intent.look) = (tick == 1, true, Some(Vec2::Y));
            app.update();
            let lost = 100.0 - app.world().get::<Vitals>(hero).unwrap().health;
            if lost > 0.0 {
                let casts = app.world().get::<Fighter>(hero).unwrap().swing == Some(Attack::Roots);
                return (lost, casts, app.world().get::<Fighter>(foe).unwrap().held);
            }
        }
        panic!("the hollow missed");
    }

    #[test]
    fn clothes_change_what_a_blow_does() {
        let (bare, casts, held) = swiped(&[]);
        assert!(!casts && held == 0.0);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} instead of {b}");
        near(swiped(&[Wear::BarkCloak]).0, bare * THICK);
        near(swiped(&[Wear::SilkHat, Wear::SilkBoots]).0, bare * (1.0 + 2.0 * THIN));
        assert!(swiped(&[Wear::BarkHat]).1, "bark keeps the spell going");
        near(swiped(&[Wear::RimeCloak]).2, RIME_HOLDS);
    }

    #[test]
    fn wounds_never_close_under_a_lotus_hat() {
        let after = |clothes: &[Wear], seconds: usize| {
            let (mut app, hero, _) = scene(clothes);
            let mut vitals = app.world_mut().get_mut::<Vitals>(hero).unwrap();
            (vitals.health, vitals.calm) = (40.0, 0.0);
            (0..60 * seconds).for_each(|_| app.update());
            app.world().get::<Vitals>(hero).unwrap().health
        };
        assert!(after(&[], 8) > 50.0);
        assert_eq!((after(&[Wear::LotusHat], 14), after(&[Wear::LeatherCloak], 8)), (40.0, 40.0));
        assert!(after(&[Wear::LeatherCloak], 14) > 50.0);
    }

    #[test]
    fn boots_change_how_far_a_roll_goes() {
        let rolled = |clothes: &[Wear]| {
            let (mut app, hero, _) = scene(clothes);
            let from = app.world().get::<Body>(hero).unwrap().at;
            *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { roll: true, walk: Vec2::Y, ..Default::default() };
            (0..50).for_each(|_| app.update());
            app.world().get::<Body>(hero).unwrap().at.distance(from)
        };
        let usual = rolled(&[]);
        assert!(rolled(&[Wear::LeatherBoots]) > usual * 1.15 && rolled(&[Wear::BarkBoots]) < usual * 0.9);
    }
}
