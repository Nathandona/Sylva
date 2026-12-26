//! How enemies think. They write an `Intent`, exactly like a player.

use crate::{
    Body, Gait, Intent, Place, Player,
    fight::{Fighter, Side, Vitals},
    movement::heading,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;

const NOTICES: f32 = 8.5;
const GIVES_UP: f32 = 17.0;
/// How far from home it will hunt.
const LEASH: f32 = 26.0;
const STRIKES_FROM: f32 = 2.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Rest,
    Hunt,
    /// Steps around its prey after a blow, for this many seconds.
    Circle(f32),
}

/// A dead stump that walks.
#[derive(Component, Clone, Copy, Debug)]
pub struct Hollow;

#[derive(Component, Debug)]
pub struct Brain {
    pub mood: Mood,
    home: Vec3,
    stroll: Vec2,
    wait: f32,
    dice: u32,
}

impl Brain {
    pub fn new(home: Vec3, dice: u32) -> Self {
        Self { mood: Mood::Rest, home, stroll: Vec2::ZERO, wait: 1.0, dice: dice | 1 }
    }

    /// The same throws in the same order every time, so a fight can be replayed.
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }
}

pub fn hollow(home: Vec3, dice: u32) -> impl Bundle {
    (
        Hollow,
        Brain::new(home, dice),
        Body::new(home),
        Gait { walk: 2.3, run: 5.2, turn: 6.0, radius: 0.48 },
        Fighter::new(Side::Foes),
        Vitals::foe(home),
    )
}

pub fn settle(mut commands: Commands, place: Res<Place>) {
    for (i, home) in place.0.lairs.iter().enumerate() {
        let foe = commands.spawn(hollow(*home, 7919 * (i as u32 + 1))).id();
        let towards = (place.0.spawn - *home).xz();
        commands.entity(foe).insert(Body { yaw: heading(towards), ..Body::new(*home) });
    }
}

pub fn think(
    time: Res<Time>,
    heroes: Query<(&Body, &Vitals), (With<Player>, Without<Brain>)>,
    mut foes: Query<(&mut Brain, &mut Intent, &Body, &Fighter, &Vitals)>,
) {
    let dt = time.delta_secs();
    for (mut brain, mut intent, body, fighter, vitals) in &mut foes {
        if vitals.is_down() {
            brain.mood = Mood::Rest;
            continue;
        }
        let here = body.at.xz();
        let prey = heroes
            .iter()
            .filter(|(hero, alive)| !alive.is_down() && alive.arriving == 0.0 && (hero.at.y - body.at.y).abs() < 6.0)
            .map(|(hero, _)| hero.at.xz())
            .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
        let gap = prey.map(|at| at - here);
        let far = gap.map_or(f32::MAX, Vec2::length);
        let ahead = gap.unwrap_or(Vec2::ZERO).normalize_or_zero();
        let strayed = prey.is_none_or(|at| at.distance(brain.home.xz()) > LEASH);
        intent.walk = Vec2::ZERO;
        intent.run = false;
        intent.face = None;

        if brain.mood != Mood::Rest && (far > GIVES_UP || strayed) {
            brain.mood = Mood::Rest;
        }
        match brain.mood {
            Mood::Rest => {
                let hurt = vitals.calm < 1.0;
                if !strayed && (far < NOTICES || (hurt && far < GIVES_UP)) {
                    brain.mood = Mood::Hunt;
                    continue;
                }
                let back = brain.home.xz() - here;
                if back.length() > 5.0 {
                    intent.walk = back.normalize();
                    continue;
                }
                brain.wait -= dt;
                if brain.wait < 0.0 {
                    // A few slow steps, then a pause.
                    let angle = brain.roll() * std::f32::consts::TAU;
                    brain.stroll = if brain.stroll == Vec2::ZERO { Vec2::from_angle(angle) * 0.4 } else { Vec2::ZERO };
                    brain.wait = 1.0 + brain.roll() * 2.5;
                }
                intent.walk = brain.stroll;
            }
            Mood::Hunt => {
                intent.face = Some(ahead);
                if fighter.swing.is_some() {
                    brain.mood = Mood::Circle(0.6 + brain.roll() * 0.9);
                } else if far > STRIKES_FROM {
                    intent.walk = ahead;
                    intent.run = far > 4.0;
                } else {
                    intent.attack = true;
                }
            }
            Mood::Circle(left) => {
                intent.face = Some(ahead);
                if fighter.swing.is_some() || fighter.flinch > 0.0 {
                    continue;
                }
                let way = if brain.dice & 64 == 0 { 1.0 } else { -1.0 };
                let apart = (2.9 - far).clamp(-1.0, 1.0);
                intent.walk = (ahead.perp() * way * 0.7 - ahead * apart).clamp_length_max(1.0);
                brain.mood = if left > dt { Mood::Circle(left - dt) } else { Mood::Hunt };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Body, Intent, Place, Player, SimPlugin,
        fight::{Attack, Fighter, Side, Struck, Vitals},
        foe::{Brain, hollow},
    };
    use bevy_app::App;
    use bevy_ecs::prelude::*;
    use bevy_math::{Vec2, Vec3};
    use bevy_time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;
    use sylva_worldgen::Clearing;

    /// A hero and one hollow, `gap` metres in front of them.
    fn duel(gap: f32) -> (App, Entity, Entity) {
        let mut app = App::new();
        let mut world = Clearing::new(7);
        world.lairs.clear();
        let spawn = world.spawn;
        let home = spawn - Vec3::Z * gap;
        app.insert_resource(Place(world))
            .add_plugins((TimePlugin, SimPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let hero = app
            .world_mut()
            .spawn((Player(0), Body::new(spawn), Fighter::new(Side::Heroes), Vitals::hero(spawn)))
            .id();
        let foe = app.world_mut().spawn(hollow(home, 3)).id();
        app.update();
        (app, hero, foe)
    }

    fn vitals(app: &App, who: Entity) -> Vitals {
        *app.world().get::<Vitals>(who).unwrap()
    }

    fn wish(app: &mut App, who: Entity, f: impl FnOnce(&mut Intent)) {
        f(&mut app.world_mut().get_mut::<Intent>(who).unwrap());
    }

    fn calm_down(app: &mut App, foe: Entity) {
        app.world_mut().entity_mut(foe).remove::<Brain>();
    }

    #[test]
    fn a_light_attack_wounds_once() {
        let (mut app, hero, foe) = duel(1.6);
        calm_down(&mut app, foe);
        wish(&mut app, hero, |i| i.attack = true);
        (0..60).for_each(|_| app.update());
        let v = vitals(&app, foe);
        assert_eq!(v.health, v.health_most - 14.0);
    }

    #[test]
    fn light_attacks_chain() {
        let (mut app, hero, foe) = duel(1.6);
        calm_down(&mut app, foe);
        let mut seen = Vec::new();
        for i in 0..110 {
            if i % 8 == 0 && i < 60 {
                wish(&mut app, hero, |i| i.attack = true);
            }
            app.update();
            let swing = app.world().get::<Fighter>(hero).unwrap().swing;
            if swing.is_some() && seen.last() != Some(&swing) {
                seen.push(swing);
            }
        }
        assert!(seen.starts_with(&[Some(Attack::Sweep), Some(Attack::Backhand), Some(Attack::Overhead)]), "{seen:?}");
    }

    #[test]
    fn a_hollow_hunts_warns_then_strikes() {
        let (mut app, hero, foe) = duel(7.0);
        let mut warned = 0;
        for _ in 0..60 * 8 {
            app.update();
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            warned += fighter.winding_up() as i32;
            if vitals(&app, hero).health < 100.0 {
                break;
            }
        }
        assert_eq!(vitals(&app, hero).health, 82.0);
        assert!(warned >= 40, "only warned for {warned} ticks");
    }

    #[test]
    fn a_roll_dodges() {
        let (mut app, hero, foe) = duel(1.8);
        for _ in 0..60 * 4 {
            app.update();
            let fighter = app.world().get::<Fighter>(foe).unwrap();
            if fighter.winding_up() && fighter.since > 0.6 {
                break;
            }
        }
        // Straight through the enemy.
        wish(&mut app, hero, |i| (i.roll, i.walk) = (true, Vec2::NEG_Y));
        (0..25).for_each(|_| app.update());
        assert_eq!(vitals(&app, hero).health, 100.0);
    }

    #[test]
    fn a_hero_dies_and_returns() {
        let (mut app, hero, _) = duel(1.8);
        let (mut died, mut deadly) = (false, 0);
        for _ in 0..60 * 40 {
            app.update();
            let mut news = app.world_mut().resource_mut::<Messages<Struck>>();
            deadly += news.drain().filter(|n| n.deadly).count();
            died |= vitals(&app, hero).is_down();
            if died && !vitals(&app, hero).is_down() {
                break;
            }
        }
        assert!(died);
        assert_eq!(deadly, 1);
        // On the way back nothing can be done.
        assert!(vitals(&app, hero).arriving > 0.0);
        wish(&mut app, hero, |i| i.attack = true);
        app.update();
        assert!(app.world().get::<Fighter>(hero).unwrap().swing.is_none());
        assert_eq!(vitals(&app, hero).health, 100.0);
        assert!(app.world().get::<Body>(hero).unwrap().at.distance(app.world().resource::<Place>().0.spawn) < 0.5);
    }

    #[test]
    fn heavy_blows_beat_a_hollow_and_cost_breath() {
        let (mut app, hero, foe) = duel(1.8);
        calm_down(&mut app, foe);
        for i in 0..60 * 4 {
            if i % 80 == 0 {
                let away = app.world().get::<Body>(foe).unwrap().at - app.world().get::<Body>(hero).unwrap().at;
                wish(&mut app, hero, |i| (i.heavy, i.walk) = (true, Vec2::new(away.x, away.z).normalize()));
            }
            app.update();
            if i == 5 {
                assert!(vitals(&app, hero).stamina < 80.0);
            }
        }
        assert!(vitals(&app, foe).is_down());
        assert_eq!(app.world().resource::<Time<Fixed>>().timestep(), Duration::from_secs_f64(1.0 / 60.0));
    }
}
