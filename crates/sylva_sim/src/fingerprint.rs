//! A fingerprint of the rules: fixed fights played by the bots, and a hash of every tick of them.
//! It holds while code is only moved about. A change of the rules changes the numbers below: run
//! the test, read what it prints, and write them here when the change was meant.

use crate::{
    Body, Gait,
    arms::{Arms, Seed, Weapon},
    bot::Skill,
    bout::{Bench, Kit, Scene, Setup, Tally, Who},
    skills::Spell,
};
use bevy_ecs::{message::MessageCursor, prelude::*, world::EntityRef};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    fmt::{Debug, Write},
};
use sylva_worldgen::{Dweller, Law, Laws};

thread_local!(static PRINT: RefCell<Option<Print>> = const { RefCell::new(None) });

/// FNV-1a, so that the numbers do not hang on the toolchain.
struct Hash(u64);

impl Write for Hash {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for byte in text.bytes() {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x100000001b3);
        }
        Ok(())
    }
}

macro_rules! cursors {
    ($($name:ident: $message:ty),* $(,)?) => {
        #[derive(Default)]
        struct Cursors { $($name: MessageCursor<$message>),* }

        impl Cursors {
            fn read(&mut self, world: &World, hash: &mut Hash) {
                $(
                    if let Some(messages) = world.get_resource::<Messages<$message>>() {
                        for told in self.$name.read(messages) {
                            write!(hash, "{told:?}").unwrap();
                        }
                    }
                )*
            }
        }
    };
}

cursors! {
    struck: crate::fight::Struck,
    earned: crate::mastery::Earned,
    deed: crate::book::Deed,
    discovered: crate::book::Discovered,
    fizzled: crate::magic::Fizzled,
    burst: crate::magic::Burst,
    turned: crate::forest::Turned,
    spelled: crate::spell::Spelled,
    refused: crate::spell::Refused,
    reacted: crate::spell::Reacted,
    dodged: crate::spell::Dodged,
    returned: crate::spell::Returned,
    guarded: crate::shield::Guarded,
    picked: crate::loot::Picked,
    planted: crate::region::Planted,
    gave: crate::region::Gave,
    reached: crate::wild::Reached,
    fell: crate::wild::Fell,
    travelled: crate::wild::Travelled,
    resting: crate::risk::Resting,
    rested: crate::risk::Rested,
    revived: crate::risk::Revived,
    ended: crate::roots::Ended,
}

struct Print {
    hash: Hash,
    cursors: Cursors,
    /// The spells that were cast.
    cast: BTreeSet<String>,
    /// Gives every gift of the Roots to whoever goes down.
    gifted: bool,
}

fn one<T: Component + Debug>(entity: &EntityRef, hash: &mut Hash) {
    if let Some(part) = entity.get::<T>() {
        // What the named items added, as it rests: no bot wears them, and the numbers below hold.
        let mut told = format!("{part:?}");
        for rest in ["lily: false, ", "egg: false, ", "cracked: false, ", "shelled: 0.0, shell_floor: 0.0, "] {
            told = told.replace(rest, "");
        }
        hash.write_str(&told).unwrap();
    }
}

/// Called after every tick of the bots, and does nothing outside this test.
pub(crate) fn take(world: &mut World) {
    PRINT.with_borrow_mut(|print| {
        let Some(print) = print else { return };
        if print.gifted {
            let mut delvers = world.query::<&mut crate::roots::Delver>();
            for mut delver in delvers.iter_mut(world) {
                if delver.boons.iter().all(|times| *times == 0) {
                    for (times, boon) in delver.boons.iter_mut().zip(crate::roots::gifts::Boon::ALL) {
                        *times = boon.most().min(3);
                    }
                }
            }
        }
        let mut everything = world.query::<EntityRef>();
        let mut entities: Vec<EntityRef> = everything.iter(world).collect();
        entities.sort_by_key(|entity| entity.id());
        let hash = &mut print.hash;
        for entity in &entities {
            let start = hash.0;
            one::<Body>(entity, hash);
            one::<Gait>(entity, hash);
            one::<crate::fight::Fighter>(entity, hash);
            one::<crate::fight::Vitals>(entity, hash);
            one::<crate::risk::Flasks>(entity, hash);
            one::<crate::skills::Skills>(entity, hash);
            one::<Arms>(entity, hash);
            one::<crate::foe::Brain>(entity, hash);
            one::<crate::magic::Shot>(entity, hash);
            one::<crate::magic::Roots>(entity, hash);
            one::<crate::magic::Blast>(entity, hash);
            one::<crate::spell::Field>(entity, hash);
            one::<crate::spells::double::Double>(entity, hash);
            one::<crate::gardener::Stroke>(entity, hash);
            one::<crate::gardener::Hex>(entity, hash);
            one::<crate::gardener::Weak>(entity, hash);
            one::<crate::fungal::Cloud>(entity, hash);
            one::<crate::canyon::Vent>(entity, hash);
            one::<crate::forest::Spoke>(entity, hash);
            one::<crate::clouds::Tide>(entity, hash);
            one::<crate::roots::Delver>(entity, hash);
            one::<crate::roots::Knot>(entity, hash);
            if hash.0 != start {
                write!(hash, "{:?}", entity.id()).unwrap();
            }
        }
        print.cursors.read(world, hash);
        if let Some(delve) = world.get_resource::<crate::roots::Delve>() {
            write!(hash, "{delve:?}").unwrap();
        }
        if let Some(messages) = world.get_resource::<Messages<crate::spell::Spelled>>() {
            print.cast.extend(messages.iter_current_update_messages().map(|told| format!("{:?}", told.spell)));
        }
    });
}

/// Plays with the print on, and gives the hash and what was cast.
fn printed<T: Debug>(gifted: bool, cast: &mut BTreeSet<String>, play: impl FnOnce() -> T) -> u64 {
    PRINT.set(Some(Print { hash: Hash(0xcbf29ce484222325), cursors: Cursors::default(), cast: BTreeSet::new(), gifted }));
    let went = play();
    let mut print = PRINT.take().expect("set just before");
    write!(print.hash, "{went:?}").unwrap();
    cast.extend(print.cast);
    print.hash.0
}

struct Bout {
    name: &'static str,
    scene: Scene,
    far: u32,
    kit: Kit,
    heroes: u8,
    laws: Laws,
}

fn bout(name: &'static str, foes: &[Dweller], far: u32, kit: Kit, heroes: u8) -> Bout {
    let foes: Vec<Who> = foes.iter().map(|kind| Who::Plain(*kind)).collect();
    Bout { name, scene: Scene::new(name, &foes), far, kit, heroes, laws: Laws::default() }
}

/// A strong hero of this weapon with 23 points in each branch named.
fn built(weapon: Weapon, branches: &[(Seed, u16)], last: usize) -> Kit {
    let mut kit = Kit::at(3, weapon, false).grown(branches, last);
    kit.health = 260.0;
    kit
}

fn bouts() -> Vec<Bout> {
    use Dweller::*;
    use Seed::{Bloom, Ember, Frost, Gale, Thorn};
    let (staff, daggers, sword) = (Weapon::Staff, Weapon::Daggers, Weapon::Sword);
    let crowd = [Hollow, Thistle, Boulder, Hollow];
    let mut all = Vec::new();
    let names = [
        ["bloom staff", "bloom daggers", "bloom sword"],
        ["ember staff", "ember daggers", "ember sword"],
        ["frost staff", "frost daggers", "frost sword"],
        ["thorn staff", "thorn daggers", "thorn sword"],
        ["gale staff", "gale daggers", "gale sword"],
    ];
    for (i, seed) in [Bloom, Ember, Frost, Thorn, Gale].into_iter().enumerate() {
        for (j, weapon) in [staff, daggers, sword].into_iter().enumerate() {
            let mut kit = built(weapon, &[(seed, 23)], j % 2);
            // Bloom is only cast by one who is hurt: a frail hero, far out.
            let mut far = 2;
            if seed == Bloom {
                (kit.health, far) = (90.0, 4);
            }
            all.push(bout(names[i][j], &crowd, far, kit, 1));
        }
    }
    all.push(bout("three at the elder", &[Elder], 1, built(staff, &[(Frost, 23), (Ember, 23)], 0), 3));
    all.push(bout("three at the lion", &[Lion], 2, built(sword, &[(Thorn, 23), (Bloom, 23)], 1), 3));
    all.push(bout("three at the mantis", &[Mantis], 1, built(daggers, &[(Gale, 23), (Frost, 23)], 1), 3));
    all.push(bout("moth", &[Moth], 1, built(staff, &[(Gale, 16), (Thorn, 16)], 0), 1));
    // Weak blows and much health, so that the Gardener has time to try all of its own.
    let mut keeper = built(staff, &[(Bloom, 23), (Gale, 23), (Thorn, 23)], 0);
    (keeper.power, keeper.health) = (14, 420.0);
    all.push(bout("three at the gardener", &[Gardener], 5, keeper, 3));
    all.push(bout("plain staff", &crowd, 0, Kit::glade(staff), 1));
    all.push(bout("plain daggers", &crowd, 1, Kit::at(1, daggers, true), 1));
    all.push(bout("plain sword", &crowd, 2, Kit::at(2, sword, true), 1));
    all.push(bout("forest", &[Hollow, Thistle, Boulder, Stalker], 1, Kit::at(2, staff, true), 2));
    all.push(bout("clouds", &[Crane, Bell, Ram], 1, Kit::at(2, daggers, true), 2));
    all.push(bout("canyon", &[Scorpion, Lizard, Whirl], 1, Kit::at(2, sword, true), 2));
    all.push(bout("hollow", &[Puffball, Shellcap, Glimmer], 1, Kit::at(2, staff, true), 2));
    all.push(bout("strider", &[Strider], 1, Kit::at(2, sword, true), 1));
    let mut laws = bout("laws", &[Elder], 2, built(staff, &[(Ember, 23)], 1), 2);
    laws.laws = Laws::default().with(Law::Twins).with(Law::Still);
    all.push(laws);
    let mut camp = bout("elites and roles", &[], 2, Kit::at(3, daggers, true), 2);
    camp.scene.foes = vec![Who::Role(Hollow, crate::packs::Role::Shield), Who::Role(Hollow, crate::packs::Role::Mender), Who::Elite(Thistle), Who::Elite(Boulder)];
    all.push(camp);
    all
}

/// What the fights and the run of the Roots give. Only a change of the rules may move these.
#[rustfmt::skip]
const WRITTEN: &[(&str, u64)] = &[
    ("bloom staff", 0x5fe05f4ab5e2f842),
    ("bloom daggers", 0xd398c194303de124),
    ("bloom sword", 0x577e4f2cfc64d4d0),
    ("ember staff", 0x071c3d11864e619c),
    ("ember daggers", 0x1e902c7c5d5d9e0a),
    ("ember sword", 0xc72e9a7c68cf7a7d),
    ("frost staff", 0x8c00b9572b89f378),
    ("frost daggers", 0x7a5b9d5efb4ec93e),
    ("frost sword", 0xd5e44bb63695fca7),
    ("thorn staff", 0xd2691def86977264),
    ("thorn daggers", 0xed43dfbf69e34a41),
    ("thorn sword", 0xc87dbeb3b313f5ab),
    ("gale staff", 0xf89955efd03a7276),
    ("gale daggers", 0xc35372315a8597e9),
    ("gale sword", 0x0b99465a8ef2d2eb),
    ("three at the elder", 0xe93223392b43ef6d),
    ("three at the lion", 0x6155aaaf9252ef15),
    ("three at the mantis", 0xacd264978808c544),
    ("moth", 0x33b7e1183427aca2),
    ("three at the gardener", 0x09e94b3314d3d155),
    ("plain staff", 0xe26017f32a17774e),
    ("plain daggers", 0xf52740cd87847af4),
    ("plain sword", 0xaae8f7262576699d),
    ("forest", 0x5cd5c81c61733113),
    ("clouds", 0x15446396ad117dee),
    ("canyon", 0x0c83d78bd8a2b8c7),
    ("hollow", 0xac3af34e345fdac6),
    ("strider", 0x6251e1cf79f75104),
    ("laws", 0x1054f1bdd22a4a23),
    ("elites and roles", 0xa6f5d31edab80139),
    ("roots", 0x47dfbb9f7a27a078),
];

#[test]
fn fingerprint() {
    let mut bench = Bench::default();
    let mut cast = BTreeSet::new();
    let mut found = Vec::new();
    for (i, fight) in bouts().iter().enumerate() {
        (bench.heroes, bench.laws) = (fight.heroes, fight.laws);
        let setup = Setup { scene: &fight.scene, far: fight.far, kit: &fight.kit, skill: Skill::Good, seed: 31 * i as u32 + 5, carry: None };
        let began = std::time::Instant::now();
        let mut tally = Tally::default();
        found.push((fight.name, printed(false, &mut cast, || {
            tally = bench.fight(&setup);
            tally.clone()
        })));
        println!("{}: won {} in {:.0} s of the game, {} ms", fight.name, tally.won, tally.seconds, began.elapsed().as_millis());
    }
    let began = std::time::Instant::now();
    let kit = built(Weapon::Staff, &[(Seed::Ember, 23), (Seed::Frost, 23)], 1);
    let mut world = Some(crate::roots::play::land());
    let mut went = None;
    found.push(("roots", printed(true, &mut cast, || {
        let (how, land) = crate::roots::play::play(world.take().expect("once"), &kit, 2, Skill::Good, 3);
        went = Some(how);
        drop(land);
        how
    })));
    println!("roots: {went:?}, {} ms", began.elapsed().as_millis());
    println!("cast: {cast:?}");
    for (name, hash) in &found {
        println!("    (\"{name}\", {hash:#018x}),");
    }
    for spell in [Spell::Swarm, Spell::Sleeping, Spell::Cinders, Spell::Meteor, Spell::Hail, Spell::Double, Spell::Bark, Spell::Roots, Spell::Step, Spell::Updraft] {
        assert!(cast.contains(&format!("{spell:?}")), "{spell:?} was never cast");
    }
    assert_eq!(found, WRITTEN);
}
