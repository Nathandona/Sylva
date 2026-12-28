//! What the Roots are called on the screen.

use sylva_sim::roots::{Boon, Run, Task};

/// The name of a gift and what it does, in one line or two.
pub fn boon(boon: Boon) -> [&'static str; 2] {
    match boon {
        Boon::Edge => ["Keen edge", "Every blow hurts a fifth more."],
        Boon::Glass => ["Glass", "You hurt far more, and are hurt more."],
        Boon::Momentum => ["Momentum", "Each kill adds to your blows for a while."],
        Boon::Frenzy => ["Frenzy", "Blows add up while nothing hurts you."],
        Boon::LastStand => ["Last stand", "Much stronger when close to falling."],
        Boon::Backstab => ["Blind side", "Blows from behind hurt far more."],
        Boon::Executioner => ["Executioner", "The weak fall at once. The great bleed faster."],
        Boon::Giantslayer => ["Giant slayer", "Elites, knots and guardians take more."],
        Boon::Forked => ["Forked light", "Each blow leaps to one more enemy."],
        Boon::Echo => ["Echo", "Every fourth blow strikes twice."],
        Boon::Kindling => ["Kindling", "The fallen burst into flame."],
        Boon::Brambles => ["Bramble graves", "Brambles grow where enemies fall."],
        Boon::Stars => ["Falling stars", "Every sixth blow calls fire from above."],
        Boon::Wake => ["Cinder wake", "Your rolls leave a burst behind."],
        Boon::Afterimage => ["Afterimage", "A perfect dodge freezes all around."],
        Boon::Resound => ["Resonance", "Every spell bursts a moment after."],
        Boon::Reaction => ["Chain reaction", "Reactions burst and give back sap."],
        Boon::Crown => ["Cinder crown", "Whatever comes close burns."],
        Boon::Winter => ["Winter breath", "Whatever comes close is slowed by cold."],
        Boon::Leech => ["Thirsty edge", "Your blows give back health."],
        Boon::Harvest => ["Harvest", "Each kill heals you and your friends."],
        Boon::Bark => ["Bark skin", "You take a fifth less."],
        Boon::Aegis => ["Aegis", "A skin that stops one blow grows back."],
        Boon::Spines => ["Spines", "Whoever strikes you bleeds, and feels it."],
        Boon::Phoenix => ["Phoenix seed", "When you fall, you rise again, once."],
        Boon::Gourd => ["Full gourd", "Your flasks are filled, now."],
        Boon::Dew => ["Morning dew", "A sip comes back in every room."],
        Boon::Tireless => ["Tireless", "Your breath comes back much faster."],
        Boon::Well => ["Deep well", "Spells give back part of their sap."],
        Boon::Sapstorm => ["Sap storm", "Each kill fills you with sap."],
        Boon::Swift => ["Swift as sap", "You are faster on your feet."],
        Boon::Company => ["Company", "Stronger for each friend beside you."],
    }
}

/// What the room asks, with how far along it is.
pub fn task(run: &Run, knots: usize) -> String {
    match run.task {
        Task::Clear => "Fell them all".into(),
        Task::Knots => format!("Break the knots, {knots} left"),
        Task::Hold { held } => format!("Hold the ring, {:.0}%", held / sylva_sim::roots::HOLD * 100.0),
        Task::Hunt => "Hunt the marked one".into(),
        Task::Survive { left } => format!("Stay standing, {:.0} s", left.ceil()),
        Task::Cross => "Reach the far side".into(),
        Task::Guardian => "Fell the guardian".into(),
    }
}

/// Minutes and seconds.
pub fn time(seconds: f32) -> String {
    let seconds = seconds.max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
