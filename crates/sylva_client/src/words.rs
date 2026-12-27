//! What things are called, and what they do, in plain words.

use sylva_sim::{
    spell,
    arms::{Arms, DEEPER, Gear, Knack, Rank, Seed, Temper, Weapon},
    loot::Gift,
    wear::{self, Charm, Piece, Wear},
};
use sylva_worldgen::{Biome, Mat};

pub fn seed(seed: Seed) -> &'static str {
    match seed {
        Seed::Frost => "Frost",
        Seed::Thorn => "Thorn",
        Seed::Bloom => "Bloom",
        Seed::Ember => "Ember",
        Seed::Gale => "Gale",
    }
}

pub fn effect(seed: Seed, weapon: Weapon) -> &'static str {
    match (seed, weapon) {
        (Seed::Frost, Weapon::Daggers) => "Your dash leaves ice that holds the enemies you cross.",
        (Seed::Frost, _) => "Bolts slow enemies, and roots hold them in place.",
        (Seed::Thorn, Weapon::Daggers) => "Your cuts make enemies bleed.",
        (Seed::Thorn, _) => "Bolts and roots split in three, each one weaker.",
        (Seed::Bloom, Weapon::Daggers) => "Your hits from behind win back health you just lost.",
        (Seed::Bloom, _) => "Your hits win back health you just lost, and roots leave flowers that do too.",
        (Seed::Ember, Weapon::Daggers) => "Your third cut explodes, and so do the enemies you kill.",
        (Seed::Ember, _) => "Bolts and roots explode, and hurt every enemy close by.",
        (Seed::Gale, Weapon::Daggers) => "Your third cut sends a blade of wind ahead, and your cuts throw enemies back.",
        (Seed::Gale, _) => "Bolts fly through enemies and throw them back, and roots run further.",
    }
}

/// What the spell of a seed does with the weapon in hand.
pub fn spell(seed: Seed, weapon: Weapon) -> &'static str {
    match (seed, weapon) {
        (Seed::Frost, Weapon::Daggers) => "Leap back as ice closes around you. A heavy attack shatters the frozen.",
        (Seed::Frost, _) => "Ice closes where you aim. A heavy attack shatters whoever it holds.",
        (Seed::Thorn, Weapon::Daggers) => "Dash and leave brambles behind. They slow, and make enemies bleed.",
        (Seed::Thorn, _) => "Raise a wall of brambles that slows enemies and makes them bleed.",
        (Seed::Bloom, Weapon::Daggers) => "Mark an enemy with a lotus. Hitting them heals you.",
        (Seed::Bloom, _) => "Open a great lotus that heals whoever stands in it.",
        (Seed::Ember, Weapon::Daggers) => "Stick a fire seed on an enemy, then strike their back to burst it.",
        (Seed::Ember, _) => "A fire seed falls where you aim and bursts wide.",
        (Seed::Gale, Weapon::Daggers) => "Leap high, then dive on your target and blow back those around.",
        (Seed::Gale, _) => "A whirlwind pulls enemies together. Fire sets it ablaze.",
    }
}

/// The sap a spell takes, and the key that casts it, if the seed is in the weapon.
pub fn costs(seed: Seed) -> String {
    format!("{:.0} sap", spell::cost(seed))
}

pub fn biome(biome: Biome) -> &'static str {
    match biome {
        Biome::OldForest => "Old forest",
        Biome::CloudSea => "Sea of clouds",
        Biome::RedCanyon => "Red canyon",
    }
}

/// How far from the usual a number of the rules is, so that boards always tell the truth.
fn percent(share: f32) -> String {
    format!("{:.0}%", (share - 1.0).abs() * 100.0)
}

pub fn trees(count: usize) -> String {
    if count == 1 { "one heart-tree".into() } else { format!("{count} heart-trees") }
}

/// What a seed gains once it grows in a heart-tree.
pub fn deeper(seed: Seed, trees: usize) -> String {
    let more = percent(DEEPER[trees.clamp(1, DEEPER.len() - 1)]);
    match seed {
        Seed::Frost => format!("Slows and holds {more} longer, in every weapon."),
        Seed::Bloom => format!("Heals {more} more, in every weapon."),
        Seed::Thorn => format!("Split shots hurt {more} more, and cuts bleed {more} longer."),
        Seed::Ember => format!("Explosions hurt {more} more, in every weapon."),
        Seed::Gale => format!("Throws enemies back {more} harder, in every weapon."),
    }
}

pub fn wear(wear: Wear) -> &'static str {
    match wear {
        Wear::SilkHat => "Silk hat",
        Wear::LeatherHat => "Leather hat",
        Wear::BarkHat => "Bark hat",
        Wear::LotusHat => "Lotus hat",
        Wear::CraneHat => "Crane hat",
        Wear::SilkCloak => "Silk cloak",
        Wear::LeatherCloak => "Leather cloak",
        Wear::BarkCloak => "Bark cloak",
        Wear::RimeCloak => "Rime cloak",
        Wear::CinderCloak => "Cinder cloak",
        Wear::SilkBoots => "Silk boots",
        Wear::LeatherBoots => "Leather boots",
        Wear::BarkBoots => "Bark boots",
        Wear::BriarBoots => "Briar boots",
    }
}

/// Boots come in pairs.
pub fn it(wear: Wear) -> &'static str {
    if wear.spot() == wear::Spot::Boots { "them" } else { "it" }
}

/// What it gives, then what it costs.
pub fn trade(piece: &Piece) -> [String; 2] {
    let thin = format!("Blows hurt you {} more.", percent(1.0 + wear::THIN));
    let much = much(piece.wear, piece.gain);
    match piece.wear {
        Wear::SilkHat => [format!("Your stamina comes back {much} faster."), thin],
        Wear::SilkCloak => [format!("Heavy attacks cost {much} less stamina."), thin],
        Wear::SilkBoots => [format!("Attacking slows your steps {much} less."), thin],
        Wear::LeatherHat => [format!("Right after a roll, your attack hurts {much} more."), format!("Your other attacks hurt {} less.", percent(wear::BLUNT))],
        Wear::LeatherCloak => [format!("Rolling costs {much} less stamina."), "Drinking from a flask takes half as long again.".into()],
        Wear::LeatherBoots => [format!("You roll {much} further."), "Blows throw you twice as far.".into()],
        Wear::BarkHat => [format!("Blows do not interrupt your attacks, and hurt {much} less meanwhile."), format!("Your stamina comes back {} slower.", percent(wear::STIFLED))],
        Wear::BarkCloak => [format!("Blows hurt you {much} less."), format!("You walk and run {} slower.", percent(wear::HEAVY))],
        Wear::BarkBoots => [format!("Blows push you {much} less, and you do not slide on ice."), format!("You roll {} less far.", percent(wear::SHORT))],
        Wear::LotusHat => [format!("Everything that heals you gives {much} more."), "You carry one flask less.".into()],
        Wear::RimeCloak => [format!("Whoever strikes you up close freezes for {}.", much.replace(" s", " seconds")), thin],
        Wear::BriarBoots => [format!("Enemies you roll past bleed for {}.", much.replace(" s", " seconds")), thin],
        Wear::CinderCloak => [format!("Each roll leaves an explosion behind, {much} as strong as a heavy attack."), format!("Rolling costs {} more stamina.", percent(wear::BURNING))],
        Wear::CraneHat => [format!("Your attacks reach {much} further."), "Blows throw you twice as far.".into()],
    }
}

/// What the region becomes if this is planted in its heart-tree.
/// `trees` counts this one.
pub fn region(seed: Seed, trees: usize) -> [(&'static str, String); 3] {
    match seed {
        Seed::Frost => [
            ("The land", "Water freezes. You can cross it anywhere, but everyone slides on it.".into()),
            ("Your Frost seed", deeper(seed, trees)),
            ("The enemies", "Their hits slow you down. The guardian leaves a rime cloak.".into()),
        ],
        Seed::Thorn => [
            ("The land", "Brambles rise. Whoever touches them bleeds, so lead your enemies in.".into()),
            ("Your Thorn seed", deeper(seed, trees)),
            ("The enemies", "Their hits make you bleed. The guardian leaves briar boots.".into()),
        ],
        Seed::Ember => [
            ("The land", "Fire pods grow. Touch or shoot one, and it soon explodes on everyone.".into()),
            ("Your Ember seed", deeper(seed, trees)),
            ("The enemies", "They explode shortly after they die. The guardian leaves a cinder cloak.".into()),
        ],
        Seed::Gale => [
            ("The land", "Columns of wind rise. Jump in one, and it carries you far.".into()),
            ("Your Gale seed", deeper(seed, trees)),
            ("The enemies", "Their blows throw you much further. The guardian leaves a crane hat.".into()),
        ],
        Seed::Bloom => [
            ("The land", "Great lotuses open. They heal anyone who stands in them, enemies too.".into()),
            ("Your Bloom seed", deeper(seed, trees)),
            ("The enemies", "When one hurts you, those around it heal. The guardian leaves a lotus hat.".into()),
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
        Seed::Gale => "Not found yet. Look above the clouds, behind the heart-tree.",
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

/// What sets this weapon apart from others of its power.
pub fn temper((temper, much): (Temper, u32)) -> String {
    match temper {
        Temper::Swift => format!("Attacks are {much}% faster."),
        Temper::Heavy => format!("Heavy attacks hurt {much}% more."),
        Temper::Light => format!("Attacks cost {much}% less stamina."),
        Temper::Keen => format!("The third hit in a row hurts {much}% more."),
    }
}

/// The same, to stand beside a number.
pub fn temper_short((temper, much): (Temper, u32)) -> String {
    match temper {
        Temper::Swift => format!("{much}% faster"),
        Temper::Heavy => format!("{much}% heavier"),
        Temper::Light => format!("{much}% lighter"),
        Temper::Keen => format!("{much}% keener"),
    }
}

pub fn charm(charm: Charm) -> String {
    match charm {
        Charm::Bramble => "Whoever strikes you up close bleeds.".into(),
        Charm::Dew => "Every enemy you beat gives you stamina back.".into(),
        Charm::Wind => format!("You walk and run {} faster.", percent(wear::WIND)),
        Charm::Warmth => "Cold lets go of you twice as fast.".into(),
        Charm::Shell => format!("In full health, the first blow hurts {} less.", percent(wear::SHELL)),
        Charm::Moon => format!("Fighting well draws {} more sap.", percent(wear::MOON)),
    }
}

/// In a few words, to compare.
pub fn charm_name(charm: Charm) -> &'static str {
    match charm {
        Charm::Bramble => "attackers bleed",
        Charm::Dew => "kills give stamina",
        Charm::Wind => "faster steps",
        Charm::Warmth => "less cold",
        Charm::Shell => "softer first blow",
        Charm::Moon => "more sap",
    }
}

/// To go on after another word.
pub fn lower(text: &str) -> String {
    text.chars().take(1).flat_map(char::to_lowercase).chain(text.chars().skip(1)).collect()
}

/// How rare a piece is.
pub fn piece_rank(piece: &Piece) -> Rank {
    if piece.charm.is_some() { Rank::Rare } else { Rank::Fine }
}

/// The number that tells a piece from others of its kind.
pub fn much(wear: Wear, gain: u32) -> String {
    if matches!(wear, Wear::RimeCloak | Wear::BriarBoots) { format!("{:.1} s", gain as f32 / 100.0) } else { format!("{gain}%") }
}

pub fn rank(rank: Rank) -> &'static str {
    match rank {
        Rank::Worn => "Common",
        Rank::Fine => "Fine",
        Rank::Rare => "Rare",
    }
}

fn rarity(rank: Rank) -> Mat {
    match rank {
        Rank::Worn => Mat::Flower,
        Rank::Fine => Mat::Ice,
        Rank::Rare => Mat::Flame,
    }
}

/// The light over something on the ground, by how rare it is. Seeds have their own colour.
pub fn light(gift: Gift) -> Mat {
    match gift {
        Gift::Seed(seed) => crate::magic::shade(seed),
        Gift::HeartFruit => Mat::Flame,
        Gift::HeartSeed => Mat::Sprout,
        Gift::Wear(piece) => rarity(piece_rank(&piece)),
        Gift::Gear(gear) => rarity(gear.rank),
    }
}

/// On the sign beside something that can be taken.
pub fn sign(gift: Gift, arms: &Arms) -> String {
    match gift {
        Gift::Seed(kind) if arms.found.has(kind) => format!("{} seed (heals you)", seed(kind)),
        Gift::Seed(kind) => format!("{} seed", seed(kind)),
        Gift::HeartFruit => "Heart-fruit".into(),
        Gift::HeartSeed => "Heart-seed".into(),
        Gift::Wear(piece) => {
            let name = format!("{} {}", wear(piece.wear), much(piece.wear, piece.gain));
            match arms.best(piece.wear) {
                Some(own) => format!("{name} (yours: {})", much(own.wear, own.gain)),
                None => format!("{name} ({})", rank(piece_rank(&piece)).to_lowercase()),
            }
        }
        Gift::Gear(found) => format!("{} ({})", gear(&found), rank(found.rank).to_lowercase()),
    }
}

/// What a guardian does to its ground once half beaten: what to call it, and what to do.
pub fn turned(kind: sylva_worldgen::Dweller) -> (&'static str, &'static str) {
    if kind == sylva_worldgen::Dweller::Gardener {
        ("The garden changes", "The Gardener sets out another bed. Watch the ground, and turn it against them.")
    } else if kind == sylva_worldgen::Dweller::Lion {
        ("The clouds close in", "Stay away from the rim: whoever lingers in them is eaten away.")
    } else {
        ("The elder wakes the roots", "Walls of roots turn around the clearing. Jump them, or keep ahead.")
    }
}

/// What the seed in the First Tree does to the whole world, for good.
pub fn law(seed: Seed) -> &'static str {
    match seed {
        Seed::Frost => "Ice holds longer: every enemy that is frozen or held stays so half as long again.",
        Seed::Thorn => "Thorns grow on everyone: whoever strikes you up close bleeds for it.",
        Seed::Bloom => "What falls feeds you: every enemy you beat gives a little health back.",
        Seed::Ember => "The fallen burst into fire, which only burns their own kind.",
        Seed::Gale => "Columns of wind rise in every land, and carry whoever jumps into them.",
    }
}

/// What the old stones say, one line each.
pub const CARVED: [&str; 6] = [
    "Every heart-tree was once a seed of the First Tree.",
    "Far off, a tall keeper clips the world so that no leaf is ever out of place.",
    "The keeper loved one spring so much that no other was let come.",
    "Where a seed is planted, something the keeper cut begins to grow again.",
    "Five trees in new leaf will loosen the roots around the old one.",
    "Walk towards the oldest tree, and bring more than one kind of seed.",
];
