//! What things are called, and what they do, in plain words.

use sylva_sim::{
    arms::{Arms, DEEPER, Gear, Knack, Rank, Seed, Weapon},
    loot::Gift,
    wear::{self, Wear},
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

/// How far from the usual a number of the rules is, so that boards always tell the truth.
fn percent(share: f32) -> String {
    format!("{:.0}%", (share - 1.0).abs() * 100.0)
}

/// What a seed gains once it grows in a heart-tree.
pub fn deeper(seed: Seed) -> String {
    let more = percent(DEEPER);
    match seed {
        Seed::Frost => format!("Slows and holds {more} longer, in every weapon."),
        Seed::Bloom => format!("Heals {more} more, in every weapon."),
        _ => format!("{more} stronger, in every weapon."),
    }
}

pub fn wear(wear: Wear) -> &'static str {
    match wear {
        Wear::SilkHat => "Silk hat",
        Wear::LeatherHat => "Leather hat",
        Wear::BarkHat => "Bark hat",
        Wear::LotusHat => "Lotus hat",
        Wear::SilkCloak => "Silk cloak",
        Wear::LeatherCloak => "Leather cloak",
        Wear::BarkCloak => "Bark cloak",
        Wear::RimeCloak => "Rime cloak",
        Wear::SilkBoots => "Silk boots",
        Wear::LeatherBoots => "Leather boots",
        Wear::BarkBoots => "Bark boots",
    }
}

/// Boots come in pairs.
pub fn it(wear: Wear) -> &'static str {
    if wear.spot() == wear::Spot::Boots { "them" } else { "it" }
}

/// What it gives, then what it costs.
pub fn trade(wear: Wear) -> [String; 2] {
    let thin = format!("Blows hurt you {} more.", percent(1.0 + wear::THIN));
    match wear {
        Wear::SilkHat => [format!("Your stamina comes back {} faster.", percent(wear::FRESH)), thin],
        Wear::SilkCloak => [format!("Heavy attacks cost {} less stamina.", percent(wear::EASY)), thin],
        Wear::SilkBoots => ["Attacking does not slow your steps.".into(), thin],
        Wear::LeatherHat => [format!("Right after a roll, your attack hurts {} more.", percent(wear::OPENS)), format!("Your other attacks hurt {} less.", percent(wear::BLUNT))],
        Wear::LeatherCloak => [format!("Rolling costs {} less stamina.", percent(wear::NIMBLE)), "Your wounds take twice as long to start closing.".into()],
        Wear::LeatherBoots => [format!("You roll {} further.", percent(wear::FAR)), "Blows throw you twice as far.".into()],
        Wear::BarkHat => ["Blows do not interrupt your attacks.".into(), format!("Your stamina comes back {} slower.", percent(wear::STIFLED))],
        Wear::BarkCloak => [format!("Blows hurt you {} less.", percent(wear::THICK)), format!("You walk and run {} slower.", percent(wear::HEAVY))],
        Wear::BarkBoots => ["Blows do not push you, and you do not slide on ice.".into(), format!("You roll {} less far.", percent(wear::SHORT))],
        Wear::LotusHat => [format!("Everything that heals you gives {} more.", percent(wear::DRINKS_DEEP)), "Your wounds never close by themselves.".into()],
        Wear::RimeCloak => ["Whoever strikes you up close freezes for a moment.".into(), thin],
    }
}

/// Where to look for something to wear.
pub fn where_worn(wear: Wear) -> &'static str {
    match wear {
        Wear::SilkHat => "Not found yet. Look in the chest where you set out.",
        Wear::LeatherBoots => "Not found yet. Look in a chest beside the stream.",
        Wear::BarkCloak => "Not found yet. Look in a chest right of the heart-tree.",
        Wear::LotusHat => "Not found yet. The elder leaves it once Bloom grows in the heart-tree.",
        Wear::RimeCloak => "Not found yet. The elder leaves it once Frost grows in the heart-tree.",
        _ => "Not found yet. Any enemy may leave it, and strong ones do more often.",
    }
}

/// What the region becomes if this is planted in its heart-tree.
pub fn region(seed: Seed) -> [(&'static str, String); 3] {
    match seed {
        Seed::Frost => [
            ("The forest", "The stream freezes. You can cross it anywhere, but everyone slides on it.".into()),
            ("Your Frost seed", deeper(seed)),
            ("The enemies", "Their hits slow you down.".into()),
        ],
        _ => [
            ("The forest", "Great lotuses open. They heal anyone who stands in them, enemies too.".into()),
            ("Your Bloom seed", deeper(seed)),
            ("The enemies", "When one hurts you, those around it heal.".into()),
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
        // Each one is found once, so all are rare. Those of a planted region have its colour.
        Gift::Wear(wear) => wear.grows_with().map_or(Mat::Flame, crate::magic::shade),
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
        Gift::Wear(kind) if arms.outfit.has(kind) => format!("{} (heals you)", wear(kind)),
        Gift::Wear(kind) => wear(kind).into(),
        Gift::Gear(found) => format!("{} ({})", gear(&found), rank(found.rank).to_lowercase()),
    }
}
