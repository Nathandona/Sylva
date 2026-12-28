//! What Thorn, Ember and Gale bring out of the ground of their region. None of it takes sides:
//! brambles cut whoever touches them, fire pods burst on everyone, and the wind lifts any hero.

use crate::{
    Body, Place,
    arms::{Arms, Seed},
    fight::{BLEEDING, Fighter, Side, Struck, Vitals},
    foe::Foe,
    magic::{Blast, Burst, Shot},
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::RegionId;

/// How close one has to be: to brambles, to a fire pod, and to the middle of a column of wind.
pub const BRAMBLES: f32 = 1.35;
pub const POD: f32 = 1.3;
pub const DRAFT: f32 = 1.5;
/// A shot this close sets a pod off, and so does another burst.
const SHOT_AT: f32 = 1.0;
const CATCHES: f32 = 3.2;
/// Enemies only stumble into these while a hero is around, or none would be left to meet.
const WATCHED: f32 = 22.0;
/// Seconds from the touch to the burst, and until the pod is back.
pub const FUSE: f32 = 0.9;
const RIPENS: f32 = 16.0;
/// Damage of a pod, and how much more of it in each region further away.
const POD_HURTS: f32 = 24.0;
const FIERCER: f32 = 0.15;
/// What an enemy lets out as it dies where ember grows, and how long after.
const LAST_HURTS: f32 = 14.0;
pub const LAST_FUSE: f32 = 0.8;

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sprout {
    pub region: RegionId,
    pub seed: Seed,
    pub at: Vec3,
    /// Seconds until a pod that was touched bursts, then until it is back.
    pub fuse: Option<f32>,
    waits: f32,
}

impl Sprout {
    pub fn new(region: RegionId, seed: Seed, at: Vec3) -> Self {
        Self { region, seed, at, fuse: None, waits: 0.0 }
    }

    /// How much of it is back since it last burst, 0 to 1.
    pub fn ripe(&self) -> f32 {
        1.0 - self.waits / RIPENS
    }

    fn touches(&self, at: Vec3, reach: f32) -> bool {
        self.at.xz().distance(at.xz()) < reach && (at.y - self.at.y).abs() < 1.7
    }
}

pub fn stir(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut sprouts: Query<&mut Sprout>,
    mut everyone: Query<(Entity, &mut Body, &mut Fighter, &Vitals)>,
    shots: Query<&Shot>,
    mut bursts: MessageReader<Burst>,
) {
    let dt = time.delta_secs();
    let heroes: Vec<(Entity, Vec3)> = everyone.iter().filter(|(_, _, fighter, vitals)| fighter.side == Side::Heroes && !vitals.is_down()).map(|(who, body, ..)| (who, body.at)).collect();
    let bursts: Vec<Vec3> = bursts.read().map(|burst| burst.at).collect();
    for mut sprout in &mut sprouts {
        if sprout.waits > 0.0 {
            sprout.waits = (sprout.waits - dt).max(0.0);
        }
        // Whoever is closest is the one who brought them here.
        let near = heroes.iter().map(|(who, at)| (*who, at.distance(sprout.at))).filter(|(_, far)| *far < WATCHED).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((hero, _)) = near else { continue };
        if let Some(fuse) = sprout.fuse {
            sprout.fuse = (fuse > dt).then_some(fuse - dt);
            if sprout.fuse.is_none() {
                sprout.waits = RIPENS;
                let further = 1.0 + FIERCER * crate::foe::growth(place.0.terrain.far(sprout.region)) as f32;
                commands.spawn(Blast::wild(hero, sprout.at, POD_HURTS * further, 0.0));
            }
            continue;
        }
        let mut touched = false;
        for (who, mut body, mut fighter, vitals) in &mut everyone {
            if vitals.is_down() || vitals.arriving > 0.0 {
                continue;
            }
            match sprout.seed {
                // A roll goes through before they catch.
                Seed::Thorn if sprout.touches(body.at, BRAMBLES) && body.roll == 0.0 && !fighter.dashing() => {
                    let by = if fighter.side == Side::Heroes { who } else { hero };
                    fighter.cut(Some(by), BLEEDING);
                }
                Seed::Ember => touched |= sprout.touches(body.at, POD),
                Seed::Gale if fighter.side == Side::Heroes && sprout.touches(body.at, DRAFT) => body.lifts = true,
                _ => {}
            }
        }
        if sprout.seed == Seed::Ember && sprout.waits == 0.0 {
            touched |= shots.iter().any(|shot| sprout.touches(shot.at, SHOT_AT)) || bursts.iter().any(|at| sprout.touches(*at, CATCHES));
            if touched {
                sprout.fuse = Some(FUSE);
            }
        }
    }
}

/// Where ember grows, enemies burn from inside. It comes out once they are beaten.
pub fn smoulder(mut commands: Commands, regions: Res<Regions>, place: Res<Place>, mut news: MessageReader<Struck>, foes: Query<(&Body, &Arms), With<Foe>>) {
    for hit in news.read().filter(|hit| hit.deadly) {
        let Ok((body, arms)) = foes.get(hit.victim) else { continue };
        if regions.planted(place.0.terrain.region(body.at.xz())) == Some(Seed::Ember) {
            commands.spawn(Blast::wild(hit.by, body.at, LAST_HURTS * arms.might(), LAST_FUSE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Intent, region::tests::planted};
    use bevy_app::App;
    use bevy_math::Vec2;
    use sylva_worldgen::Dweller;

    /// A region where this grows, someone put on its closest spot, and the other one far from it.
    fn on(seed: Seed, foe_on_it: bool) -> (App, Entity, Entity, Vec3) {
        let (mut app, hero, foe) = planted(Dweller::Hollow, seed);
        app.update();
        let at = app.world_mut().query::<&Sprout>().iter(app.world()).next().expect("nothing grew").at;
        let (there, apart) = if foe_on_it { (foe, hero) } else { (hero, foe) };
        app.world_mut().get_mut::<Body>(there).unwrap().at = at;
        app.world_mut().get_mut::<Body>(apart).unwrap().at = at + Vec3::Z * 6.0;
        (app, hero, foe, at)
    }

    fn health(app: &App, who: Entity) -> f32 {
        app.world().get::<Vitals>(who).unwrap().health
    }

    #[test]
    fn brambles_cut_everyone_but_those_who_roll() {
        for foe_on_it in [false, true] {
            let (mut app, hero, foe, _) = on(Seed::Thorn, foe_on_it);
            let (there, apart) = if foe_on_it { (foe, hero) } else { (hero, foe) };
            let before = (health(&app, there), health(&app, apart));
            (0..60).for_each(|_| app.update());
            assert!(health(&app, there) < before.0 - 2.0 && health(&app, apart) == before.1);
        }
        let (mut app, hero, _, _) = on(Seed::Thorn, false);
        app.world_mut().get_mut::<Body>(hero).unwrap().roll = 0.7;
        (0..20).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 100.0);
    }

    #[test]
    fn a_pod_leaves_time_to_get_away_and_grows_back() {
        let (mut app, hero, foe, at) = on(Seed::Ember, true);
        let before = health(&app, foe);
        (0..40).for_each(|_| app.update());
        assert_eq!(health(&app, foe), before, "too soon");
        (0..30).for_each(|_| app.update());
        assert!(health(&app, foe) <= before - POD_HURTS && health(&app, hero) == 100.0);
        // Empty for a while.
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
        (0..60 * 3).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 100.0);
        (0..60 * 15).for_each(|_| app.update());
        assert!(health(&app, hero) < 100.0);
    }

    #[test]
    fn where_ember_grows_the_dead_burst() {
        let (mut app, hero, foe) = planted(Dweller::Hollow, Seed::Ember);
        let at = app.world().get::<Body>(foe).unwrap().at;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at + Vec3::Z * 1.5;
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 0.0;
        let hit = Struck { by: hero, victim: foe, at, towards: Vec2::Y, attack: crate::arms::Attack::Bolt, seeds: Default::default(), deadly: true, behind: false };
        app.world_mut().write_message(hit);
        (0..30).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 100.0);
        (0..30).for_each(|_| app.update());
        assert_eq!(health(&app, hero), 100.0 - LAST_HURTS);
    }

    #[test]
    fn the_wind_carries_whoever_jumps_in_it() {
        let fly = |seed: Seed| {
            let (mut app, hero, _, at) = on(seed, false);
            app.update();
            let go = |jump| Intent { jump, jump_held: true, run: true, walk: Vec2::Y, look: Some(Vec2::Y), ..Default::default() };
            *app.world_mut().get_mut::<Intent>(hero).unwrap() = go(true);
            let mut top = 0.0f32;
            for _ in 0..60 * 12 {
                app.update();
                let body = app.world().get::<Body>(hero).unwrap();
                top = top.max(body.at.y - at.y);
                if body.grounded {
                    return (top, body.at.xz().distance(at.xz()));
                }
                *app.world_mut().get_mut::<Intent>(hero).unwrap() = go(false);
            }
            panic!("never came down");
        };
        let (usual, carried) = (fly(Seed::Thorn), fly(Seed::Gale));
        assert!(carried.0 > 6.0 && carried.0 > usual.0 * 3.0, "{carried:?} instead of {usual:?}");
    }

    #[test]
    fn where_thorn_grows_claws_cut_and_where_gale_grows_they_throw() {
        let clawed = |seed: Seed| {
            let (mut app, hero, foe) = planted(Dweller::Hollow, seed);
            let at = app.world().get::<Body>(foe).unwrap().at;
            app.world_mut().get_mut::<Body>(hero).unwrap().at = at - Vec3::Z * 1.4;
            *app.world_mut().get_mut::<Intent>(foe).unwrap() = Intent { attack: true, face: Some(Vec2::NEG_Y), ..Default::default() };
            for _ in 0..90 {
                app.update();
                if health(&app, hero) < 100.0 {
                    return (app.world().get::<Fighter>(hero).unwrap().bleeds, app.world().get::<Body>(hero).unwrap().shove.length());
                }
            }
            panic!("the hollow missed");
        };
        let (thorn, gale) = (clawed(Seed::Thorn), clawed(Seed::Gale));
        assert!(thorn.0 > 0.0 && gale.0 == 0.0 && gale.1 > thorn.1 + 3.0, "{thorn:?} and {gale:?}");
    }
}
