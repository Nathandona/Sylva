//! Hail: stones that fall over a patch of ground, and freeze whoever they hit often enough.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    arms::{Seed, Weapon},
    book::{Combo, Deed},
    fight::Struck,
    frostthorn,
    newspells::Everyone,
    spell::{self, Field, Flight, Harm, Kind},
};

/// How wide, how long, what a stone hurts, how often one falls, which one freezes and for how long.
pub const HAIL: f32 = 3.5;
pub const HAIL_LASTS: f32 = 4.0;
const HAIL_HURTS: f32 = 8.0;
pub const HAIL_EVERY: f32 = 0.5;
const HAIL_FREEZES: (u8, f32) = (3, 0.8);

pub(crate) fn cast(commands: &mut Commands, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, ahead, at, power, .. } = *aim;
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
    let wide = caster.wide_winter();
    let (middle, half) = match weapon {
        Weapon::Daggers => (from, HAIL * wide),
        Weapon::Sword => (from, spell::FAN * wide),
        _ => (at, HAIL * wide),
    };
    // The sword's falls in a fan before the hero, the daggers' goes where they go.
    let (fan, follows) = (weapon == Weapon::Sword, (weapon == Weapon::Daggers).then_some(by));
    commands.spawn(Field { half, way: ahead, burning: fan, on: follows, ..Field::new(Kind::Hail, by, middle, HAIL_LASTS + HAIL_EVERY / 4.0, power) });
    let ice = if fan { (from + Vec3::new(ahead.x, 0.0, ahead.y) * half * 0.55, half * 0.5) } else { (middle, half) };
    frostthorn::chilled(commands, by, ice, everyone);
    None
}

/// One stone about to hit: whose, where, how wide, in a fan or not, and how strong.
pub(crate) struct Stone {
    by: Entity,
    at: Vec3,
    half: f32,
    fan: Option<Vec2>,
    power: f32,
}

/// The cloud as time passes: it follows its hero, and drops a stone when one is due.
pub(crate) fn cloud(field: &mut Field, everyone: &Everyone, dt: f32) -> Option<Stone> {
    if let Some((_, body, ..)) = field.on.and_then(|on| everyone.get(on).ok()) {
        field.at = body.at;
    }
    // `spell::resolve` has already counted this tick.
    let due = (field.age / HAIL_EVERY).floor() > ((field.age - dt) / HAIL_EVERY).floor();
    due.then(|| Stone { by: field.by, at: field.at, half: field.half, fan: field.burning.then_some(field.way), power: field.power })
}

pub(crate) fn hit(stone: Stone, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, news: &mut MessageWriter<Struck>, deeds: &mut MessageWriter<Deed>) {
    let Stone { by, at, half, fan, power } = stone;
    for (foe, there) in spell::within(standing, at, half) {
        let gap = (there - at).xz();
        if fan.is_some_and(|way| gap.length() > 1.0 && gap.angle_to(way).abs() > spell::FAN_HALF) {
            continue;
        }
        Harm::new(by, Seed::Frost, HAIL_HURTS * power).land(foe, everyone, news);
        let Ok((.., mut fighter, _)) = everyone.get_mut(foe) else { continue };
        if fighter.marks.hangs > 0.0
            && let Some(other) = fighter.marks.lifted_by.filter(|other| *other != by)
        {
            deeds.write(Deed::new(Combo::Snowglobe, [by, other], there));
        }
        fighter.marks.hailed = fighter.marks.hailed.wrapping_add(1);
        if fighter.marks.hailed % HAIL_FREEZES.0 == 0 {
            spell::freeze(foe, by, HAIL_FREEZES.1, false, everyone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        frostthorn::tests::{fields, of},
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::arena,
    };

    #[test]
    fn hail_falls_eight_times_and_every_third_stone_freezes() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::Hail], [Some(Spell::Hail), None, None]);
        let foe = still(&mut app, spawn, 4.0);
        let mut froze = false;
        cast(&mut app, hero, 1);
        for _ in 0..60 * 5 {
            app.update();
            froze |= of(&app, foe).marks.frozen > 0.0;
        }
        assert_eq!(of(&app, foe).marks.hailed, 8);
        assert!(froze && (60.0..100.0).contains(&hurt(&app, foe)), "{}", hurt(&app, foe));
        assert!(fields(&mut app, Kind::Hail).is_empty());
    }
}
