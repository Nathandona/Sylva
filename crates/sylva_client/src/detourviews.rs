//! The views of `--capture` for the caravans and the towers, and where `--try caravan` and
//! `--try tower` set the hero down. Each view is of the closest region that has one, in the old
//! forest, or in the land its name ends with (`-clouds`, `-canyon`, `-hollow`).

use crate::{
    camera::Orbit,
    capture::{Capture, View},
};
use bevy::prelude::*;
use sylva_sim::{Body, Intent, Place, Player, fight::Vitals, foe::Foe, loot::Chest, wild::Lair};
use sylva_worldgen::{Biome, Find, FindKind, RegionId, Site, Terrain, World, detours::turned};

macro_rules! views {
    ($(($name:literal, $pitch:literal, $back:literal)),*) => {
        pub const VIEWS: &[View] = &[$(
            View { name: $name, at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-clouds"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-canyon"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
            View { name: concat!($name, "-hollow"), at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $back, walk: Vec2::ZERO },
        )*];
    };
}

views!(
    ("caravan-road", -0.14, 7.0), ("caravan-near", -0.3, 7.5), ("caravan-porters", -0.34, 4.0), ("caravan-freed", -0.3, 5.0), ("caravan-night", -0.14, 7.0),
    ("tower-road", 0.08, 8.0), ("tower-foot", 0.14, 9.0), ("tower-up", -0.2, 7.0), ("tower-in", -0.25, 6.0), ("tower-ledge", -0.2, 6.5), ("tower-top", -0.3, 7.5), ("tower-night", 0.08, 8.0)
);

/// The closest region of a land that has this, and the place itself.
fn closest(land: &Terrain, biome: Biome, kind: FindKind) -> Option<(Site, Find)> {
    let mut near: Vec<RegionId> = (-9..=9).flat_map(|x| (-9..=9).map(move |y| RegionId::new(x, y))).filter(|id| land.biome(*id) == biome && land.detour(*id) == Some(kind)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter().find_map(|id| {
        let site = Site::new(*land, id);
        let find = site.finds.iter().find(|find| find.kind == kind)?.clone();
        Some((site, find))
    })
}

fn facing(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let (rest, biome) = match () {
        _ if name.ends_with("-clouds") => (name.trim_end_matches("-clouds"), Biome::CloudSea),
        _ if name.ends_with("-canyon") => (name.trim_end_matches("-canyon"), Biome::RedCanyon),
        _ if name.ends_with("-hollow") => (name.trim_end_matches("-hollow"), Biome::Hollow),
        _ => (name, Biome::OldForest),
    };
    let (of, what) = rest.split_once('-')?;
    let kind = match of {
        "caravan" => FindKind::Caravan,
        "tower" => FindKind::Tower,
        _ => return None,
    };
    let (site, find) = closest(land, biome, kind)?;
    let middle = find.at.xz();
    let look = |from: Vec2, to: Vec2| Some((Vec3::new(from.x, land.surface(from.x, from.y), from.y), facing(to - from)));
    // Its road side: a caravan looks that way, a tower turns its first stair to it.
    let road = turned(find.yaw, if kind == FindKind::Caravan { Vec2::NEG_Y } else { Vec2::Y });
    let beside = |x: f32, z: f32| middle + turned(find.yaw, Vec2::new(x, z));
    if let Some(tower) = &site.tower {
        let on = |x: f32, y: f32, z: f32, way: Vec2| {
            let at = tower.out(x, y, z);
            Some((at, facing(turned(tower.yaw, way))))
        };
        return match what {
            "road" | "night" => look(middle + road * 26.0 + road.perp() * 9.0, middle),
            "foot" => look(beside(-9.0, 9.0), beside(-1.0, 0.0)),
            "up" => on(4.25, 5.0, 1.75, Vec2::new(-0.25, -1.0)),
            "in" => on(-2.0, 8.75, 0.5, Vec2::new(0.5, -1.0)),
            "ledge" => on(-4.25, 13.0, -2.75, Vec2::new(0.0, 1.0)),
            "top" => on(-1.75, 15.0, 1.75, Vec2::new(1.0, -0.45)),
            _ => None,
        };
    }
    let (from, to, back) = match what {
        "road" | "night" => (middle + road * 17.0 + road.perp() * 3.0, middle - road.perp() * 3.5, 7.0),
        "near" => (beside(-2.0, -8.5), beside(0.3, 0.0), 7.5),
        "porters" => (beside(3.0, 4.6), beside(-1.7, 3.0), 4.0),
        "freed" => (beside(1.6, 5.2), beside(-2.2, 3.2), 5.0),
        _ => return None,
    };
    let from = clear(land, from, to, back);
    look(from, to)
}

/// Where to stand so that neither a trunk, a stem nor a rise hides what is looked at: the asked
/// place, or else one turned around it. The camera hangs `back` metres behind.
pub fn clear(land: &Terrain, from: Vec2, to: Vec2, back: f32) -> Vec2 {
    let mut world = World::new(land.seed);
    world.follow(&[to]);
    let ground = land.surface(to.x, to.y);
    let open = |from: Vec2| {
        let eye = from + (from - to).normalize_or_zero() * back;
        (0..=40).map(|i| eye.lerp(to, i as f32 / 40.0 * 0.8)).all(|p| !world.blocked(p, 1.2) && world.floor(p.x, p.y, ground) < ground + 2.5)
    };
    [0.0f32, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6].into_iter().map(|turn| to + Vec2::from_angle(turn).rotate(from - to)).find(|at| open(*at)).unwrap_or(from)
}

/// The views of the porters on their feet: those around the cart are gone and the chest free. And
/// those where they cower: nobody comes at the hero.
#[allow(clippy::type_complexity)]
pub fn stage(mut quiet: Local<bool>, mut commands: Commands, capture: Res<Capture>, place: Res<Place>, mut chests: Query<(&Lair, &mut Chest)>, foes: Query<(Entity, &Lair), With<Foe>>) {
    let Some((view, _)) = capture.current() else { return };
    let empty = view.name.starts_with("caravan-") && (view.name.contains("freed") || view.name.contains("porters"));
    // Nobody comes to stand in front of them.
    match (empty, *quiet) {
        (true, false) => commands.insert_resource(sylva_sim::wild::Quiet),
        (false, true) => commands.remove_resource::<sylva_sim::wild::Quiet>(),
        _ => {}
    }
    *quiet = empty;
    if !empty {
        return;
    }
    for site in place.0.sites() {
        for find in site.finds.iter().filter(|find| find.kind == FindKind::Caravan) {
            for (foe, _) in foes.iter().filter(|(_, lair)| lair.region == site.id && find.lairs.contains(&lair.which)) {
                commands.entity(foe).try_despawn();
            }
            for (_, mut chest) in chests.iter_mut().filter(|(lair, _)| lair.region == site.id && Some(lair.which) == find.chest) {
                if view.name.contains("freed") {
                    chest.seal = None;
                }
            }
        }
    }
}

/// `--try caravan` and `--try tower`: on the way to the closest one, looking at it.
pub fn try_out(name: &'static str) -> impl Fn(ResMut<Place>, ResMut<Orbit>, Query<(&mut Body, &mut Intent, &mut Vitals), With<Player>>) {
    move |mut place, mut orbit, mut heroes| {
        let Some((at, yaw)) = spot(&place.0.terrain, &format!("{name}-road")) else { return };
        place.0.follow(&[at.xz()]);
        for (mut body, _, mut vitals) in &mut heroes {
            *body = Body { yaw, ..Body::new(at) };
            vitals.return_to(at);
            orbit.yaw = yaw;
        }
    }
}
