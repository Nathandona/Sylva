//! What someone fights with. The weapon decides the attacks, seeds planted in it change them.
//!
//! To add a weapon: a `Weapon`, its line in `Weapon::attack`, and a `Blow` for each new `Attack`.
//! Seeds act where a blow lands or takes shape, so they work with every weapon.

use bevy_ecs::prelude::*;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    /// The mage's.
    Staff,
    /// The assassin's: a pair.
    Daggers,
    /// The hollow's.
    Claws,
    /// The thistle's.
    Thorns,
    /// The boulder's: all of itself.
    Stone,
    /// The elder's.
    Elder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seed {
    /// Slows, and holds in place.
    Frost,
    /// Splits in three.
    Thorn,
    /// Gives health back.
    Bloom,
}

impl Seed {
    pub const ALL: [Seed; 3] = [Seed::Frost, Seed::Thorn, Seed::Bloom];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seeds([bool; Seed::ALL.len()]);

impl Seeds {
    pub fn has(self, seed: Seed) -> bool {
        self.0[seed as usize]
    }

    pub fn toggle(&mut self, seed: Seed) {
        self.0[seed as usize] ^= true;
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Arms {
    pub weapon: Weapon,
    /// Seeds planted in it, among those found.
    pub seeds: Seeds,
    pub found: Seeds,
    /// Left at the heart-tree, where the two can be swapped.
    pub other: Option<Weapon>,
}

impl Arms {
    pub fn new(weapon: Weapon) -> Self {
        Self { weapon, seeds: Seeds::default(), found: Seeds::default(), other: None }
    }

    /// What a hero sets out with.
    pub fn hero() -> Self {
        Self { other: Some(Weapon::Daggers), ..Self::new(Weapon::Staff) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Seeds of light, one after the other. The third is larger.
    Bolt,
    SecondBolt,
    GreatBolt,
    /// Staff swept around, to push back who comes too close.
    Push,
    /// Roots that run through the ground. Longer when charged.
    Roots,
    /// Two quick cuts, one from each side, then both blades at once.
    Slash,
    BackSlash,
    CrossCut,
    /// Straight through the enemy, untouchable, to come out behind them. Further when charged.
    Dash,
    /// The hollow's swipe.
    Claw,
    /// One thorn, slow enough to be seen coming.
    Spit,
    /// A long roll, straight ahead. Trees stop it.
    Tumble,
    /// The elder's swipe, and the roots it wakes all around.
    GreatClaw,
    Quake,
}

/// What an attack does once it is let go.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Touches everyone within `reach` metres and `half` of an angle, in radians.
    Arc { reach: f32, half: f32 },
    /// Flies `range` metres.
    Shot { range: f32, speed: f32 },
    /// Runs `short` metres through the ground, or `long` when charged.
    Roots { short: f32, long: f32, speed: f32 },
}

/// Times in seconds, speeds in metres per second.
pub struct Blow {
    pub windup: f32,
    pub strike: f32,
    pub recover: f32,
    pub shape: Shape,
    pub damage: f32,
    pub shove: f32,
    /// Speed of the step forward while striking.
    pub lunge: f32,
    /// Share of walking speed left while attacking.
    pub glide: f32,
    pub stamina: f32,
    pub freeze: f32,
    /// Makes the victim flinch.
    pub staggers: bool,
    /// Nothing stands firm against it.
    pub breaks: bool,
    /// Seconds it can be held back to grow. At most it hurts this much more: `CHARGED`.
    pub charge: f32,
}

pub const CHARGED: f32 = 1.2;

impl Weapon {
    /// `step` counts the light attacks of a chain. `close` when an enemy is within arm's reach.
    pub fn attack(self, heavy: bool, step: u8, close: bool) -> Attack {
        match (self, heavy) {
            (Weapon::Claws, _) => Attack::Claw,
            (Weapon::Thorns, _) => Attack::Spit,
            (Weapon::Stone, _) => Attack::Tumble,
            (Weapon::Elder, false) => Attack::GreatClaw,
            (Weapon::Elder, true) => Attack::Quake,
            (Weapon::Daggers, true) => Attack::Dash,
            (Weapon::Daggers, false) => [Attack::Slash, Attack::BackSlash, Attack::CrossCut][step as usize % 3],
            (Weapon::Staff, true) => Attack::Roots,
            (Weapon::Staff, false) if close => Attack::Push,
            (Weapon::Staff, false) => [Attack::Bolt, Attack::SecondBolt, Attack::GreatBolt][step as usize % 3],
        }
    }
}

impl Attack {
    #[rustfmt::skip]
    pub fn blow(self) -> &'static Blow {
        const RANGE: f32 = 10.0;
        match self {
            Attack::Bolt => &Blow {
                windup: 0.15, strike: 0.08, recover: 0.24, shape: Shape::Shot { range: RANGE, speed: 17.0 }, damage: 7.0,
                shove: 1.2, lunge: 0.0, glide: 0.6, stamina: 7.0, freeze: 0.03, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::SecondBolt => &Blow {
                windup: 0.13, strike: 0.08, recover: 0.24, shape: Shape::Shot { range: RANGE, speed: 17.0 }, damage: 7.0,
                shove: 1.2, lunge: 0.0, glide: 0.6, stamina: 7.0, freeze: 0.03, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::GreatBolt => &Blow {
                windup: 0.28, strike: 0.10, recover: 0.40, shape: Shape::Shot { range: RANGE, speed: 15.0 }, damage: 14.0,
                shove: 5.0, lunge: 0.0, glide: 0.35, stamina: 11.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Push => &Blow {
                windup: 0.14, strike: 0.12, recover: 0.26, shape: Shape::Arc { reach: 2.2, half: 1.4 }, damage: 6.0,
                shove: 13.0, lunge: 1.5, glide: 0.0, stamina: 10.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Roots => &Blow {
                windup: 0.34, strike: 0.10, recover: 0.42, shape: Shape::Roots { short: 5.0, long: 9.0, speed: 17.0 }, damage: 20.0,
                shove: 5.0, lunge: 0.0, glide: 0.3, stamina: 28.0, freeze: 0.09, staggers: true, breaks: true, charge: 0.9,
            },
            Attack::Slash | Attack::BackSlash => &Blow {
                windup: 0.09, strike: 0.10, recover: 0.17, shape: Shape::Arc { reach: 1.7, half: 1.2 }, damage: 7.0,
                shove: 0.6, lunge: 6.0, glide: 0.5, stamina: 5.0, freeze: 0.035, staggers: false, breaks: false, charge: 0.0,
            },
            Attack::CrossCut => &Blow {
                windup: 0.17, strike: 0.11, recover: 0.30, shape: Shape::Arc { reach: 1.9, half: 1.3 }, damage: 14.0,
                shove: 3.5, lunge: 9.0, glide: 0.3, stamina: 8.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Dash => &Blow {
                windup: 0.16, strike: 0.17, recover: 0.28, shape: Shape::Arc { reach: 0.9, half: PI }, damage: 14.0,
                shove: 0.0, lunge: 24.0, glide: 0.3, stamina: 24.0, freeze: 0.05, staggers: false, breaks: false, charge: 0.6,
            },
            Attack::Claw => &Blow {
                windup: 0.70, strike: 0.14, recover: 0.80, shape: Shape::Arc { reach: 2.0, half: 1.0 }, damage: 18.0,
                shove: 7.0, lunge: 5.5, glide: 0.0, stamina: 0.0, freeze: 0.07, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Spit => &Blow {
                windup: 0.75, strike: 0.10, recover: 0.70, shape: Shape::Shot { range: 15.0, speed: 10.0 }, damage: 12.0,
                shove: 4.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.05, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Tumble => &Blow {
                windup: 0.90, strike: 1.10, recover: 1.30, shape: Shape::Arc { reach: 0.8, half: 1.4 }, damage: 24.0,
                shove: 11.0, lunge: 10.5, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::GreatClaw => &Blow {
                windup: 0.90, strike: 0.16, recover: 0.85, shape: Shape::Arc { reach: 3.5, half: 1.2 }, damage: 26.0,
                shove: 11.0, lunge: 5.0, glide: 0.0, stamina: 0.0, freeze: 0.10, staggers: true, breaks: false, charge: 0.0,
            },
            Attack::Quake => &Blow {
                windup: 1.25, strike: 0.14, recover: 1.10, shape: Shape::Roots { short: 12.0, long: 12.0, speed: 9.0 }, damage: 20.0,
                shove: 5.0, lunge: 0.0, glide: 0.0, stamina: 0.0, freeze: 0.08, staggers: true, breaks: false, charge: 0.0,
            },
        }
    }

    pub fn is_dagger(self) -> bool {
        matches!(self, Attack::Slash | Attack::BackSlash | Attack::CrossCut | Attack::Dash)
    }

    /// Whether the weapon itself touches the enemy.
    pub fn is_swing(self) -> bool {
        matches!(self.blow().shape, Shape::Arc { .. })
    }
}
