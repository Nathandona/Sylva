//! Clothes. Each piece gives one thing and takes another, and anyone can wear any of them, so none
//! is simply the best. Each piece that is
//! found is a thing of its own: worn, kept in the bag beside the weapons, or put down for others.
//!
//! To add a piece: a `Wear`, its line in `Wear::spot`, its rule below, its words in `words.rs` and
//! its shape in `clothes.rs` (client).

use crate::{
    arms::Seed,
    named::{LAMP_SHOWS, LILY_ROLL, SHELL_LASTS, SHELL_ROLLS},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Spot {
    Hat,
    Cloak,
    Boots,
}

impl Spot {
    pub const ALL: [Spot; 3] = [Spot::Hat, Spot::Cloak, Spot::Boots];
}

/// Silk is for those who cast, leather for those who roll, bark for those who stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Wear {
    SilkHat,
    LeatherHat,
    BarkHat,
    LotusHat,
    CraneHat,
    SilkCloak,
    LeatherCloak,
    BarkCloak,
    RimeCloak,
    CinderCloak,
    SilkBoots,
    LeatherBoots,
    BarkBoots,
    BriarBoots,
    /// The named ones, which only great places give (`named.rs`).
    LilyBoots,
    EggshellCloak,
    LampHat,
}

/// Each piece of silk, the rime cloak and briar boots make blows hurt this much more.
pub const THIN: f32 = 0.15;
/// How fast stamina comes back with a bark hat.
pub const STIFLED: f32 = 0.7;
/// Leather hat: the first attack this soon after a roll hurts more, the others hurt less.
pub const OPENING: f32 = 1.2;
pub const BLUNT: f32 = 0.85;
/// How much longer a drink takes under a leather cloak, and the flasks a lotus hat leaves no room for.
pub const SLOW_SIP: f32 = 1.5;
pub const FEWER: u8 = 1;
/// Bark boots shorten a roll. Leather ones are thrown further.
pub const SHORT: f32 = 0.75;
pub const THROWN: f32 = 2.0;
/// Walking and running speed under a bark cloak.
pub const HEAVY: f32 = 0.88;

/// Stamina a roll costs under a cinder cloak, compared to the usual.
pub const BURNING: f32 = 1.5;

/// What a rare piece does besides, whatever it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Charm {
    /// Whoever strikes its owner up close bleeds.
    Bramble,
    /// Each kill gives stamina back.
    Dew,
    /// Its owner walks and runs faster.
    Wind,
    /// Cold lets go sooner.
    Warmth,
    /// The first blow taken in full health hurts less.
    Shell,
    /// Fighting well draws more sap. Only the strider of the night leaves it.
    Moon,
}

impl Charm {
    pub const ALL: [Charm; 6] = [Charm::Bramble, Charm::Dew, Charm::Wind, Charm::Warmth, Charm::Shell, Charm::Moon];
    /// What can be found by day.
    pub const DAY: [Charm; 5] = [Charm::Bramble, Charm::Dew, Charm::Wind, Charm::Warmth, Charm::Shell];
}

pub const DEW: f32 = 35.0;
pub const WIND: f32 = 1.08;
pub const SHELL: f32 = 0.5;
/// How much more sap the moon's charm draws.
pub const MOON: f32 = 1.3;

/// One piece, as found. No two are quite the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Piece {
    pub wear: Wear,
    /// How much it gives, within `Wear::range`. What it costs is always the same.
    pub gain: u32,
    pub charm: Option<Charm>,
}

impl Piece {
    /// Neither good nor bad.
    pub fn plain(wear: Wear) -> Self {
        let (least, most) = wear.range();
        Self { wear, gain: (least + most) / 2, charm: None }
    }

    /// Nothing in the other one is better.
    pub fn beats(&self, other: &Piece) -> bool {
        self.gain >= other.gain && (other.charm.is_none() || other.charm == self.charm)
    }
}

impl Wear {
    /// Those that only great places give. They are in no chest and no enemy leaves them.
    pub const NAMED: [Wear; 3] = [Wear::LilyBoots, Wear::EggshellCloak, Wear::LampHat];

    /// Those that are found.
    pub const ALL: [Wear; 14] = [
        Wear::SilkHat, Wear::LeatherHat, Wear::BarkHat, Wear::LotusHat, Wear::CraneHat, Wear::SilkCloak, Wear::LeatherCloak, Wear::BarkCloak, Wear::RimeCloak,
        Wear::CinderCloak, Wear::SilkBoots, Wear::LeatherBoots, Wear::BarkBoots, Wear::BriarBoots,
    ];

    pub fn spot(self) -> Spot {
        match self {
            Wear::SilkHat | Wear::LeatherHat | Wear::BarkHat | Wear::LotusHat | Wear::CraneHat | Wear::LampHat => Spot::Hat,
            Wear::SilkCloak | Wear::LeatherCloak | Wear::BarkCloak | Wear::RimeCloak | Wear::CinderCloak | Wear::EggshellCloak => Spot::Cloak,
            Wear::SilkBoots | Wear::LeatherBoots | Wear::BarkBoots | Wear::BriarBoots | Wear::LilyBoots => Spot::Boots,
        }
    }

    /// The least and the most a piece can give, in percent. For the rime cloak and briar
    /// boots, hundredths of a second.
    pub fn range(self) -> (u32, u32) {
        match self {
            Wear::SilkHat => (25, 60),
            Wear::SilkCloak => (20, 50),
            Wear::SilkBoots => (40, 100),
            Wear::LeatherHat => (25, 65),
            Wear::LeatherCloak => (25, 60),
            Wear::LeatherBoots => (15, 40),
            Wear::BarkHat => (5, 25),
            Wear::BarkCloak => (10, 30),
            Wear::BarkBoots => (40, 100),
            Wear::LotusHat => (25, 60),
            Wear::RimeCloak => (80, 160),
            Wear::BriarBoots => (200, 500),
            Wear::CinderCloak => (40, 90),
            Wear::CraneHat => (12, 30),
            // Fixed, as the rules have it: metres, hundredths of a second, and nothing.
            Wear::LampHat => (LAMP_SHOWS as u32, LAMP_SHOWS as u32),
            Wear::EggshellCloak => ((SHELL_LASTS * 100.0) as u32, (SHELL_LASTS * 100.0) as u32),
            Wear::LilyBoots => (0, 0),
        }
    }

    /// The seed that must grow in the region for its guardian to leave this.
    pub fn grows_with(self) -> Option<Seed> {
        match self {
            Wear::LotusHat => Some(Seed::Bloom),
            Wear::RimeCloak => Some(Seed::Frost),
            Wear::BriarBoots => Some(Seed::Thorn),
            Wear::CinderCloak => Some(Seed::Ember),
            Wear::CraneHat => Some(Seed::Gale),
            _ => None,
        }
    }
}

/// What someone wears. Without anything, the clothes of a traveller, which neither help nor hinder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Outfit {
    worn: [Option<Piece>; 3],
}

impl Outfit {
    pub fn at(&self, spot: Spot) -> Option<Piece> {
        self.worn[spot as usize]
    }

    pub fn wears(&self, wear: Wear) -> bool {
        self.at(wear.spot()).is_some_and(|piece| piece.wear == wear)
    }

    /// Puts a piece on. Gives back the one that was there.
    pub fn put(&mut self, piece: Piece) -> Option<Piece> {
        self.worn[piece.wear.spot() as usize].replace(piece)
    }

    pub fn take(&mut self, spot: Spot) -> Option<Piece> {
        self.worn[spot as usize].take()
    }

    pub fn charmed(&self, charm: Charm) -> bool {
        self.worn.iter().flatten().any(|piece| piece.charm == Some(charm))
    }

    /// How much a piece gives, as a share. Nothing if it is not worn.
    fn gain(&self, wear: Wear) -> f32 {
        self.at(wear.spot()).filter(|piece| piece.wear == wear).map_or(0.0, |piece| piece.gain as f32 / 100.0)
    }

    fn cost(&self, wear: Wear, share: f32) -> f32 {
        if self.wears(wear) { share } else { 1.0 }
    }

    /// Share of a blow that is felt, in full health or not, in the middle of an attack or not.
    pub fn feels(&self, whole: bool, attacks: bool) -> f32 {
        let thin = [Wear::SilkHat, Wear::SilkCloak, Wear::SilkBoots, Wear::RimeCloak, Wear::BriarBoots].into_iter().filter(|wear| self.wears(*wear)).count();
        let shell = if whole && self.charmed(Charm::Shell) { SHELL } else { 1.0 };
        let steady = if attacks { 1.0 - self.gain(Wear::BarkHat) } else { 1.0 };
        (1.0 + THIN * thin as f32) * (1.0 - self.gain(Wear::BarkCloak)) * steady * shell
    }

    pub fn thrown(&self) -> f32 {
        self.cost(Wear::LeatherBoots, THROWN) * self.cost(Wear::CraneHat, THROWN) * (1.0 - self.gain(Wear::BarkBoots))
    }

    /// How fast stamina comes back.
    pub fn breath(&self) -> f32 {
        (1.0 + self.gain(Wear::SilkHat)) * self.cost(Wear::BarkHat, STIFLED)
    }

    /// Share of the usual stamina that an attack costs.
    pub fn effort(&self, heavy: bool) -> f32 {
        if heavy { 1.0 - self.gain(Wear::SilkCloak) } else { 1.0 }
    }

    pub fn rolls_for(&self) -> f32 {
        (1.0 - self.gain(Wear::LeatherCloak)) * self.cost(Wear::CinderCloak, BURNING) * self.cost(Wear::EggshellCloak, SHELL_ROLLS)
    }

    pub fn rolls(&self) -> f32 {
        (1.0 + self.gain(Wear::LeatherBoots)) * self.cost(Wear::BarkBoots, SHORT) * self.cost(Wear::LilyBoots, LILY_ROLL)
    }

    pub fn pace(&self) -> f32 {
        self.cost(Wear::BarkCloak, HEAVY) * if self.charmed(Charm::Wind) { WIND } else { 1.0 }
    }

    /// Share of walking speed kept in an attack that leaves `glide` of it.
    pub fn glides(&self, glide: f32) -> f32 {
        glide + (1.0 - glide) * self.gain(Wear::SilkBoots)
    }

    /// How hard an attack hits, `opening` when a roll was just made.
    pub fn hits(&self, opening: bool) -> f32 {
        if opening { 1.0 + self.gain(Wear::LeatherHat) } else { self.cost(Wear::LeatherHat, BLUNT) }
    }

    /// How long a drink takes, compared to the usual.
    pub fn sips(&self) -> f32 {
        self.cost(Wear::LeatherCloak, SLOW_SIP)
    }

    pub fn fewer_flasks(&self) -> u8 {
        if self.wears(Wear::LotusHat) { FEWER } else { 0 }
    }

    pub fn drinks(&self) -> f32 {
        1.0 + self.gain(Wear::LotusHat)
    }

    /// How much sap fighting well draws, compared to the usual.
    pub fn draws(&self) -> f32 {
        if self.charmed(Charm::Moon) { MOON } else { 1.0 }
    }

    /// How far attacks go, compared to the usual.
    pub fn reaches(&self) -> f32 {
        1.0 + self.gain(Wear::CraneHat)
    }

    /// How long those a roll goes past bleed.
    pub fn tears(&self) -> f32 {
        self.gain(Wear::BriarBoots)
    }

    /// How strong a fire a roll leaves behind, compared to a heavy attack.
    pub fn scorches(&self) -> f32 {
        self.gain(Wear::CinderCloak)
    }

    /// How long whoever strikes up close is held.
    pub fn freezes(&self) -> f32 {
        self.gain(Wear::RimeCloak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_piece_in_each_place() {
        let mut outfit = Outfit::default();
        let [silk, bark, boots] = [Wear::SilkHat, Wear::BarkHat, Wear::SilkBoots].map(Piece::plain);
        assert_eq!((outfit.put(silk), outfit.put(boots), outfit.put(bark)), (None, None, Some(silk)));
        assert!(outfit.wears(Wear::BarkHat) && !outfit.wears(Wear::SilkHat) && outfit.wears(Wear::SilkBoots));
        assert_eq!((outfit.take(Spot::Hat), outfit.take(Spot::Hat)), (Some(bark), None));
        // The other places keep what they have.
        assert_eq!(outfit.at(Spot::Boots), Some(boots));
    }

    use crate::{
        Body, Intent, Place, Player, SimPlugin,
        arms::{Arms, Attack, Gear, Temper, Weapon},
        fight::{Fighter, Side, Struck, Vitals},
        foe::{Brain, foe},
    };
    use bevy_app::App;
    use bevy_ecs::prelude::Entity;
    use bevy_math::{Vec2, Vec3};
    use bevy_time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::{Dweller, World};

    /// A hero in these clothes, and a hollow that does not think in front of them.
    fn scene(clothes: &[Wear]) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = World::new(7);
        world.home_mut().lairs.clear();
        let on_ground = |p: Vec3| p.with_y(world.terrain.surface(p.x, p.z));
        let (at, home) = (on_ground(world.home().spawn + Vec3::Z * 3.0), on_ground(world.home().spawn + Vec3::Z * 1.6));
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let mut arms = Arms::new(Weapon::Staff);
        clothes.iter().for_each(|wear| { arms.outfit.put(Piece::plain(*wear)); });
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
        near(swiped(&[Wear::BarkCloak]).0, bare * 0.8);
        near(swiped(&[Wear::SilkHat, Wear::SilkBoots]).0, bare * (1.0 + 2.0 * THIN));
        assert!(swiped(&[Wear::BarkHat]).1, "bark keeps the spell going");
        near(swiped(&[Wear::RimeCloak]).2, 1.2);
    }

    #[test]
    fn charms_answer_blows() {
        let strike = |charm: Option<Charm>, deadly: bool| {
            let (mut app, hero, foe) = scene(&[]);
            app.world_mut().get_mut::<Arms>(hero).unwrap().outfit.put(Piece { charm, ..Piece::plain(Wear::LeatherCloak) });
            app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 10.0;
            let hit = |by, victim| Struck { by, victim, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Claw, seeds: Default::default(), deadly, behind: false };
            app.world_mut().write_message(if deadly { hit(hero, foe) } else { hit(foe, hero) });
            app.update();
            (app.world().get::<Vitals>(hero).unwrap().stamina, app.world().get::<Fighter>(foe).unwrap().bleeds)
        };
        assert!(strike(None, false).1 == 0.0 && strike(Some(Charm::Bramble), false).1 > 0.0);
        assert!(strike(None, true).0 < 20.0 && strike(Some(Charm::Dew), true).0 > 10.0 + DEW - 1.0);
        let mut outfit = Outfit::default();
        outfit.put(Piece { charm: Some(Charm::Shell), ..Piece::plain(Wear::LeatherHat) });
        assert_eq!((outfit.feels(true, false), outfit.feels(false, false)), (SHELL, 1.0));
    }

    #[test]
    fn a_swift_weapon_is_faster_and_a_dash_lands_about_as_far() {
        let dash = |temper| {
            let (mut app, hero, foe) = scene(&[]);
            app.world_mut().entity_mut(foe).despawn();
            app.world_mut().get_mut::<Arms>(hero).unwrap().gear = Gear { temper, ..Gear::worn(Weapon::Daggers) };
            let from = app.world().get::<Body>(hero).unwrap().at;
            *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { heavy: true, look: Some(Vec2::Y), ..Default::default() };
            app.update();
            let ticks = (0..120).take_while(|_| { app.update(); app.world().get::<Fighter>(hero).unwrap().swing.is_some() }).count();
            (ticks as f32, app.world().get::<Body>(hero).unwrap().at.distance(from))
        };
        let (usual, swift) = (dash(None), dash(Some((Temper::Swift, 20))));
        assert!((usual.0 / swift.0 - 1.2).abs() < 0.08, "{} and {} ticks", usual.0, swift.0);
        // One step of the simulation is 0.47 m at that speed, and the slide afterwards is a little longer.
        assert!((usual.1 - swift.1).abs() < 0.75, "{} and {} m", usual.1, swift.1);
    }

    #[test]
    fn a_leather_cloak_and_a_lotus_hat_cost_flasks() {
        let drunk = |clothes: &[Wear], seconds: f32| {
            let (mut app, hero, foe) = scene(clothes);
            app.world_mut().entity_mut(foe).despawn();
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 20.0;
            app.world_mut().get_mut::<Intent>(hero).unwrap().drink = true;
            (0..(seconds * 60.0) as usize).for_each(|_| app.update());
            (app.world().get::<Vitals>(hero).unwrap().health - 20.0, app.world().get::<crate::risk::Flasks>(hero).unwrap().most)
        };
        assert_eq!(drunk(&[], 1.1), (40.0, 3));
        assert_eq!(drunk(&[Wear::LeatherCloak], 1.1).0, 0.0, "still drinking");
        assert_eq!(drunk(&[Wear::LeatherCloak], 1.6), (40.0, 3));
        let (healed, most) = drunk(&[Wear::LotusHat], 1.1);
        assert!(most == 2 && healed > 49.0, "{healed} with {most}");
    }

    #[test]
    fn what_thorn_ember_and_gale_leave_changes_rolls_and_reach() {
        let rolled = |clothes: &[Wear]| {
            let (mut app, hero, foe) = scene(clothes);
            *app.world_mut().get_mut::<Intent>(hero).unwrap() = Intent { roll: true, walk: Vec2::NEG_Y, ..Default::default() };
            let mut bled = 0.0f32;
            for _ in 0..40 {
                app.update();
                bled = bled.max(app.world().get::<Fighter>(foe).unwrap().bleeds);
            }
            let left = app.world().get::<Vitals>(foe).unwrap();
            (bled, left.health_most - left.health)
        };
        assert_eq!(rolled(&[]), (0.0, 0.0));
        assert!((rolled(&[Wear::BriarBoots]).0 - 3.5).abs() < 0.1);
        // Once, not at every tick.
        let burnt = rolled(&[Wear::CinderCloak]).1;
        assert!((burnt - Attack::Roots.blow().damage * 0.65).abs() < 0.1, "burnt {burnt}");
        let mut outfit = Outfit::default();
        outfit.put(Piece::plain(Wear::CraneHat));
        assert!((outfit.reaches() - 1.21).abs() < 0.001 && outfit.thrown() == THROWN);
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
