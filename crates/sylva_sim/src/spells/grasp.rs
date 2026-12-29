//! Grasping roots: they pull the nearest few together and hold them.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    Body, Gait, Place,
    answers::Answer,
    arms::Weapon,
    frostthorn::TOUGH_MOST,
    newspells::Everyone,
    spell::{self, Field, Flies, Flight, Kind, Marks},
};

/// How many, how far from where they meet (staff and daggers, then sword), how long the pull and
/// the hold take, how close to each other they end up, and how far from a hero.
pub const ROOTS_MOST: usize = 4;
pub const ROOTS: (f32, f32) = (5.0, 7.0);
pub const ROOTS_PULL: f32 = 0.3;
pub const ROOTS_HOLD: f32 = 0.8;
const ROOTS_APART: f32 = 0.7;
const AT_MY_FEET: f32 = 1.6;

pub(crate) fn cast(commands: &mut Commands, place: &Place, aim: &Aimed, everyone: &mut Everyone, gaits: &Query<&Gait>) -> Option<Flight> {
    let Aimed { by, weapon, from, forward, at, target, power, .. } = *aim;
    let prey = target.and_then(|target| everyone.get(target).ok()).map(|(_, body, ..)| body.at);
    let (meet, reach) = match weapon {
        Weapon::Daggers => (prey.unwrap_or(at), ROOTS.0),
        Weapon::Sword => (from, ROOTS.1),
        _ => (at, ROOTS.0),
    };
    grasp(commands, place, by, meet, reach, weapon, forward, everyone, gaits);
    commands.spawn(Field { half: reach, way: forward, ..Field::new(Kind::Grasp, by, meet, ROOTS_PULL + ROOTS_HOLD, power) });
    // The daggers are pulled to their target, and stop just before it.
    let prey = prey.filter(|_| weapon == Weapon::Daggers)?;
    let way = (prey - from).xz().normalize_or(forward);
    let short = prey - Vec3::new(way.x, 0.0, way.y) * 1.1;
    Some(Flight { kind: Flies::Drawn, age: 0.0, left: ROOTS_PULL, from, to: short, target, power })
}

/// Takes hold of the nearest few around `meet` and pulls them together. The tough are held where
/// they are, and the keeper of the garden is beyond any root.
#[allow(clippy::too_many_arguments)]
fn grasp(commands: &mut Commands, place: &Place, by: Entity, meet: Vec3, reach: f32, weapon: Weapon, forward: Vec2, everyone: &mut Everyone, gaits: &Query<&Gait>) {
    let mut near = spell::foes(everyone, gaits);
    near.retain(|(_, at, girth)| at.xz().distance(meet.xz()) < reach + girth && (at.y - meet.y).abs() < 2.5 && *girth < 1.5);
    near.sort_by(|a, b| a.1.distance(meet).total_cmp(&b.1.distance(meet)).then(a.0.cmp(&b.0)));
    let winter = everyone.get(by).map_or(1.0, |(.., fighter, _)| fighter.winter());
    let hold = ROOTS_HOLD * winter;
    for (i, (foe, at, _)) in near.into_iter().take(ROOTS_MOST).enumerate() {
        let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(foe) else { continue };
        if fighter.waking() {
            continue;
        }
        if fighter.tough {
            fighter.held = hold.min(TOUGH_MOST);
        } else {
            fighter.held = ROOTS_PULL + hold;
            fighter.swing = None;
            body.shove = Vec2::ZERO;
            if fighter.answers == Answer::Heavy {
                fighter.answered += 1;
            } else {
                let turn = Vec2::from_angle(i as f32 * std::f32::consts::TAU / ROOTS_MOST as f32).rotate(forward);
                let mut to = if weapon == Weapon::Sword {
                    // Before the hero, not inside them.
                    meet + Vec3::new(turn.x, 0.0, turn.y) * AT_MY_FEET
                } else {
                    meet + Vec3::new(turn.x, 0.0, turn.y) * ROOTS_APART
                };
                to.y = at.y;
                if !place.0.blocked(to.xz(), 0.3) {
                    fighter.marks.hauled = Some((to, ROOTS_PULL));
                    fighter.marks.pulled = Some((by, ROOTS_PULL + spell::PULLED));
                }
            }
        }
        commands.spawn(Field { on: Some(foe), ..Field::new(Kind::Caught, by, at, ROOTS_PULL + hold.min(TOUGH_MOST), 1.0) });
    }
}

/// The roots around one that was caught stay with them.
pub(crate) fn hold(field: &mut Field, everyone: &Everyone) {
    if let Some((_, body, ..)) = field.on.and_then(|on| everyone.get(on).ok()) {
        field.at = body.at;
    }
}

/// Drags one that the roots are pulling.
pub(crate) fn haul(marks: &mut Marks, body: &mut Body, dt: f32) {
    if let Some((to, left)) = marks.hauled {
        let gap = (to - body.at).xz();
        body.shove = gap / left.max(dt);
        marks.hauled = (left > dt && gap.length() > 0.15).then_some((to, left - dt));
        if marks.hauled.is_none() {
            body.shove = Vec2::ZERO;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        answers::Answer,
        fight::Fighter,
        frostthorn::tests::{flat, of, place_of, tough},
        skills::{Skill, Spell, tests::{cast, learnt, still}},
        testing::{arena, run},
    };

    #[test]
    fn roots_pull_the_small_together_and_only_hold_the_tough() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::GraspingRoots], [Some(Spell::Roots), None, None]);
        let (one, two) = (still(&mut app, spawn, 6.0), still(&mut app, spawn, 9.5));
        let great = still(&mut app, spawn, 10.5);
        tough(&mut app, great);
        let stood = place_of(&app, great);
        cast(&mut app, hero, 25);
        assert!(of(&app, great).held <= TOUGH_MOST && of(&app, great).held > 0.0);
        run(&mut app, 20);
        assert!(place_of(&app, one).distance(place_of(&app, two)) < 2.0, "{}", place_of(&app, one).distance(place_of(&app, two)));
        assert!(flat(place_of(&app, great), stood) < 1.0, "{}", flat(place_of(&app, great), stood));
        assert!(of(&app, one).held > 0.0);
    }

    #[test]
    fn those_too_heavy_to_move_are_only_held() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::GraspingRoots], [Some(Spell::Roots), None, None]);
        let foe = still(&mut app, spawn, 6.0);
        app.world_mut().get_mut::<Fighter>(foe).unwrap().answers = Answer::Heavy;
        let stood = place_of(&app, foe);
        cast(&mut app, hero, 45);
        assert!(of(&app, foe).answered > 0);
        assert!(flat(place_of(&app, foe), stood) < 0.5, "{}", flat(place_of(&app, foe), stood));
    }
}
