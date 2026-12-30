//! What `--capture` and `--motion` set out to judge the tough ones: elites side by side, those with
//! a role, the strider of the night and the guardians on their knees.

use bevy::prelude::*;
use sylva_sim::{
    Intent,
    arms::Attack,
    balance::FULL,
    elites::Elite,
    fight::Fighter,
    foe::{Brain, foe},
    packs::{Cast, Role},
};
use sylva_worldgen::Dweller;

use Dweller::*;

/// The acts of `--motion` that are played here, with who plays and how far from the hero.
fn actor(act: &str) -> Option<(Dweller, f32)> {
    Some(match act {
        "topple-elder" => (Elder, 4.0),
        "topple-stalker" => (Stalker, 3.6),
        "topple-lion" => (Lion, 4.5),
        "topple-mantis" => (Mantis, 4.5),
        "strider-claw" => (Strider, 2.8),
        "strider-leap" => (Strider, 6.0),
        "strider-coals" => (Strider, 6.0),
        _ => return None,
    })
}

pub fn is_act(act: &str) -> bool {
    actor(act).is_some() || crate::trackviews::is_act(act)
}

pub fn gap(act: &str) -> Option<f32> {
    actor(act).map(|(_, gap)| gap).or_else(|| crate::trackviews::is_act(act).then_some(0.0))
}

/// Sets the one who plays in front of the hero.
pub fn enter(act: &str, commands: &mut Commands, home: Vec3) {
    crate::trackviews::enter(act, commands, home);
    if let Some((kind, _)) = actor(act) {
        commands.spawn(foe(kind, home, 1)).remove::<Brain>().insert(Intent { face: Some(Vec2::Y), ..default() });
    }
}

/// Tells it what to do, once.
pub fn play(act: &str, commands: &mut Commands, who: Entity) {
    let intent = |heavy: bool, art: Option<Attack>| Intent { face: Some(Vec2::Y), attack: !heavy, heavy, art, ..default() };
    match act {
        "strider-claw" => drop(commands.entity(who).insert(intent(false, None))),
        "strider-leap" => drop(commands.entity(who).insert(intent(true, None))),
        "strider-coals" => drop(commands.entity(who).insert(intent(false, Some(Attack::Coals)))),
        _ => drop(commands.entity(who).queue(|mut who: EntityWorldMut| {
            if let Some(mut fighter) = who.get_mut::<Fighter>() {
                fighter.balance.add(FULL);
            }
        })),
    }
}

/// Who stands in a view, how far to the side and ahead of the hero, and as what.
fn cast(view: &str) -> Vec<(Dweller, f32, f32, Option<Role>, bool)> {
    let elite = |kind, x, z| (kind, x, z, None, true);
    match view {
        "90-elites" => vec![elite(Thistle, -4.2, -4.0), elite(Boulder, -1.4, -3.6), elite(Ram, 1.6, -3.8), elite(Scorpion, 4.4, -4.2)],
        "91-elites" => vec![elite(Crane, -4.2, -4.0), elite(Bell, -1.4, -3.8), elite(Lizard, 1.5, -3.6), elite(Whirl, 4.2, -4.0)],
        "m-elites" => vec![elite(Puffball, -3.2, -4.0), elite(Shellcap, 0.2, -4.2), elite(Glimmer, 3.4, -4.0)],
        "92-roles" => vec![(Hollow, -3.6, -4.0, Some(Role::Shield), false), (Thistle, -1.7, -4.2, Some(Role::Mender), false), (Hollow, 2.2, -4.0, Some(Role::Caller), false)],
        "93-strider-night" => vec![(Strider, 1.2, -6.0, None, false)],
        "94-fallen" => vec![(Stalker, -5.0, -5.5, None, false), (Elder, -1.6, -8.0, None, false), (Lion, 2.6, -6.5, None, false), (Mantis, 6.5, -8.0, None, false)],
        _ => Vec::new(),
    }
}

/// Sets out the cast of a view, if it is one of these. `ground` gives the height of the land.
pub fn stage(view: &str, commands: &mut Commands, hero: Vec3, ground: impl Fn(Vec2) -> f32) -> bool {
    let cast = cast(view);
    for (i, &(kind, x, z, role, elite)) in cast.iter().enumerate() {
        let at = hero.xz() + Vec2::new(x, z);
        let at = Vec3::new(at.x, ground(at), at.y);
        let mut one = commands.spawn(foe(kind, at, 1 + i as u32));
        // Turned a little aside, to show its shape.
        let yaw = std::f32::consts::PI - 0.5 + (x < 0.0) as i32 as f32;
        one.insert(sylva_sim::Body { yaw, ..sylva_sim::Body::new(at) });
        // Without a mind from the start: one tick of it would leave it walking off.
        one.remove::<Brain>();
        if let Some(role) = role {
            one.insert(role);
            if role != Role::Shield {
                one.insert(Cast { role, left: 0.5, of: 2.0, on: None });
            }
        }
        if elite && let Some(elite) = Elite::of(kind) {
            one.insert(elite);
        }
        if view == "94-fallen" {
            one.queue(|mut one: EntityWorldMut| {
                if let Some(mut fighter) = one.get_mut::<Fighter>() {
                    fighter.balance.add(FULL);
                }
            });
        }
    }
    !cast.is_empty()
}
