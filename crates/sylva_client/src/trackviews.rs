//! The views of `--capture` for the tracks to follow and where `--try tracks` sets the hero down.
//! Each view is of the closest region that has tracks, in the old forest, or in the land its name
//! ends with (`-clouds`, `-canyon`, `-hollow`). And the acts of `--motion`, played by a beast that
//! follows no trail.

use crate::{
    camera::Orbit,
    capture::{Capture, View},
    tracks::Puppet,
};
use bevy::prelude::*;
use sylva_sim::{
    Body, Intent, Player,
    fight::Vitals,
    tracks::{Beast, Doing, Mind},
    Place,
};
use sylva_worldgen::{Biome, HOME, RegionId, Site, Terrain, World, detours::turned, tracks::chest_spot};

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

views!(("tracks-road", -0.36, 7.0), ("tracks-sign", -0.34, 4.5), ("tracks-beast", -0.3, 6.0), ("tracks-looks", -0.3, 7.0), ("tracks-kneels", -0.34, 6.0), ("tracks-night", -0.3, 7.0), ("tracks-map", -0.3, 7.0));

/// The closest region of a land that has tracks.
fn closest(land: &Terrain, biome: Biome) -> Option<Site> {
    let mut near: Vec<RegionId> = (-9..=9).flat_map(|x| (-9..=9).map(move |y| RegionId::new(x, y))).filter(|id| land.biome(*id) == biome && land.tracked(*id)).collect();
    near.sort_by_key(|id| (id.x * id.x + id.y * id.y, id.x, id.y));
    near.into_iter().map(|id| Site::new(*land, id)).find(|site| site.tracks.is_some())
}

fn facing(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}

/// Where to stand so that nothing hides what is looked at.
fn clear(world: &World, land: &Terrain, from: Vec2, to: Vec2, back: f32) -> Vec2 {
    let ground = land.surface(to.x, to.y);
    let open = |from: Vec2| {
        let eye = from + (from - to).normalize_or_zero() * back;
        (0..=40).map(|i| eye.lerp(to, i as f32 / 40.0 * 0.75)).all(|p| !world.blocked(p, 1.0) && world.floor(p.x, p.y, ground) < ground + 2.2)
    };
    [0.0f32, 0.3, -0.3, 0.6, -0.6, 0.9, -0.9, 1.3, -1.3].into_iter().map(|turn| to + Vec2::from_angle(turn).rotate(from - to)).find(|at| open(*at)).unwrap_or(from)
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let (rest, biome) = match () {
        _ if name.ends_with("-clouds") => (name.trim_end_matches("-clouds"), Biome::CloudSea),
        _ if name.ends_with("-canyon") => (name.trim_end_matches("-canyon"), Biome::RedCanyon),
        _ if name.ends_with("-hollow") => (name.trim_end_matches("-hollow"), Biome::Hollow),
        _ => (name, Biome::OldForest),
    };
    let what = rest.strip_prefix("tracks-")?;
    let site = closest(land, biome)?;
    let tracks = site.tracks.as_ref()?;
    let first = tracks.rests[0];
    let (middle, yaw) = (first.at.xz(), first.yaw);
    let mut world = World::new(land.seed);
    world.follow(&[middle]);
    let beside = |x: f32, z: f32| middle + turned(yaw, Vec2::new(x, z));
    let (from, to, back) = match what {
        "road" | "map" => {
            let way = &tracks.stretches[0];
            let start = way[0];
            let to = way[way.len().min(7) - 1];
            (start - (to - start).normalize_or_zero() * 4.0, to, 7.0)
        }
        "sign" => {
            let sign = tracks.signs[0].at.xz();
            let way = &tracks.stretches[0];
            let from = way[way.len().saturating_sub(4)];
            let back = (from - sign).normalize_or_zero();
            // A little to one side, or the hero stands in front of it.
            (sign + back * 4.2, sign + back.perp() * 2.2, 4.5)
        }
        "beast" | "night" => (beside(6.0, -5.0), beside(-1.2, -1.2), 6.0),
        "looks" => (beside(2.0, -9.0), beside(-1.4, -0.8), 7.0),
        "kneels" => (chest_spot(middle, yaw, 1.0).0 + turned(yaw, Vec2::new(2.6, -2.6)), beside(1.0, -0.6), 6.0),
        _ => return None,
    };
    let from = clear(&world, land, from, to, back);
    Some((Vec3::new(from.x, land.surface(from.x, from.y), from.y), facing(to - from)))
}

/// Its beasts do as each view asks and no more.
pub fn stage(capture: Res<Capture>, mut commands: Commands, mut beasts: Query<(Entity, &mut Beast, Has<Mind>)>) {
    let Some((view, _)) = capture.current() else { return };
    if !view.name.starts_with("tracks-") {
        return;
    }
    let doing = if view.name.starts_with("tracks-looks") {
        Doing::Looks
    } else if view.name.starts_with("tracks-kneels") {
        Doing::Kneels
    } else {
        Doing::Dozes
    };
    for (entity, mut beast, minded) in &mut beasts {
        if minded {
            commands.entity(entity).remove::<Mind>();
        }
        if beast.doing != doing || beast.rest != 0 {
            (beast.doing, beast.rest, beast.side) = (doing, 0, 1);
        }
    }
}

/// `--try tracks`: on the road where they begin, looking along them.
pub fn try_out(mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Intent, &mut Vitals), With<Player>>) {
    let Some((at, yaw)) = spot(&place.0.terrain, "tracks-road") else { return };
    place.0.follow(&[at.xz()]);
    for (mut body, _, mut vitals) in &mut heroes {
        *body = Body { yaw, ..Body::new(at) };
        vitals.return_to(at);
        orbit.yaw = yaw;
    }
}

const ACTS: [&str; 3] = ["beast-walk", "beast-look", "beast-kneel"];

pub fn is_act(act: &str) -> bool {
    ACTS.contains(&act)
}

/// Sets a beast side on in front of the hero, in place of the one of the act before. It takes its
/// cue by itself (`rehearse`).
pub fn enter(act: &str, commands: &mut Commands, home: Vec3) {
    let cue = match act {
        "beast-walk" => Doing::Trots,
        "beast-look" => Doing::Stirs,
        "beast-kneel" => Doing::Kneels,
        _ => return,
    };
    let doing = if cue == Doing::Trots { cue } else { Doing::Dozes };
    let beast = Beast { region: HOME, rest: 0, doing, gone: 0, side: 1 };
    commands.spawn((beast, Puppet { at: home, yaw: 0.0, cue, clock: 0.0 }));
}

/// The beasts of `--motion`: one at a time, each given its cue after a second.
pub fn rehearse(mut commands: Commands, time: Res<Time>, mut puppets: Query<(Entity, &mut Beast, &mut Puppet)>, mut heroes: Query<&mut Visibility, With<Player>>) {
    // It stands where the hero does, which the camera looks at.
    if !puppets.is_empty() {
        heroes.iter_mut().for_each(|mut hero| *hero = Visibility::Hidden);
    }
    let came = puppets.iter_mut().any(|(.., puppet)| puppet.is_added());
    for (entity, mut beast, mut puppet) in &mut puppets {
        if came && !puppet.is_added() {
            commands.entity(entity).despawn();
            continue;
        }
        puppet.clock += time.delta_secs();
        if puppet.cue == Doing::Stirs && puppet.clock > 1.0 + sylva_sim::tracks::STIRS {
            beast.doing = Doing::Looks;
        } else if puppet.clock > 1.0 && beast.doing == Doing::Dozes {
            beast.doing = puppet.cue;
        }
    }
}
