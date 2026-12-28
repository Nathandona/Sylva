//! Says what there is to do next, once each time it changes (the simulation decides what it is).
//! Also where the camera stands to look at the way of a new hero, for `--capture`.

use crate::{
    notice::{Notice, Notices},
    settings::Settings,
};
use bevy::prelude::*;
use sylva_sim::{Body, Place, Player, SimSystems, arms::Arms, goal::{Goal, goal}, region::Regions};
use sylva_worldgen::{Dweller, Lesson, World};

pub struct GoalPlugin;

impl Plugin for GoalPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, say.after(SimSystems).run_if(not(resource_exists::<crate::journey::AtTitle>)));
    }
}

/// Whoever turned the lessons off is told nothing.
fn say(
    me: Res<crate::Me>,
    settings: Res<Settings>,
    place: Res<Place>,
    regions: Res<Regions>,
    heroes: Query<(&Player, &Body, &Arms)>,
    mut notices: ResMut<Notices>,
    mut said: Local<Option<(i32, Goal)>>,
) {
    let Some((_, body, arms)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    // Down in the rooms there is nowhere else to go.
    if crate::roots::below(body.at) {
        notices.waiting.retain(|notice| !matches!(notice, Notice::Goal(..)));
        return;
    }
    let now = goal(&place.0.terrain, &regions, arms.hearts, body.at).filter(|_| settings.goals).map(|goal| (place.0.terrain.seed, goal));
    if now == *said {
        return;
    }
    *said = now;
    // Only the latest one is worth saying.
    notices.waiting.retain(|notice| !matches!(notice, Notice::Goal(..)));
    notices.waiting.extend(now.map(|(world, goal)| Notice::Goal(goal, world)));
}

/// How far behind a lesson the camera stands, in metres.
const BACK: f32 = 7.5;
const ASIDE: f32 = 1.8;

/// Where one stands for the views of the way (`n-start`, `n-chest`...), and which way one looks.
pub fn spot(world: &World, name: &str) -> Option<(Vec3, f32)> {
    let home = world.home();
    let look = |from: Vec3, to: Vec3| {
        let way = to - from;
        let at = Vec3::new(from.x, world.terrain.surface(from.x, from.z), from.z);
        (at, (-way.x).atan2(-way.z))
    };
    let lesson = match name {
        "n-start" | "n-goal" => return home.steps.first().map(|first| look(home.start, first.at)),
        "n-hollow" => Lesson::Hollow,
        "n-chest" => Lesson::Chest,
        // Whoever is wanted in two of the regions beside the first one.
        "w-east" | "w-north" => {
            let region = if name == "w-east" { sylva_worldgen::RegionId::X } else { sylva_worldgen::RegionId::NEG_Y };
            let at = sylva_worldgen::site::Site::new(world.terrain, region).wanted?;
            return Some(look(at + Vec3::new(3.5, 0.0, 6.0), at));
        }
        "n-boulder" => Lesson::Boulder,
        "n-thistle" => Lesson::Thistle,
        "n-spring" => Lesson::Spring,
        "n-pair" => Lesson::Pair,
        "n-root" => return Some(look(home.rest + Vec3::new(-2.0, 0.0, 7.0), home.heart_tree)),
        "8-stalker" => {
            let (_, at) = home.lairs.iter().find(|(who, _)| *who == Dweller::Stalker)?;
            return Some(look(*at + Vec3::new(0.8, 0.0, 3.7), *at));
        }
        _ => return None,
    };
    let which = home.steps.iter().position(|step| step.lesson == lesson)?;
    let at = home.steps[which].at;
    let before = which.checked_sub(1).map_or(home.start, |before| home.steps[before].at);
    let back = (before - at).with_y(0.0).normalize_or(Vec3::Z);
    // A little to one side, or the hero would stand in front of it.
    let aside = Vec3::new(-back.z, 0.0, back.x) * ASIDE;
    let from = at + back * BACK + aside;
    Some(look(from, at + aside * 0.4))
}
