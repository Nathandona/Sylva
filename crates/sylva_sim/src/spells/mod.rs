//! The spells that are learnt from the skill tree, one file each: their numbers, what letting one
//! go does, what it does as time passes, and their tests. What a boost or a change of a branch
//! does stays with its branch (`newspells.rs`, `frostthorn.rs`, `gale.rs`), and the free spell of
//! each seed stays in `spell.rs`.

pub mod bark;
pub mod cinders;
pub mod double;
pub mod grasp;
pub mod hail;
pub mod meteor;
pub mod sleeping;
pub mod step;
pub mod swarm;
pub mod updraft;

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};

use crate::{
    Gait, Place,
    arms::Weapon,
    newspells::Everyone,
    skills::Spell,
    spell::Flight,
};

/// Where a spell is cast from, and to.
pub(crate) struct Aimed {
    pub by: Entity,
    pub weapon: Weapon,
    pub from: Vec3,
    pub forward: Vec2,
    pub ahead: Vec2,
    pub at: Vec3,
    pub target: Option<Entity>,
    pub power: f32,
}

/// Lets go of a learnt spell. What it returns is a move of the hero that comes with it.
pub(crate) fn cast(commands: &mut Commands, place: &Place, spell: Spell, aim: &Aimed, everyone: &mut Everyone, gaits: &Query<&Gait>) -> Option<Flight> {
    match spell {
        Spell::Swarm => swarm::cast(commands, aim, everyone),
        Spell::Sleeping => sleeping::cast(commands, aim, everyone),
        Spell::Cinders => cinders::cast(commands, aim, everyone),
        Spell::Meteor => meteor::cast(commands, aim, everyone),
        Spell::Hail => hail::cast(commands, aim, everyone),
        Spell::Double => double::cast(commands, place, aim, everyone),
        Spell::Bark => bark::cast(commands, aim, everyone),
        Spell::Roots => grasp::cast(commands, place, aim, everyone, gaits),
        Spell::Step => step::cast(commands, place, aim, everyone),
        Spell::Updraft => updraft::cast(commands, place, aim, everyone),
        // The free spells are in `spell.rs`.
        Spell::Frost | Spell::Thorn | Spell::Bloom | Spell::Ember | Spell::Gale => None,
    }
}
