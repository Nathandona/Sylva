//! Step of wind: a dash that goes through everyone.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    Place,
    arms::{Seed, Weapon},
    fight::Struck,
    gale::carry,
    movement::{floor, heading},
    newspells::Everyone,
    spell::{self, Field, Flies, Flight, Harm, Kind},
};

/// How far, how long it takes, how steep a fall it stops short of, what the gust of the staff
/// lasts, how wide the sword's is, what it does and how hard it throws.
pub const STEP: f32 = 8.0;
pub const STEP_TIME: f32 = 0.22;
const STEP_DROP: f32 = 3.0;
const STAYS: f32 = 1.5;
pub const CROSSES: f32 = 1.6;
const CROSS_HURTS: f32 = 20.0;
const CROSS_THROWS: f32 = 14.0;
/// How far behind their target the daggers end.
const BEHIND: f32 = 1.3;
/// How long what only shows stays.
const SHOWS: f32 = 0.5;

/// How far one gets running straight from `from`: a wall, a trunk or a drop stops the step short.
pub fn clear_run(place: &Place, from: Vec3, way: Vec2, far: f32, radius: f32) -> f32 {
    let (mut gone, mut feet) = (0.0, from.y);
    while gone < far {
        let next = (gone + 0.4f32).min(far);
        let p = from.xz() + way * next;
        let ground = floor(&place.0, p, feet, radius);
        if ground - feet > 0.55 || feet - ground > STEP_DROP || place.0.blocked(p, radius) {
            break;
        }
        (gone, feet) = (next, ground);
    }
    gone
}

pub(crate) fn cast(commands: &mut Commands, place: &Place, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, ahead, target, power, .. } = *aim;
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
    let (wide, radius) = (caster.wide_wind(), 0.32);
    let prey = target.filter(|_| weapon == Weapon::Daggers).and_then(|prey| everyone.get(prey).ok()).map(|(_, body, ..)| (body.at, body.forward()));
    let (way, far) = match prey {
        // Round to their back.
        Some((at, faces)) => {
            let gap = (at - Vec3::new(faces.x, 0.0, faces.y) * BEHIND - from).xz();
            (gap.normalize_or(ahead), gap.length().min(STEP))
        }
        None => (ahead, STEP),
    };
    let gone = clear_run(place, from, way, far, radius);
    let to = from + Vec3::new(way.x, 0.0, way.y) * gone;
    if weapon == Weapon::Staff {
        commands.spawn(Field { half: spell::WHIRL * wide, ..Field::new(Kind::Whirlwind, by, from, STAYS, power) });
    }
    commands.spawn(Field { way: to.xz() - from.xz(), half: CROSSES * wide, ..Field::new(Kind::Stepped, by, from, SHOWS, power) });
    if let Ok((_, mut body, ..)) = everyone.get_mut(by) {
        body.yaw = heading(way);
    }
    Some(Flight { kind: Flies::Step, age: 0.0, left: STEP_TIME, from, to, target, power })
}

/// The end of a Step of wind: the daggers turn to their target, and the sword throws aside those it
/// went through.
pub(crate) fn stepped(by: Entity, flight: &Flight, weapon: Weapon, everyone: &mut Everyone, standing: &[(Entity, Vec3, f32)], news: &mut MessageWriter<Struck>) {
    let Ok((_, body, _, fighter, _)) = everyone.get(by) else { return };
    let (at, wide) = (body.at, fighter.wide_wind());
    if weapon == Weapon::Daggers
        && let Some(there) = flight.target.and_then(|target| everyone.get(target).ok()).map(|(_, body, ..)| body.at)
        && let Ok((_, mut body, ..)) = everyone.get_mut(by)
    {
        body.yaw = heading((there - at).xz().normalize_or(body.forward()));
    }
    if weapon != Weapon::Sword {
        return;
    }
    let line = (at - flight.from).xz();
    let (way, length) = (line.normalize_or_zero(), line.length());
    let mut crossed = Vec::new();
    for (foe, there) in spell::within(standing, (at + flight.from) / 2.0, length / 2.0 + CROSSES * wide) {
        let gap = (there - flight.from).xz();
        let off = gap - way * gap.dot(way).clamp(0.0, length);
        if off.length() > CROSSES * wide {
            continue;
        }
        // Off to whichever side of the way they stood.
        let side = way.perp() * if way.perp().dot(off) >= 0.0 { 1.0 } else { -1.0 };
        Harm { towards: side, shove: CROSS_THROWS, ..Harm::new(by, Seed::Gale, CROSS_HURTS * flight.power) }.land(foe, everyone, news);
        if let Ok((.., mut fighter, _)) = everyone.get_mut(foe)
            && !fighter.tough
        {
            fighter.marks.throw(by);
        }
        crossed.push(foe);
    }
    carry(by, None, &crossed, everyone);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        gale::tests::{body, flat, holding},
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::arena,
    };

    #[test]
    fn a_step_of_wind_carries_far_through_everyone() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
        // Past the whirlwind the staff leaves behind.
        let foe = still(&mut app, spawn, 6.6);
        let reaches = clear_run(app.world().resource::<Place>(), spawn, Vec2::NEG_Y, STEP, 0.32);
        assert!(reaches > 4.0, "the glade is too small: {reaches}");
        cast(&mut app, hero, 60);
        let gone = flat(body(&app, hero).at, spawn);
        assert!((gone - reaches).abs() < 0.8, "{gone} of {reaches}");
        assert_eq!(hurt(&app, foe), 0.0, "nothing is touched on the way");
    }

    #[test]
    fn a_step_stops_short_of_a_trunk() {
        let (app, _, _) = arena();
        let place = app.world().resource::<Place>();
        let trunk = place.0.home().solids[0];
        let from = trunk.at + Vec2::Y * (trunk.radius + 3.0);
        let from = Vec3::new(from.x, place.0.terrain.surface(from.x, from.y), from.y);
        assert!(clear_run(place, from, Vec2::NEG_Y, STEP, 0.32) < 3.2);
    }

    #[test]
    fn the_daggers_step_behind_their_target_and_the_sword_throws_aside() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
        holding(&mut app, hero, Weapon::Daggers);
        let foe = still(&mut app, spawn, 4.0);
        cast(&mut app, hero, 60);
        // It faces its own way, towards -z at birth: behind is nearer to the spawn or beyond.
        let (there, faces) = (body(&app, foe).at, body(&app, foe).forward());
        let gap = (body(&app, hero).at - there).xz();
        assert!(gap.length() < 2.2 && gap.dot(faces) < 0.0, "{gap} against {faces}");

        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::StepOfWind], [Some(Spell::Step), None, None]);
        holding(&mut app, hero, Weapon::Sword);
        let foe = still(&mut app, spawn - Vec3::X * 0.5, 3.0);
        let was = body(&app, foe).at;
        cast(&mut app, hero, 60);
        assert!(hurt(&app, foe) > 0.0 && (body(&app, foe).at.x - was.x) < -0.5, "thrown to the side it stood on");
    }
}
