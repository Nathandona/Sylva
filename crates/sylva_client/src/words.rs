//! What things are called, and what they do, in plain words.

use sylva_sim::arms::{Gear, Knack, Rank, Seed, Weapon};

pub fn seed(seed: Seed) -> &'static str {
    match seed {
        Seed::Frost => "Frost",
        Seed::Thorn => "Thorn",
        Seed::Bloom => "Bloom",
        Seed::Ember => "Ember",
    }
}

pub fn effect(seed: Seed, weapon: Weapon) -> &'static str {
    match (seed, weapon) {
        (Seed::Frost, Weapon::Daggers) => "Your dash leaves ice that holds the enemies you cross.",
        (Seed::Frost, _) => "Bolts slow enemies, and roots hold them in place.",
        (Seed::Thorn, Weapon::Daggers) => "Your cuts make enemies bleed.",
        (Seed::Thorn, _) => "Bolts and roots split in three, each one weaker.",
        (Seed::Bloom, Weapon::Daggers) => "Your hits from behind heal you.",
        (Seed::Bloom, _) => "Your hits heal you, and roots leave flowers that heal too.",
        (Seed::Ember, Weapon::Daggers) => "Your third cut explodes, and so do the enemies you kill.",
        (Seed::Ember, _) => "Bolts and roots explode, and hurt every enemy close by.",
    }
}

/// Where to look for a seed that was not found yet.
pub fn clue(seed: Seed) -> &'static str {
    match seed {
        Seed::Frost => "Not found yet. Look for a rock that rolls.",
        Seed::Thorn => "Not found yet. Look for a plant that spits.",
        Seed::Bloom => "Not found yet. Look for a stump that walks.",
        Seed::Ember => "Not found yet. Look in a chest.",
    }
}

pub fn kind(weapon: Weapon) -> &'static str {
    if weapon == Weapon::Daggers { "daggers" } else { "staff" }
}

pub fn gear(gear: &Gear) -> String {
    let first = match (gear.rank, gear.knack) {
        (Rank::Worn, _) => "Worn",
        (_, Some(Knack::Winter)) => "Winter",
        (_, Some(Knack::Reaper)) => "Reaper",
        (_, Some(Knack::Spring)) => "Spring",
        (_, Some(Knack::Harvest)) => "Harvest",
        (_, Some(Knack::Breath)) => "Feather",
        _ => "Carved",
    };
    format!("{first} {}", kind(gear.kind))
}

pub fn knack(knack: Knack) -> &'static str {
    match knack {
        Knack::Winter => "The third hit in a row freezes the enemy.",
        Knack::Reaper => "Hurts much more once an enemy is nearly dead.",
        Knack::Spring => "Charged attacks fill up twice as fast.",
        Knack::Harvest => "Every enemy you beat gives you health back.",
        Knack::Breath => "Attacks cost half as much stamina.",
    }
}
