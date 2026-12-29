//! Updraft: a column of rising air that enemies hang in and heroes ride.

use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};

use super::Aimed;
use crate::{
    Place,
    answers::Answer,
    arms::Weapon,
    book::{Combo, Deed},
    fight::Side,
    gale::carry,
    newspells::Everyone,
    spell::{self, Field, Flight, Kind},
};

/// How wide, how long it rises, how high it reaches, how long enemies hang in it and how high, how
/// long the daggers' next dive waits and what it adds.
pub const UPDRAFT: f32 = 1.5;
pub const UPDRAFT_LASTS: f32 = 5.0;
pub const UPDRAFT_HIGH: f32 = 9.0;
pub const HANGS: f32 = 1.2;
pub const HANGS_AT: f32 = 1.2;
const DIVE_WAITS: f32 = 10.0;
pub(crate) const DIVE_MORE: f32 = 0.5;
/// The speed that throws the daggers up in their own column, some four metres.
const RISE: f32 = 20.0;

/// Where a column of air made by a spell stands, how wide it is and how high it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Spout {
    pub by: Entity,
    pub at: Vec3,
    pub radius: f32,
}

impl Spout {
    pub fn of(field: &Field) -> Option<Spout> {
        (field.kind == Kind::Updraft).then_some(Spout { by: field.by, at: field.at, radius: field.half })
    }

    pub fn top(&self) -> f32 {
        self.at.y + UPDRAFT_HIGH
    }

    pub fn holds(&self, p: Vec3) -> bool {
        (self.at.y - 0.5..self.top()).contains(&p.y) && self.at.xz().distance(p.xz()) < self.radius
    }
}

pub(crate) fn cast(commands: &mut Commands, place: &Place, aim: &Aimed, everyone: &mut Everyone) -> Option<Flight> {
    let Aimed { by, weapon, from, at, power, .. } = *aim;
    let Ok((_, _, _, caster, _)) = everyone.get(by) else { return None };
    let wide = caster.wide_wind();
    let foot = if weapon == Weapon::Staff { at } else { from };
    let foot = foot.with_y(place.0.floor(foot.x, foot.z, foot.y + 0.5));
    commands.spawn(Field { half: UPDRAFT * wide, ..Field::new(Kind::Updraft, by, foot, UPDRAFT_LASTS, power) });
    // The daggers rise first, and their next dive is harder.
    if weapon == Weapon::Daggers
        && let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(by)
    {
        (body.velocity.y, body.grounded, body.borne) = (RISE, false, false);
        fighter.boons.dive = DIVE_WAITS;
    }
    None
}

/// What the column `id` does as time passes: enemies hang in it, and the friends of who made it
/// glide on it.
pub(crate) fn lift(id: Entity, spout: Spout, standing: &[(Entity, Vec3, f32)], everyone: &mut Everyone, deeds: &mut MessageWriter<Deed>) {
    let mut caught = Vec::new();
    for (foe, _) in spell::within(standing, spout.at, spout.radius) {
        let Ok((_, mut body, _, mut fighter, _)) = everyone.get_mut(foe) else { continue };
        caught.push(foe);
        if fighter.marks.hung == Some(id) || fighter.waking() {
            continue;
        }
        fighter.marks.hung = Some(id);
        if fighter.tough {
            // Too heavy to lift: they only wade through it.
            fighter.marks.dozy = fighter.marks.dozy.max(HANGS);
        } else if fighter.answers == Answer::Heavy {
            fighter.answered += 1;
        } else {
            (fighter.marks.hangs, fighter.marks.lifted_by) = (HANGS, Some(spout.by));
            fighter.held = fighter.held.max(HANGS);
            fighter.swing = None;
            body.shove = Vec2::ZERO;
        }
    }
    carry(spout.by, Some(id), &caught, everyone);
    for (who, body, _, fighter, vitals) in &*everyone {
        if who != spout.by && fighter.side == Side::Heroes && !fighter.decoy && !vitals.is_down() && body.gliding && spout.holds(body.at) {
            deeds.write(Deed::new(Combo::BorrowedWings, [who, spout.by], body.at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{Fighter, Vitals},
        gale::tests::{body, friend, holding, of},
        skills::{Skill, Spell, tests::{cast, hurt, learnt, still}},
        testing::{arena, run, wish},
    };

    #[test]
    fn an_updraft_holds_enemies_in_the_air_but_only_slows_the_tough() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::Updraft], [Some(Spell::Updraft), None, None]);
        holding(&mut app, hero, Weapon::Sword);
        let small = still(&mut app, spawn, 1.0);
        let great = still(&mut app, spawn + Vec3::X * 0.8, 0.8);
        app.world_mut().get_mut::<Fighter>(great).unwrap().tough = true;
        cast(&mut app, hero, 40);
        assert!(body(&app, small).at.y > spawn.y + 0.6 && of(&app, small).held > 0.0, "{}", body(&app, small).at.y - spawn.y);
        assert!(body(&app, great).at.y < spawn.y + 0.3 && of(&app, great).held == 0.0 && of(&app, great).marks.dozy <= HANGS);
        run(&mut app, 90);
        assert!(body(&app, small).at.y < spawn.y + 0.3 && of(&app, small).held == 0.0, "let go after 1.2 s, once");
    }

    #[test]
    fn any_hero_rides_an_updraft_up_and_glides() {
        let (mut app, hero, spawn) = arena();
        learnt(&mut app, hero, &[Skill::Updraft], [Some(Spell::Updraft), None, None]);
        holding(&mut app, hero, Weapon::Sword);
        let other = friend(&mut app, spawn, 1, 0.4);
        cast(&mut app, hero, 40);
        wish(&mut app, other, |i| (i.jump, i.jump_held) = (true, true));
        let (mut top, mut glided) = (spawn.y, false);
        for _ in 0..90 {
            app.update();
            top = top.max(body(&app, other).at.y);
            glided |= body(&app, other).gliding;
        }
        assert!(top > spawn.y + 4.0 && glided, "rose {} and glided {glided}", top - spawn.y);
    }

    #[test]
    fn the_daggers_rise_first_and_their_next_dive_hurts_more() {
        let dive = |taken: &[Skill], keys| {
            let (mut app, hero, spawn) = arena();
            learnt(&mut app, hero, taken, keys);
            holding(&mut app, hero, Weapon::Daggers);
            let foe = still(&mut app, spawn, 3.0);
            cast(&mut app, hero, 150);
            if keys[1].is_some() {
                assert!(of(&app, hero).boons.dive > 0.0, "kept for the dive");
                app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 100.0;
                wish(&mut app, hero, |i| (i.cast, i.face) = (Some(1), Some(Vec2::NEG_Y)));
                run(&mut app, 120);
            }
            hurt(&app, foe)
        };
        let plain = dive(&[], [Some(Spell::Gale), None, None]);
        let high = dive(&[Skill::Updraft], [Some(Spell::Updraft), Some(Spell::Gale), None]);
        assert!(high > plain * 1.3, "{high} after rising, {plain} from the ground");
    }
}
