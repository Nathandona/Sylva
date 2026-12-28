//! What things are called, and what they do, in plain words.

use sylva_sim::{
    book::Combo,
    skills::{Skill, Spell},
    mastery::{Feat, Perk},
    trials::{self, Hardship},
    reasons::{self, Prize},
    region::Regions,
    arms::{Arms, DEEPER, Gear, Knack, Rank, Seed, Seeds, Temper, Weapon},
    goal::Goal,
    loot::Gift,
    wear::{self, Charm, Piece, Wear},
};
use bevy::math::Vec2;
use sylva_worldgen::{Character, Biome, Dweller, HOME, Law, Mat, Odd, RegionId, Terrain, noise::hash};

/// What there is to do next, in plain words.
pub fn goal(goal: Goal, terrain: &Terrain) -> String {
    match goal {
        Goal::Road => "Follow the road to the great tree".into(),
        Goal::Rest => "Rest at the great tree".into(),
        Goal::Guardian => "Open the chests nearby, then beat the guardian".into(),
        Goal::Plant => "Plant the heart-seed".into(),
        Goal::Next { biome: land, way, told } => {
            let mut says = format!("Go to the next great tree: {}, {}", biome(land), heading(way));
            if let Some((region, unbeaten)) = told {
                let holds = terrain.held_seed(region).map(|held| format!("Its guardian keeps {}", seed(held.into())));
                let wanted = terrain.wanted(region).filter(|_| unbeaten).map(|it| format!("{} is wanted there", it.name));
                let more: Vec<String> = holds.into_iter().chain(wanted).collect();
                if !more.is_empty() {
                    says = format!("{says}. {}.", more.join(", and "));
                }
            }
            says
        }
    }
}

/// What an enemy is called.
pub fn dweller(kind: Dweller) -> &'static str {
    match kind {
        Dweller::Hollow => "hollow",
        Dweller::Thistle => "thistle",
        Dweller::Boulder => "boulder",
        Dweller::Crane => "crane",
        Dweller::Ram => "ram",
        Dweller::Bell => "bell",
        Dweller::Scorpion => "scorpion",
        Dweller::Lizard => "lizard",
        Dweller::Whirl => "whirl",
        _ => "creature",
    }
}

/// The one rule of someone wanted, after "a thistle that".
pub fn odd(odd: Odd) -> &'static str {
    match odd {
        Odd::Bursts => "bursts in thorns as it dies",
        Odd::Plated => "is only hurt from behind",
        Odd::Twins => "folds a double of itself",
        Odd::Thief => "steals sap with its blows",
        Odd::Venom => "leaves wounds that bleed",
        Odd::Gusty => "sweeps your shots aside",
        Odd::Shield => "holds up a shield",
        Odd::Caller => "calls others with a horn",
    }
}

/// What the wanted of a region leave, after "It leaves".
pub fn prize(prize: Prize) -> String {
    match prize {
        Prize::Wear(it) if it.spot() == wear::Spot::Boots => format!("rare {}", lower(wear(it))),
        Prize::Wear(it) => format!("a rare {}", lower(wear(it))),
        Prize::Weapon(Weapon::Daggers) => "rare daggers".into(),
        Prize::Weapon(Weapon::Sword) => "a rare sword".into(),
        Prize::Weapon(_) => "a rare staff".into(),
    }
}

/// The one thing to beware of where these live, after "Danger:".
fn danger(kind: Dweller) -> &'static str {
    match kind {
        Dweller::Hollow => "stumps that look dead until you come close.",
        Dweller::Thistle => "thistles that shoot from far off, then run.",
        Dweller::Boulder => "boulders that roll over whoever wakes them.",
        Dweller::Crane => "paper cranes that hang, then dart beak first.",
        Dweller::Ram => "cloud rams that throw you over the edge.",
        Dweller::Bell => "bells that ring gusts of wind.",
        Dweller::Scorpion => "scorpions whose sting comes late.",
        Dweller::Lizard => "lizards that burst up from under your feet.",
        Dweller::Whirl => "whirls that throw coals and sweep close.",
        Dweller::Puffball => "puffballs that leave spores hanging in the air.",
        Dweller::Shellcap => "walking caps, hard to hurt until they strike.",
        Dweller::Glimmer => "lights that are not what they seem.",
        _ => "things you have not met before.",
    }
}

/// What the map says of a region besides its name: the seed, the wanted and a danger. Each line
/// is dim or not. `told` is whether anyone has said (`Regions::tells`).
pub fn about(terrain: &Terrain, regions: &Regions, found: Seeds, id: RegionId) -> Vec<(bool, String)> {
    let mut lines = Vec::new();
    if let Some(grown) = regions.planted(id) {
        lines.push((false, format!("{} grows in its heart-tree.", seed(grown))));
    }
    if id == terrain.first_tree() {
        lines.push((true, "Every kind of enemy you have met waits here.".into()));
    }
    if let Some(best) = regions.best.get(&(id.x, id.y)) {
        lines.push((false, format!("Best trial here: {best} of {}.", trials::MOST)));
    }
    // The laws of a far land are told before anyone enters it.
    let laws = terrain.laws(id);
    lines.extend(laws.iter().map(|law| (false, decree(law).to_string())));
    if !laws.is_empty() && !regions.tamed.contains(&id) {
        lines.push((true, DECREED_PRIZE.into()));
    }
    // What nobody has told is not worth a line: the name and the way there are enough.
    if id == HOME || id == terrain.first_tree() || !regions.tells(id) {
        return lines;
    }
    if let Some(held) = terrain.held_seed(id).map(Seed::from).filter(|_| regions.planted(id).is_none()) {
        let has = if found.has(held) { ", which you have" } else { "" };
        lines.push((false, format!("Its guardian keeps {}{has}.", seed(held))));
    }
    if let Some(it) = terrain.wanted(id) {
        if !regions.hunted.contains(&id) {
            lines.push((false, format!("Wanted: {}, a {} that {}.", it.name, dweller(it.kind), odd(it.odd))));
            lines.push((false, format!("{} leaves {}.", it.name, prize(reasons::prize(terrain, id)))));
        }
    }
    let folk = terrain.character(id).map_or(&[][..], |character| character.folk());
    if let Some(kind) = folk.get((hash(id.x, terrain.seed + 960, id.y) * folk.len() as f32) as usize % folk.len().max(1)) {
        lines.push((true, format!("Danger: {}", danger(*kind))));
    }
    lines
}

/// A law of the far lands in a few words, and in one sentence.
pub fn law_name(law: Law) -> &'static str {
    match law {
        Law::Twins => "Two guardians",
        Law::Rising => "The fallen rise",
        Law::Night => "Endless night",
        Law::Thirst => "Great thirst",
        Law::Chill => "Frozen blows",
        Law::Briar => "Thorned blows",
        Law::Squall => "Windy blows",
        Law::Burst => "The fallen burst",
        Law::Still => "Short breath",
        Law::Restless => "Restless ground",
    }
}

pub fn decree(law: Law) -> &'static str {
    match law {
        Law::Twins => "Two guardians keep the heart-tree.",
        Law::Rising => "The fallen rise again unless a reaction felled them.",
        Law::Night => "It is always night, and its hunter walks.",
        Law::Thirst => "Flasks and springs heal nothing, a perfect dodge does.",
        Law::Chill => "Every enemy blow carries frost.",
        Law::Briar => "Every enemy blow carries thorns.",
        Law::Squall => "Every enemy blow carries wind.",
        Law::Burst => "The fallen burst a moment later.",
        Law::Still => "Breath only returns while you stand still.",
        Law::Restless => "In a fight, the ground rises under whoever stays put.",
    }
}

/// What a hardship of a trial is called, and what it means.
pub fn hardship(hardship: Hardship) -> [&'static str; 2] {
    match hardship {
        Hardship::OneFlask => ["One flask", "You begin with one flask."],
        Hardship::Swift => ["Swift", "The guardian strikes faster."],
        Hardship::Hurried => ["Time limit", "You have two and a half minutes."],
        Hardship::NoSpells => ["No spells", "No spell can be cast."],
        Hardship::NoHelp => ["No helping up", "Nobody can be helped up."],
        Hardship::Twin => ["Two guardians", "A second guardian comes with it."],
        Hardship::Thirst => ["Great thirst", "Flasks heal nothing, a perfect dodge does."],
        Hardship::Still => ["Short breath", "Breath only returns while you stand still."],
    }
}

/// What winning a trial of this score gives, where `best` was won before.
pub fn trial_prize(score: u8, best: u8) -> &'static str {
    if score <= best {
        "Only a score above your best gives a weapon."
    } else if score >= trials::FLAWLESS {
        "Winning gives each of you a flawless rare weapon."
    } else if score >= trials::RARE {
        "Winning gives each of you a rare weapon."
    } else {
        "Winning gives each of you a weapon."
    }
}

/// Why one goes to a land with laws.
pub const DECREED_PRIZE: &str = "Its guardian leaves a weapon at its finest.";

/// The closest of eight directions, north being towards -z.
fn heading(way: Vec2) -> &'static str {
    const AROUND: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let turn = way.x.atan2(-way.y) / std::f32::consts::FRAC_PI_4;
    AROUND[(turn.round() as i32).rem_euclid(8) as usize]
}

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
        (Seed::Frost, Weapon::Sword) => "Your parries freeze the attacker.",
        (Seed::Thorn, Weapon::Sword) => "Your shield pricks, and your heavy blows cause bleeding.",
        (Seed::Bloom, Weapon::Sword) => "Your parries win back health you just lost.",
        (Seed::Ember, Weapon::Sword) => "Your third cut explodes, and your riposte and bash leave fire.",
        (Seed::Gale, Weapon::Sword) => "Your blows and your shield throw enemies back.",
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

/// What a spell does with the weapon in hand.
pub fn spell(spell: Spell, weapon: Weapon) -> &'static str {
    if spell.taught_by().is_some() {
        return learnt(spell, weapon);
    }
    match (spell.seed(), weapon) {
        (Seed::Frost, Weapon::Sword) => "Strike the ground with your shield: ice fans out and freezes. A heavy attack shatters.",
        (Seed::Thorn, Weapon::Sword) => "A ring of brambles springs up around you. They slow, and make enemies bleed.",
        (Seed::Bloom, Weapon::Sword) => "A lotus opens on your shield: it covers all sides, and what it stops heals you.",
        (Seed::Ember, Weapon::Sword) => "Charge behind your shield, through enemies, and leave fire where you stop.",
        (Seed::Gale, Weapon::Sword) => "One great sweep all around that throws everyone back.",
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

fn learnt(spell: Spell, weapon: Weapon) -> &'static str {
    match (spell, weapon) {
        (Spell::Swarm, Weapon::Sword) => "Petals fly to the three most wounded heroes and heal them. Each one then stops the next blow.",
        (Spell::Swarm, Weapon::Daggers) => "Petals fly to the three most wounded heroes and heal them. They run faster for a moment.",
        (Spell::Swarm, _) => "Petals fly to the three most wounded heroes and heal them. Then they jump once more.",
        (Spell::Sleeping, Weapon::Sword) => "A flower opens around you at once and puts enemies to sleep. The blow that wakes one hurts more.",
        (Spell::Sleeping, Weapon::Daggers) => "Leap back and leave a bud that puts enemies to sleep. The blow that wakes one hurts more.",
        (Spell::Sleeping, _) => "A bud opens where you aim and puts enemies to sleep. The blow that wakes one hurts more.",
        (Spell::Cinders, Weapon::Sword) => "A ring of ground burns around you. It sets alight whatever stands in it.",
        (Spell::Cinders, Weapon::Daggers) => "The ground burns behind your steps for a while. It sets alight whatever stands in it.",
        (Spell::Cinders, _) => "A line of ground burns ahead of you. It sets alight whatever stands in it.",
        (Spell::Meteor, Weapon::Sword) => "Leap, and come down with a falling rock. It spares you.",
        (Spell::Meteor, Weapon::Daggers) => "A rock falls on the enemy you aim at and follows it. It burns you too if you stay close.",
        (Spell::Meteor, _) => "A great rock falls where you aim. It burns you too if you stay close.",
        (Spell::Hail, Weapon::Sword) => "Hail falls in a fan before you. Every third stone on an enemy freezes it.",
        (Spell::Hail, Weapon::Daggers) => "Hail falls around you and goes where you go. Every third stone on an enemy freezes it.",
        (Spell::Hail, _) => "Hail falls where you aim. Every third stone on an enemy freezes it.",
        (Spell::Double, Weapon::Sword) => "A sturdy statue of you stands at your side and draws enemies. It freezes those near as it bursts.",
        (Spell::Double, Weapon::Daggers) => "Leave a statue where you stood and pass unseen for a moment. It freezes those near as it bursts.",
        (Spell::Double, _) => "A statue of you stands where you aim and draws enemies. It freezes those near as it bursts.",
        (Spell::Bark, Weapon::Sword) => "Bark covers you and the friends close by, and blows hurt less. Whoever strikes you bleeds.",
        (Spell::Bark, Weapon::Daggers) => "Bark covers you for a moment and stops the first blow whole. Whoever strikes you bleeds.",
        (Spell::Bark, _) => "Bark covers you and the friend you look at, and blows hurt less. Whoever strikes bleeds.",
        (Spell::Roots, Weapon::Sword) => "Roots drag up to four enemies to your feet and hold them.",
        (Spell::Roots, Weapon::Daggers) => "Roots pull you to your target and hold up to four enemies around it.",
        (Spell::Roots, _) => "Roots pull up to four enemies together where you aim, and hold them.",
        (Spell::Step, Weapon::Sword) => "Cross 8 metres untouched, through everyone. Those you cross are thrown aside.",
        (Spell::Step, Weapon::Daggers) => "Cross up to 8 metres untouched and end behind your target.",
        (Spell::Step, _) => "Cross 8 metres untouched, through everyone. A little whirlwind stays where you were.",
        (Spell::Updraft, Weapon::Sword) => "Air rises around you and holds enemies up. Jump in it to ride up and glide.",
        (Spell::Updraft, Weapon::Daggers) => "You rise first in a column of air, and your next dive hurts half as much again.",
        (Spell::Updraft, _) => "Air rises where you aim and holds enemies up. Any hero can jump in it and glide.",
        _ => "",
    }
}

pub fn spell_name(spell: Spell) -> &'static str {
    match spell {
        Spell::Frost => "Ice prison",
        Spell::Thorn => "Brambles",
        Spell::Bloom => "Lotus",
        Spell::Ember => "Fire seed",
        Spell::Gale => "Whirlwind",
        Spell::Swarm => "Swarm of petals",
        Spell::Sleeping => "Sleeping flower",
        Spell::Cinders => "Trail of cinders",
        Spell::Meteor => "Meteor",
        Spell::Hail => "Hail",
        Spell::Double => "Ice double",
        Spell::Bark => "Skin of bark",
        Spell::Roots => "Grasping roots",
        Spell::Step => "Step of wind",
        Spell::Updraft => "Updraft",
    }
}

pub fn skill(skill: Skill) -> &'static str {
    match skill {
        Skill::DeepRoots => "Deep roots",
        Skill::WidePetals => "Wide petals",
        Skill::MorningDew => "Morning dew",
        Skill::KindHands => "Kind hands",
        Skill::Overflow => "Overflow",
        Skill::DrowsyPollen => "Drowsy pollen",
        Skill::SharedSap => "Shared sap",
        Skill::SecondBloom => "Second bloom",
        Skill::SwarmOfPetals => spell_name(Spell::Swarm),
        Skill::SleepingFlower => spell_name(Spell::Sleeping),
        Skill::SecondSpring => "Second spring",
        Skill::BloodLotus => "Blood lotus",
        Skill::WhiteHeat => "White heat",
        Skill::WideFire => "Wide fire",
        Skill::DryWood => "Dry wood",
        Skill::HotGround => "Embers",
        Skill::Chain => "Chain",
        Skill::Tinder => "Tinder",
        Skill::Sparks => "Sparks",
        Skill::Fever => "Fever",
        Skill::TrailOfCinders => spell_name(Spell::Cinders),
        Skill::Meteor => spell_name(Spell::Meteor),
        Skill::GlassHeart => "Glass heart",
        Skill::EndlessFuse => "Endless fuse",
        Skill::LongWinter => "Long winter",
        Skill::WideWinter => "Wide winter",
        Skill::ClearWater => "Clear water",
        Skill::ColdSkin => "Cold skin",
        Skill::Brittle => "Brittle",
        Skill::SpreadingCold => "Spreading cold",
        Skill::ThinIce => "Thin ice",
        Skill::Patience => "Patience",
        Skill::Hail => spell_name(Spell::Hail),
        Skill::IceDouble => spell_name(Spell::Double),
        Skill::AbsoluteZero => "Absolute zero",
        Skill::IceBilliards => "Ice billiards",
        Skill::LongThorns => "Long thorns",
        Skill::OldBrambles => "Old brambles",
        Skill::RichSoil => "Rich soil",
        Skill::Bark => "Bark",
        Skill::HungryBrambles => "Hungry brambles",
        Skill::Provoke => "Provoke",
        Skill::Hooks => "Hooks",
        Skill::Hedge => "Hedge",
        Skill::SkinOfBark => spell_name(Spell::Bark),
        Skill::GraspingRoots => spell_name(Spell::Roots),
        Skill::PunchingBag => "Punching bag",
        Skill::OldOak => "Old oak",
        Skill::StrongWind => "Strong wind",
        Skill::LightFeet => "Light feet",
        Skill::ThinAir => "Thin air",
        Skill::WideWind => "Wide wind",
        Skill::Slipstream => "Slipstream",
        Skill::Tailwind => "Tailwind",
        Skill::HardWalls => "Hard walls",
        Skill::CarriedFire => "Carried fire",
        Skill::StepOfWind => spell_name(Spell::Step),
        Skill::Updraft => spell_name(Spell::Updraft),
        Skill::Storm => "Storm",
        Skill::EyeOfStorm => "Eye of the storm",
    }
}

/// What a skill does, with the weapon in hand for those that are spells.
pub fn lesson(skill: Skill, weapon: Weapon) -> &'static str {
    if let Some(taught) = skill.teaches() {
        return spell(taught, weapon);
    }
    match skill {
        Skill::DeepRoots => "Bloom spells heal a quarter more.",
        Skill::WidePetals => "Bloom spells reach a quarter wider and last a quarter longer.",
        Skill::MorningDew => "Bloom spells cost 10 less sap.",
        Skill::KindHands => "You help a friend up in half the time. They rise with twice the health.",
        Skill::Overflow => "What heals beyond full health becomes a skin of petals. It holds up to 30 for 8 seconds.",
        Skill::DrowsyPollen => "Enemies your Bloom spells touch hit 20% weaker for 4 seconds.",
        Skill::SharedSap => "A friend your spell heals gains 15 sap, once a cast. Alone, you gain it.",
        Skill::SecondBloom => "Casting any spell heals the most wounded hero near you by 12.",
        Skill::SecondSpring => "A hero who falls near you, or you, rises at once with half their health. Once every two minutes.",
        Skill::BloodLotus => "What your spells heal also hurts the nearest enemy by as much.",
        Skill::WhiteHeat => "Ember spells hurt 15% more.",
        Skill::WideFire => "The explosions of your spells reach 20% wider.",
        Skill::DryWood => "Ember spells cost 10 less sap.",
        Skill::HotGround => "The explosions of your spells leave hot ground for 3 seconds.",
        Skill::Chain => "An enemy your spells kill explodes, and that can kill as well.",
        Skill::Tinder => "Setting a bleeding enemy alight gives three times the rest of the bleeding at once.",
        Skill::Sparks => "The explosions of your spells throw three sparks that burst.",
        Skill::Fever => "Under 35% health your Ember spells hurt half as much again.",
        Skill::GlassHeart => "Everything you do hurts 40% more. Your health is a third lower.",
        Skill::EndlessFuse => "An explosion that catches three enemies, or a tough one twice, gives back 30 sap.",
        Skill::LongWinter => "What you hold or slow stays so a fifth longer.",
        Skill::WideWinter => "Frost spells reach 20% wider.",
        Skill::ClearWater => "Frost spells cost 10 less sap.",
        Skill::ColdSkin => "For 4 seconds after a Frost spell, blows hurt you 15% less.",
        Skill::Brittle => "Whoever you freeze suffers 20% more from everyone.",
        Skill::SpreadingCold => "Shattering one freezes those close by for a moment. That does not spread again.",
        Skill::ThinIce => "Frost spells leave ice for 5 seconds. Enemies are slower on it and heroes faster.",
        Skill::Patience => "The tough stay frozen half as long again, at most 1.2 seconds, and lose balance meanwhile.",
        Skill::AbsoluteZero => "A perfect dodge or a parry freezes everyone close to you. Once every 8 seconds.",
        Skill::IceBilliards => "The frozen slide when thrown. Whoever they strike is hurt, freezes and slides on.",
        Skill::LongThorns => "Your bleeding hurts 25% more.",
        Skill::OldBrambles => "Your brambles stand 2 seconds longer and are a quarter longer.",
        Skill::RichSoil => "Thorn spells cost 10 less sap.",
        Skill::Bark => "Near your own brambles, blows hurt you 15% less.",
        Skill::HungryBrambles => "A tenth of what your bleeding hurts comes back to you as health.",
        Skill::Provoke => "Whoever touches your brambles hunts you for 3 seconds.",
        Skill::Hooks => "Whoever leaves your brambles is pulled back, once.",
        Skill::Hedge => "Heroes near your brambles suffer 15% less.",
        Skill::PunchingBag => "Half of what you suffer is stored. Your next heavy attack gives it back three times to all around.",
        Skill::OldOak => "A quarter of what friends near you suffer goes to you. You have 40 more health.",
        Skill::StrongWind => "You throw enemies a quarter harder.",
        Skill::LightFeet => "You run 10% faster for 4 seconds after a Gale spell.",
        Skill::ThinAir => "Gale spells cost 10 less sap.",
        Skill::WideWind => "Gale spells reach 20% wider.",
        Skill::Slipstream => "After a Gale spell you and friends close by run faster, and their next roll is free.",
        Skill::Tailwind => "After a Gale spell your next two rolls cost nothing.",
        Skill::HardWalls => "An enemy thrown against something is hurt three times as much and stunned longer.",
        Skill::CarriedFire => "What your Gale spells touch passes its cold, fire and bleeding to the others they touch.",
        Skill::Storm => "Every fifth hit in a row sends a blade of wind through everything ahead.",
        Skill::EyeOfStorm => "With two enemies close, you attack a quarter faster and rolls cost half.",
        _ => "",
    }
}

/// The sap a spell takes with these skills.
pub fn combo(combo: Combo) -> &'static str {
    match combo {
        Combo::Bomb => "The Bomb",
        Combo::Vampire => "Vampire",
        Combo::Coward => "Immortal coward",
        Combo::Billiards => "Ice billiards",
        Combo::PunchingBag => "Punching bag",
        Combo::MeteorShower => "Meteor shower",
        Combo::Nightmare => "The Gardener's nightmare",
        Combo::WinterGarden => "Winter garden",
        Combo::Avalanche => "Avalanche",
        Combo::Thornstorm => "Thorn storm",
        Combo::Snowglobe => "Snow globe",
        Combo::BorrowedWings => "Borrowed wings",
    }
}

/// What was done, told once it was.
pub fn done(combo: Combo) -> &'static str {
    match combo {
        Combo::Bomb => "Four enemies pulled together, then caught by one explosion.",
        Combo::Vampire => "100 health won back in 10 seconds from bleeding and Blood lotus.",
        Combo::Coward => "Raised by Second spring after 5 seconds untouched.",
        Combo::Billiards => "One frozen enemy set off three others.",
        Combo::PunchingBag => "300 given back in one blow.",
        Combo::MeteorShower => "Two heroes' meteors struck one enemy within 2 seconds.",
        Combo::Nightmare => "The Gardener's balance broken by a reaction.",
        Combo::WinterGarden => "An enemy cut by one hero's brambles, shattered by another.",
        Combo::Avalanche => "One hero's ice thrown into something by another's wind.",
        Combo::Thornstorm => "A whirlwind held three enemies bleeding from a friend's thorns.",
        Combo::Snowglobe => "Hail on an enemy hanging in another hero's column of air.",
        Combo::BorrowedWings => "A glide on another hero's column of air.",
    }
}

/// Who was there when it was done.
pub fn with(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("With {one}"),
        [first @ .., last] => format!("With {} and {last}", first.join(", ")),
    }
}

pub fn costs(spell: Spell, taken: u64) -> String {
    format!("{:.0} sap", spell.cost(taken))
}

pub fn biome(biome: Biome) -> &'static str {
    match biome {
        Biome::OldForest => "Old forest",
        Biome::CloudSea => "Sea of clouds",
        Biome::RedCanyon => "Red canyon",
        Biome::Hollow => "Mushroom hollow",
    }
}

/// The name of a region, by its character. The First Tree has none.
pub fn land(character: Option<Character>) -> &'static str {
    match character {
        None => "The First Tree",
        Some(Character::OldWood) => "Old forest",
        Some(Character::BambooValley) => "Bamboo valley",
        Some(Character::Lakes) => "Land of lakes",
        Some(Character::GiantRoots) => "Giant roots",
        Some(Character::Marsh) => "Misty marsh",
        Some(Character::Ruins) => "Overgrown ruins",
        Some(Character::WindyIsles) => "Windy isles",
        Some(Character::StoneArches) => "Stone arches",
        Some(Character::DrownedTemple) => "Drowned temple",
        Some(Character::WhiteFields) => "White fields",
        Some(Character::Mesas) => "Red mesas",
        Some(Character::DeepGorge) => "Deep gorge",
        Some(Character::SaltFlats) => "Salt flats",
        Some(Character::Pillars) => "Stone pillars",
        Some(Character::Oasis) => "Oasis",
        Some(Character::Caps) => "Great caps",
        Some(Character::Pools) => "Lantern pools",
        Some(Character::Coral) => "Coral terraces",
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

pub const GIVE: &str = "Which seed will you give?";
pub const OFFER: &str = "A friend planted this tree. Your seed grows for you alone, and the land stays as it is.";

pub fn confirm_grow(seed: Seed, giving: bool) -> String {
    if giving { format!("Give {}", self::seed(seed)) } else { format!("Plant {} for good", self::seed(seed)) }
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
        Seed::Frost => "A chest or a guardian keeps it: a heart-tree where you rest tells which.",
        Seed::Thorn => "A chest or a guardian keeps it: read a waystone to learn which.",
        Seed::Bloom => "A guardian keeps it: a heart-tree where you rest tells which.",
        Seed::Ember => "A chest or a guardian keeps it: your map tells what you have learned.",
        Seed::Gale => "Guardians above the clouds often keep it.",
    }
}

pub fn kind(weapon: Weapon) -> &'static str {
    match weapon {
        Weapon::Daggers => "daggers",
        Weapon::Sword => "sword",
        _ => "staff",
    }
}

pub fn gear(gear: &Gear) -> String {
    let first = match (gear.rank, gear.knack) {
        (Rank::Worn, _) => "Worn",
        (_, Some(Knack::Winter)) => "Winter",
        (_, Some(Knack::Reaper)) => "Reaper",
        (_, Some(Knack::Spring)) => "Spring",
        (_, Some(Knack::Harvest)) => "Harvest",
        (_, Some(Knack::Breath)) => "Feather",
        (_, Some(Knack::Rime)) => "Rime",
        (_, Some(Knack::Barbed)) => "Briar",
        (_, Some(Knack::Nectar)) => "Lotus",
        (_, Some(Knack::Sunder)) => "Cinder",
        (_, Some(Knack::Squall)) => "Crane",
        _ => "Carved",
    };
    format!("{first} {}", kind(gear.kind))
}

pub fn knack(knack: Knack) -> &'static str {
    match knack {
        Knack::Winter => "The third hit in a row freezes the enemy.",
        Knack::Reaper => "Hurts much more once an enemy is nearly dead.",
        Knack::Spring => "Charged attacks and parries come more easily.",
        Knack::Harvest => "Every enemy you beat gives you health back.",
        Knack::Breath => "Attacks cost half as much stamina.",
        Knack::Rime => "Heavy attacks freeze the enemy where it stands.",
        Knack::Barbed => "The third hit in a row makes the enemy bleed.",
        Knack::Nectar => "The third hit in a row gives you health back.",
        Knack::Sunder => "Hurts much more an enemy whose balance is broken.",
        Knack::Squall => "The third hit in a row throws the enemy back.",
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

/// One thing that changes from what the hero is to what they would be, and whether it is for the
/// better. The numbers come from the rules, so that the bag cannot tell anything else.
pub fn differences(now: &Arms, then: &Arms) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let (old, new) = (&now.gear, &then.gear);
    if old != new {
        let gap = new.power as i32 - old.power as i32;
        if gap != 0 {
            out.push((gap > 0, format!("Power {}, {} {}", new.power, gap.abs(), if gap > 0 { "more" } else { "less" })));
        }
        let gap = new.slots as i32 - old.slots as i32;
        if gap != 0 {
            out.push((gap > 0, format!("Holds {}, {} {}", if new.slots == 1 { "1 seed".into() } else { format!("{} seeds", new.slots) }, gap.abs(), if gap > 0 { "more" } else { "less" })));
        }
        match (old.temper, new.temper) {
            (Some((was, much)), Some((is, more))) if was == is => {
                if more != much {
                    out.push((more > much, format!("{}, was {much}%", temper((is, more)).trim_end_matches('.'))));
                }
            }
            (was, is) => {
                out.extend(is.map(|is| (true, temper(is).trim_end_matches('.').to_string())));
                out.extend(was.map(|was| (false, format!("No longer {}", temper_short(was)))));
            }
        }
        if old.knack != new.knack {
            out.extend(new.knack.map(|is| (true, knack(is).trim_end_matches('.').to_string())));
            out.extend(old.knack.map(|_| (false, "You lose what yours does besides".to_string())));
        }
        let out_of_it = now.planted().count().saturating_sub(then.planted().count());
        if out_of_it > 0 {
            out.push((false, format!("{} of your seeds would come out", out_of_it)));
        }
    }
    outfits(now, then, &mut out);
    out
}

fn outfits(now: &Arms, then: &Arms, out: &mut Vec<(bool, String)>) {
    let (a, b) = (&now.outfit, &then.outfit);
    if a == b {
        return;
    }
    // A number of the rules before and after, whether more of it is good, and what to say of each way.
    let mut share = |was: f32, is: f32, more_is_good: bool, more: &str, less: &str| {
        let much = if was == 0.0 { 0.0 } else { ((is / was - 1.0) * 100.0).round() };
        if much != 0.0 {
            out.push(((much > 0.0) == more_is_good, (if much > 0.0 { more } else { less }).replace("{}", &format!("{:.0}%", much.abs()))));
        }
    };
    share(a.feels(false, false), b.feels(false, false), false, "Blows hurt you {} more", "Blows hurt you {} less");
    let steady = |wears: &sylva_sim::wear::Outfit| wears.feels(false, true) / wears.feels(false, false);
    share(steady(a), steady(b), false, "Blows mid attack hurt {} more", "Blows mid attack hurt {} less");
    share(a.rolls_for(), b.rolls_for(), false, "Rolls cost {} more", "Rolls cost {} less");
    share(a.rolls(), b.rolls(), true, "You roll {} further", "You roll {} less far");
    share(a.breath(), b.breath(), true, "Stamina comes back {} faster", "Stamina comes back {} slower");
    share(a.effort(true), b.effort(true), false, "Heavy attacks cost {} more", "Heavy attacks cost {} less");
    share(a.pace(), b.pace(), true, "You walk and run {} faster", "You walk and run {} slower");
    share(a.glides(0.3), b.glides(0.3), true, "You move {} more in attacks", "You move {} less in attacks");
    share(a.thrown(), b.thrown(), false, "Blows throw you {} further", "Blows throw you {} less far");
    share(a.hits(true), b.hits(true), true, "After a roll you hit {} harder", "After a roll you hit {} softer");
    share(a.hits(false), b.hits(false), true, "Other attacks hurt {} more", "Other attacks hurt {} less");
    share(a.reaches(), b.reaches(), true, "Attacks reach {} further", "Attacks reach {} less far");
    share(a.drinks(), b.drinks(), true, "Healing gives {} more", "Healing gives {} less");
    share(a.sips(), b.sips(), false, "Drinking takes {} longer", "Drinking takes {} less time");
    share(a.draws(), b.draws(), true, "You draw {} more sap", "You draw {} less sap");
    let flasks = b.fewer_flasks() as i32 - a.fewer_flasks() as i32;
    if flasks != 0 {
        out.push((flasks < 0, format!("You carry {} flask {}", flasks.abs(), if flasks > 0 { "less" } else { "more" })));
    }
    // What a piece does to others, which is told as long as it lasts.
    let mut lasts = |was: f32, is: f32, says: &str| {
        if is != was {
            out.push((is > was, if is > 0.0 { says.replace("{}", &format!("{is:.1} s")) } else { format!("No longer: {}", lower(says.split(" {}").next().unwrap_or(says))) }));
        }
    };
    lasts(a.freezes(), b.freezes(), "Close attackers freeze for {}");
    lasts(a.tears(), b.tears(), "Those you roll past bleed for {}");
    let fire = (a.scorches(), b.scorches());
    if fire.0 != fire.1 {
        out.push((fire.1 > fire.0, if fire.1 > 0.0 { format!("Rolls leave fire, {:.0}% of a heavy hit", fire.1 * 100.0) } else { "Rolls leave no fire".into() }));
    }
    // The charms that no number above speaks of.
    for one in [Charm::Bramble, Charm::Dew, Charm::Warmth, Charm::Shell] {
        match (a.charmed(one), b.charmed(one)) {
            (false, true) => out.push((true, format!("Charm: {}", charm_name(one)))),
            (true, false) => out.push((false, format!("Charm lost: {}", charm_name(one)))),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_sim::wear::Outfit;

    fn said(now: &Arms, then: &Arms) -> Vec<(bool, String)> {
        differences(now, then)
    }

    #[test]
    fn a_weapon_is_compared_line_by_line() {
        let mut now = Arms::hero();
        now.gear.temper = Some((Temper::Swift, 9));
        let mut then = now.clone();
        then.gear = Gear { power: 19, slots: 2, temper: Some((Temper::Heavy, 27)), rank: Rank::Fine, ..now.gear };
        let lines = said(&now, &then);
        let has = |better: bool, line: &str| assert!(lines.contains(&(better, line.into())), "{line} is not in {lines:?}");
        has(true, "Power 19, 9 more");
        has(true, "Holds 2 seeds, 1 more");
        has(true, "Heavy attacks hurt 27% more");
        has(false, "No longer 9% faster");
        assert!(said(&now, &now).is_empty());
    }

    #[test]
    fn clothes_are_compared_by_what_the_rules_give() {
        let now = Arms::hero();
        let mut then = now.clone();
        then.outfit.put(Piece { gain: 25, ..Piece::plain(Wear::LeatherCloak) });
        then.outfit.put(Piece::plain(Wear::SilkHat));
        let lines = said(&now, &then);
        let has = |better: bool, line: &str| assert!(lines.contains(&(better, line.into())), "{line} is not in {lines:?}");
        has(true, "Rolls cost 25% less");
        has(false, "Blows hurt you 15% more");
        has(false, "Drinking takes 50% longer");
        // The same the other way around.
        assert!(said(&then, &now).contains(&(false, "Rolls cost 33% more".into())));
        assert_eq!(then.outfit.rolls_for(), 0.75);
        assert_eq!(Outfit::default().feels(false, false) * 1.15, then.outfit.feels(false, false));
    }
}

/// What a feat asks.
pub fn feat(feat: Feat) -> &'static str {
    match feat {
        Feat::Return => "Send back three shots in one fight",
        Feat::React => "Set off three reactions in one fight",
        Feat::Three => "Hit three enemies with one spell or heavy blow",
        Feat::Untouched | Feat::Ghost => "Fell an elite or a guardian without a wound",
        Feat::Slip => "Slip ten blows with perfect dodges",
        Feat::Backs => "Strike five backs without being hit",
        Feat::Cross => "Cross two enemies with one dash",
        Feat::Parries => "Parry three times in one fight",
        Feat::Answer => "Fell a tough enemy with a riposte or a bash",
        Feat::Wall => "Stop ten blows in one fight, guard unbroken",
        Feat::Giant => "Parry a guardian",
    }
}

/// What a change of mastery does, in the few words a button holds.
pub fn perk(perk: Perk) -> &'static str {
    match perk {
        Perk::Burst => "Shots sent back burst",
        Perk::Mend => "Sending a shot back heals",
        Perk::SapBack => "Reactions give back sap",
        Perk::Breathe => "Reactions fill your stamina",
        Perk::Pierce => "Great bolts fly through",
        Perk::Rooted => "Roots hold the first they catch",
        Perk::Steadfast => "Blows do not stop your spells",
        Perk::Primed => "Perfect dodge: great bolt next",
        Perk::SlipBreath => "Perfect dodges cost no stamina",
        Perk::SlipBack => "Next blow after one is a backstab",
        Perk::BackBleed => "Backstabs cause bleeding",
        Perk::BackBreath => "Backstabs give back stamina",
        Perk::FreeDash => "A dash that crosses is free",
        Perk::DashWind => "Your dash looses a wind blade",
        Perk::AnyRoll => "Roll out of any swing",
        Perk::Harvest => "A kill fills your stamina",
        Perk::Reparry => "Parry again at once",
        Perk::ParryWave => "Parries knock all around back",
        Perk::Whirl => "Your riposte sweeps all around",
        Perk::Leap => "Your riposte leaps far",
        Perk::AllSides => "Your guard covers all sides",
        Perk::Stride => "Walk freely behind the shield",
        Perk::BashOpens => "Your bash leaves them open",
        Perk::ParryMends => "Parries heal recent wounds",
    }
}

/// Names offered to a new hero.
pub const NAMES: [&str; 12] = ["Wren", "Moss", "Ash", "Fern", "Sorrel", "Linden", "Teasel", "Alder", "Juniper", "Thrush", "Hazel", "Rowan"];

/// One sentence for each way a visit can end or fail.
pub fn lost(loss: sylva_net::Loss) -> &'static str {
    use sylva_net::Loss;
    match loss {
        Loss::NoAnswer => "Nobody answered there.",
        Loss::Full => "That world is full, or your hero is in it already.",
        Loss::Version => "You and your friend need the same version of Sylva.",
        Loss::Ended => "Your friend closed the world.",
        Loss::Cut => "The connection was lost.",
    }
}
