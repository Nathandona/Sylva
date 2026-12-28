//! The combinations with a name (`docs/skills.md`): found by doing them, then kept with the hero in
//! a book, with who was there. They give nothing but the pleasure. Where each happens is where it
//! is noticed (`spell.rs`, `frostthorn.rs`, `gale.rs`, `newspells.rs`), which sends a `Deed`.

use bevy_ecs::prelude::*;
use bevy_math::Vec3;
use bevy_time::Time;
use std::collections::{HashMap, VecDeque};

use crate::{
    Player,
    Body,
    balance::FALLEN,
    fight::{Fighter, Vitals},
    gardener::Gardener,
    spell::Reacted,
};

/// Who is this near to where it happens was there.
pub const THERE: f32 = 25.0;
/// The most names one entry keeps.
pub const NAMES_MOST: usize = 4;
/// Vampire: how much, within how long.
pub const VAMPIRE: (f32, f32) = (100.0, 10.0);
/// Immortal coward: how long nothing had touched them.
pub const UNTOUCHED: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Combo {
    Bomb,
    Vampire,
    Coward,
    Billiards,
    PunchingBag,
    MeteorShower,
    Nightmare,
    WinterGarden,
    Avalanche,
    Thornstorm,
    Snowglobe,
    BorrowedWings,
}

impl Combo {
    pub const ALL: [Combo; 12] = [
        Combo::Bomb,
        Combo::Vampire,
        Combo::Coward,
        Combo::Billiards,
        Combo::PunchingBag,
        Combo::MeteorShower,
        Combo::Nightmare,
        Combo::WinterGarden,
        Combo::Avalanche,
        Combo::Thornstorm,
        Combo::Snowglobe,
        Combo::BorrowedWings,
    ];
}

/// Something was just done. Who did it: the others near are added when it is written down.
#[derive(Message, Clone, Copy, Debug)]
pub struct Deed {
    pub combo: Combo,
    pub actors: [Entity; 2],
    pub at: Vec3,
}

impl Deed {
    pub fn new(combo: Combo, actors: [Entity; 2], at: Vec3) -> Self {
        Self { combo, actors, at }
    }
}

/// One hero was told of something new in their book.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Discovered {
    pub by: Entity,
    pub combo: Combo,
}

/// What a hero has done of the combinations, each once, with the names of who was there.
#[derive(Component, Clone, Debug, Default, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Book {
    /// The name of this hero, as others will read it.
    pub name: String,
    pub found: Vec<(Combo, Vec<String>)>,
}

impl Book {
    pub fn with(&self, combo: Combo) -> Option<&[String]> {
        self.found.iter().find(|(other, _)| *other == combo).map(|(_, names)| names.as_slice())
    }
}

/// What `watch` keeps of each hero between ticks.
#[derive(Default)]
pub struct Seen {
    leeched: VecDeque<(f32, f32)>,
    calm: f32,
}

/// Notices what only shows over time: health drunk, the quiet before a blow, the Gardener's balance.
pub fn watch(
    time: Res<Time>,
    mut heroes: Query<(Entity, &Body, &mut Fighter, &Vitals), With<Player>>,
    keepers: Query<(Entity, &Fighter), (With<Gardener>, Without<Player>)>,
    mut reacted: MessageReader<Reacted>,
    mut deeds: MessageWriter<Deed>,
    mut seen: Local<HashMap<Entity, Seen>>,
    mut knelt: Local<bool>,
    mut clock: Local<f32>,
) {
    *clock += time.delta_secs();
    for (who, body, mut fighter, vitals) in &mut heroes {
        let kept = seen.entry(who).or_default();
        // The quiet that the last blow ended.
        if vitals.calm < kept.calm {
            fighter.boons.untouched = kept.calm;
        }
        kept.calm = vitals.calm;
        let drunk = std::mem::take(&mut fighter.boons.leeched);
        if drunk > 0.0 {
            kept.leeched.push_back((*clock, drunk));
        }
        while kept.leeched.front().is_some_and(|(when, _)| *when < *clock - VAMPIRE.1) {
            kept.leeched.pop_front();
        }
        if drunk > 0.0 && kept.leeched.iter().map(|(_, much)| much).sum::<f32>() >= VAMPIRE.0 {
            deeds.write(Deed::new(Combo::Vampire, [who, fighter.boons.leeched_from.unwrap_or(who)], body.at));
            kept.leeched.clear();
        }
    }
    let told: Vec<Reacted> = reacted.read().copied().collect();
    let kneels = keepers.iter().any(|(_, keeper)| keeper.balance.down > 0.0);
    // Broken this very tick, by what was told in it.
    if kneels && !*knelt
        && let Some((keeper, _)) = keepers.iter().find(|(_, keeper)| keeper.balance.down > FALLEN - 0.1)
        && let Some(news) = told.iter().find(|news| news.victim == Some(keeper))
        && let Ok((_, body, ..)) = heroes.get(news.by)
    {
        deeds.write(Deed::new(Combo::Nightmare, [news.by, news.by], body.at));
    }
    *knelt = kneels;
}

/// Writes each deed in the book of those who did it and of those who were there, once, and tells
/// them.
pub fn write(mut deeds: MessageReader<Deed>, mut heroes: Query<(Entity, &Player, &Body, &mut Book)>, mut found: MessageWriter<Discovered>) {
    for deed in deeds.read() {
        let mut there: Vec<(Entity, u8, String)> = heroes
            .iter()
            .filter(|(who, _, body, _)| deed.actors.contains(who) || body.at.distance(deed.at) < THERE)
            .map(|(who, player, _, book)| (who, player.0, book.name.clone()))
            .collect();
        // Those who did it come first, so that none of them is left out of a long list.
        there.sort_by_key(|(who, seat, _)| (!deed.actors.contains(who), *seat));
        let names: Vec<String> = there.iter().map(|(.., name)| name.clone()).filter(|name| !name.is_empty()).take(NAMES_MOST).collect();
        for (who, ..) in there {
            let Ok((.., mut book)) = heroes.get_mut(who) else { continue };
            if book.with(deed.combo).is_some() {
                continue;
            }
            book.found.push((deed.combo, names.clone()));
            found.write(Discovered { by: who, combo: deed.combo });
        }
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
