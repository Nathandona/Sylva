//! What things are called, and what they do, in plain words.

use sylva_sim::{
    arms::{Arms, Gear, Knack, Rank, Seed, Weapon},
    loot::Gift,
};
use sylva_worldgen::Mat;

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

/// What the region becomes if this is planted in its heart-tree.
pub fn region(seed: Seed) -> [(&'static str, &'static str); 3] {
    match seed {
        Seed::Frost => [
            ("The forest", "The stream freezes. You can cross it anywhere, but everyone slides on it."),
            ("Your Frost seed", "Slows and holds for half as long again, in every weapon."),
            ("The enemies", "Their hits slow you down."),
        ],
        _ => [
            ("The forest", "Great lotuses open. They heal anyone who stands in them, enemies too."),
            ("Your Bloom seed", "Heals half as much again, in every weapon."),
            ("The enemies", "When one hurts you, those around it heal."),
        ],
    }
}

/// Where to look for a seed that was not found yet.
pub fn clue(seed: Seed) -> &'static str {
    match seed {
        Seed::Frost => "Not found yet. Look in a chest beside the stream.",
        Seed::Thorn => "Not found yet. Look in a chest right of the heart-tree.",
        Seed::Bloom => "Not found yet. Look for a stump that burns inside.",
        Seed::Ember => "Not found yet. Look in the chest where you set out.",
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

pub fn rank(rank: Rank) -> &'static str {
    match rank {
        Rank::Worn => "Common",
        Rank::Fine => "Fine",
        Rank::Rare => "Rare",
    }
}

/// The light over something on the ground, by how rare it is. Seeds have their own colour.
pub fn light(gift: Gift) -> Mat {
    match gift {
        Gift::Seed(seed) => crate::magic::shade(seed),
        Gift::HeartFruit => Mat::Flame,
        Gift::HeartSeed => Mat::Sprout,
        Gift::Gear(gear) => match gear.rank {
            Rank::Worn => Mat::Flower,
            Rank::Fine => Mat::Ice,
            Rank::Rare => Mat::Flame,
        },
    }
}

/// On the sign beside something that can be taken.
pub fn sign(gift: Gift, arms: &Arms) -> String {
    match gift {
        Gift::Seed(kind) if arms.found.has(kind) => format!("{} seed (heals you)", seed(kind)),
        Gift::Seed(kind) => format!("{} seed", seed(kind)),
        Gift::HeartFruit => "Heart-fruit".into(),
        Gift::HeartSeed => "Heart-seed".into(),
        Gift::Gear(found) => format!("{} ({})", gear(&found), rank(found.rank).to_lowercase()),
    }
}
