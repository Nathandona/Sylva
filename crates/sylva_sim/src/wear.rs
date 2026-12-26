//! Clothes. Each piece gives one thing and takes another, and anyone can wear any of them, so none
//! is simply the best. The best one
//! found of each kind stays, like a seed, and another one can always be better.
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

/// Each piece of silk, and the rime cloak, make blows hurt this much more.
pub const THIN: f32 = 0.15;
/// How fast stamina comes back with a bark hat.
pub const STIFLED: f32 = 0.7;
/// Leather hat: the first attack this soon after a roll hurts more, the others hurt less.
pub const OPENING: f32 = 1.2;
pub const BLUNT: f32 = 0.85;
/// Seconds until wounds close, and with a leather cloak.
pub const CLOSES: f32 = 6.0;
pub const CLOSES_LATE: f32 = 12.0;
/// Bark boots shorten a roll. Leather ones are thrown further.
pub const SHORT: f32 = 0.75;
pub const THROWN: f32 = 2.0;
/// Walking and running speed under a bark cloak.
pub const HEAVY: f32 = 0.88;

/// What a rare piece does besides, whatever it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

impl Charm {
    pub const ALL: [Charm; 5] = [Charm::Bramble, Charm::Dew, Charm::Wind, Charm::Warmth, Charm::Shell];
}

pub const DEW: f32 = 35.0;
pub const WIND: f32 = 1.08;
pub const SHELL: f32 = 0.5;

/// One piece, as found. No two are quite the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// What came of finding a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Find {
    New,
    /// It took the place of this one, which was not better in every way.
    Swap(Piece),
    /// The one already owned is as good or better.
    Worse,
}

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

    /// The least and the most a piece can give, in percent. For the rime cloak, hundredths of a second.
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
    /// The best of each kind: finding another one never fills a bag.
    found: [Option<Piece>; Wear::ALL.len()],
    worn: [Option<Wear>; 3],
}

impl Outfit {
    pub fn piece(&self, wear: Wear) -> Option<Piece> {
        self.found[wear as usize]
    }

    pub fn has(&self, wear: Wear) -> bool {
        self.piece(wear).is_some()
    }

    pub fn at(&self, spot: Spot) -> Option<Piece> {
        self.worn[spot as usize].and_then(|wear| self.piece(wear))
    }

    pub fn wears(&self, wear: Wear) -> bool {
        self.worn[wear.spot() as usize] == Some(wear)
    }

    /// Takes a piece, unless the same one is owned already, as good or better. A new kind is put on
    /// at once if nothing else is worn there.
    pub fn find(&mut self, piece: Piece) -> Find {
        match self.piece(piece.wear) {
            Some(old) if old.beats(&piece) => Find::Worse,
            old => {
                self.found[piece.wear as usize] = Some(piece);
                match old {
                    Some(old) => Find::Swap(old),
                    None => {
                        self.worn[piece.wear.spot() as usize].get_or_insert(piece.wear);
                        Find::New
                    }
                }
            }
        }
    }

    /// Puts on what was found, or takes it off.
    pub fn change(&mut self, wear: Wear) {
        if self.has(wear) {
            self.worn[wear.spot() as usize] = (!self.wears(wear)).then_some(wear);
        }
    }

    pub fn charmed(&self, charm: Charm) -> bool {
        [Spot::Hat, Spot::Cloak, Spot::Boots].into_iter().filter_map(|spot| self.at(spot)).any(|piece| piece.charm == Some(charm))
    }

    /// How much a piece gives, as a share. Nothing if it is not worn.
    fn gain(&self, wear: Wear) -> f32 {
        self.piece(wear).filter(|_| self.wears(wear)).map_or(0.0, |piece| piece.gain as f32 / 100.0)
    }

    fn cost(&self, wear: Wear, share: f32) -> f32 {
        if self.wears(wear) { share } else { 1.0 }
    }

    /// Share of a blow that is felt, in full health or not, in the middle of an attack or not.
    pub fn feels(&self, whole: bool, attacks: bool) -> f32 {
        let thin = [Wear::SilkHat, Wear::SilkCloak, Wear::SilkBoots, Wear::RimeCloak].into_iter().filter(|wear| self.wears(*wear)).count();
        let shell = if whole && self.charmed(Charm::Shell) { SHELL } else { 1.0 };
        let steady = if attacks { 1.0 - self.gain(Wear::BarkHat) } else { 1.0 };
        (1.0 + THIN * thin as f32) * (1.0 - self.gain(Wear::BarkCloak)) * steady * shell
    }

    pub fn thrown(&self) -> f32 {
        self.cost(Wear::LeatherBoots, THROWN) * (1.0 - self.gain(Wear::BarkBoots))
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
        1.0 - self.gain(Wear::LeatherCloak)
    }

    pub fn rolls(&self) -> f32 {
        (1.0 + self.gain(Wear::LeatherBoots)) * self.cost(Wear::BarkBoots, SHORT)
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

    /// Seconds of peace before wounds close by themselves, if they do.
    pub fn closes(&self) -> Option<f32> {
        (!self.wears(Wear::LotusHat)).then_some(if self.wears(Wear::LeatherCloak) { CLOSES_LATE } else { CLOSES })
    }

    pub fn drinks(&self) -> f32 {
        1.0 + self.gain(Wear::LotusHat)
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
        outfit.change(Wear::SilkHat);
        assert_eq!(outfit, Outfit::default(), "not found yet");
        assert_eq!((outfit.find(Piece::plain(Wear::SilkHat)), outfit.find(Piece::plain(Wear::BarkHat))), (Find::New, Find::New));
        assert!(outfit.wears(Wear::SilkHat), "what is found does not replace what is worn");
        outfit.change(Wear::BarkHat);
        assert!(outfit.wears(Wear::BarkHat) && !outfit.wears(Wear::SilkHat));
        outfit.change(Wear::BarkHat);
        assert_eq!(outfit.at(Spot::Hat), None);
        Wear::ALL.into_iter().enumerate().for_each(|(i, wear)| assert_eq!(wear as usize, i));
    }

    #[test]
    fn the_better_piece_stays() {
        let (mut outfit, own) = (Outfit::default(), Piece { gain: 40, ..Piece::plain(Wear::SilkHat) });
        outfit.find(own);
        assert_eq!(outfit.find(Piece { gain: 39, ..own }), Find::Worse);
        assert_eq!(outfit.find(own), Find::Worse);
        // Weaker, but with a charm: both can be wanted, so none is lost.
        let charmed = Piece { gain: 35, charm: Some(Charm::Wind), ..own };
        assert_eq!((outfit.find(charmed), outfit.find(own)), (Find::Swap(own), Find::Swap(charmed)));
        assert!(outfit.wears(Wear::SilkHat));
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
        clothes.iter().for_each(|wear| { arms.outfit.find(Piece::plain(*wear)); });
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
            app.world_mut().get_mut::<Arms>(hero).unwrap().outfit.find(Piece { charm, ..Piece::plain(Wear::LeatherCloak) });
            app.world_mut().get_mut::<Vitals>(hero).unwrap().stamina = 10.0;
            let hit = |by, victim| Struck { by, victim, at: Vec3::ZERO, towards: Vec2::Y, attack: Attack::Claw, seeds: Default::default(), deadly, behind: false };
            app.world_mut().write_message(if deadly { hit(hero, foe) } else { hit(foe, hero) });
            app.update();
            (app.world().get::<Vitals>(hero).unwrap().stamina, app.world().get::<Fighter>(foe).unwrap().bleeds)
        };
        assert!(strike(None, false).1 == 0.0 && strike(Some(Charm::Bramble), false).1 > 0.0);
        assert!(strike(None, true).0 < 20.0 && strike(Some(Charm::Dew), true).0 > 10.0 + DEW - 1.0);
        let mut outfit = Outfit::default();
        outfit.find(Piece { charm: Some(Charm::Shell), ..Piece::plain(Wear::LeatherHat) });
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
