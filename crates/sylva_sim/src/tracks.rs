//! The beast at the end of the tracks (`tracks.rs` of the world says where). It is no enemy: it has
//! no body that a blow, a spell or an aim could know of, and nothing can kill or lose it. It dozes
//! and raises its head now and then, with a sign a good moment before it looks. Who moves near it
//! while it looks is seen, and it trots on to its next resting place. There are three: at the last
//! it is too tired to run. Reached, it kneels for good, and the chest on its back is opened.

use crate::{
    Body, Intent, Place, Player,
    fight::Vitals,
    finds::Seal,
    loot::Chest,
    region::Regions,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{FindKind, RegionId, Solid, Tracks, World, detours::turned, tracks};

/// Whoever moves this close to it while it looks is seen, in metres from its middle.
pub const SEES: f32 = 12.0;
/// A hero this close while it dozes makes it raise its head soon, and one this close to it now and
/// then.
pub const HEARS: f32 = 20.0;
pub const WATCHES: f32 = 38.0;
/// Whoever comes this close is at its side, and it kneels.
pub const REACH: f32 = 4.0;
/// Seconds it dozes after a look before a hero who is close makes it look again, and before it
/// looks again when nobody is.
pub const DOZES: (f32, f32) = (3.5, 7.0);
/// Seconds between the sign and the look, how long it looks, and how long whoever moves has before
/// it counts: what a guest sees comes late, and so do their keys.
pub const STIRS: f32 = 1.5;
pub const LOOKS: f32 = 2.6;
pub const GRACE: f32 = 0.6;
/// Seconds of moving that are seen: a nudge is not.
const SEEN: f32 = 0.12;
/// Seconds to sigh, to get up, and to settle down again.
pub const SIGHS: f32 = 1.8;
pub const RISES: f32 = 1.2;
pub const SETTLES: f32 = 1.4;
/// Metres a second, off without haste.
pub const TROT: f32 = 4.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Doing {
    Dozes,
    /// The sign: it is about to look.
    Stirs,
    Looks,
    /// It saw, and is too tired to run.
    Sighs,
    Rises,
    Trots,
    Settles,
    /// Reached, for good.
    Kneels,
}

/// The beast of a region, as everyone is told of it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Beast {
    pub region: RegionId,
    /// The resting place it is at, or leaves from.
    pub rest: u8,
    pub doing: Doing,
    /// How far it has trotted, in parts of 255.
    pub gone: u8,
    /// The side its chest is taken from: 1 or -1.
    pub side: i8,
}

/// What only the rules need to know of it.
#[derive(Component, Default, Debug)]
pub struct Mind {
    /// Seconds in what it does.
    since: f32,
    /// Seconds somebody has moved in sight.
    moved: f32,
    /// It looked since it came to rest: it dozes a while before it does again.
    looked: bool,
    along: f32,
}

/// The way of a flight, in metres.
pub fn flight(tracks: &Tracks, rest: u8) -> f32 {
    tracks.flights[rest as usize].windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// Where a beast is and where it faces, `along` metres into its flight if it trots.
pub fn pose(tracks: &Tracks, beast: &Beast, along: f32) -> (Vec2, f32) {
    if beast.doing == Doing::Trots && beast.rest < 2 {
        let (at, yaw, _) = tracks.along(beast.rest as usize, along);
        (at, yaw)
    } else {
        let rest = tracks.rests[beast.rest.min(2) as usize];
        (rest.at.xz(), rest.yaw)
    }
}

fn tracks_of(world: &World, region: RegionId) -> Option<&Tracks> {
    world.site(region)?.tracks.as_ref()
}

/// The beasts come with their regions, where this world has got with them.
pub(crate) fn lay(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, beasts: Query<(Entity, &Beast)>) {
    if !place.is_changed() {
        return;
    }
    for (entity, beast) in &beasts {
        if place.0.site(beast.region).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        if site.tracks.is_none() || beasts.iter().any(|(_, beast)| beast.region == site.id) {
            continue;
        }
        let (ran, knelt) = regions.tracks.get(&(site.id.x, site.id.y)).copied().unwrap_or_default();
        let doing = if knelt { Doing::Kneels } else { Doing::Dozes };
        commands.spawn((Beast { region: site.id, rest: ran.min(2), doing, gone: 0, side: 1 }, Mind::default()));
    }
}

/// What it does, tick after tick. A beast that was reached stays for good.
pub(crate) fn mind(
    time: Res<Time>,
    place: Res<Place>,
    mut regions: ResMut<Regions>,
    mut beasts: Query<(&mut Beast, &mut Mind)>,
    heroes: Query<(&Body, &Intent, &Vitals), With<Player>>,
) {
    let dt = time.delta_secs();
    for (mut beast, mut mind) in &mut beasts {
        let Some(tracks) = tracks_of(&place.0, beast.region) else { continue };
        if beast.doing == Doing::Kneels {
            continue;
        }
        mind.since += dt;
        let (middle, yaw) = pose(tracks, &beast, mind.along);
        let here = tracks.rests[beast.rest as usize].at.y;
        // Where each hero stands, and whether they are on the move: by their feet, or by their keys
        // when something stops them.
        let around = heroes.iter().filter(|(_, _, vitals)| !vitals.is_down() && vitals.arriving == 0.0).map(|(body, intent, _)| {
            let moving = (body.at - body.before).length() > 0.6 * dt || intent.walk.length_squared() > 0.01;
            (body.at, body.at.xz().distance(middle), moving)
        });
        let near = around.clone().map(|(_, gap, _)| gap).fold(f32::MAX, f32::min);
        let beside = around.clone().filter(|(at, gap, _)| *gap < REACH && (at.y - here).abs() < 3.0).min_by(|a, b| a.1.total_cmp(&b.1));
        let tired = beast.rest >= 2;
        let still = matches!(beast.doing, Doing::Dozes) || tired && matches!(beast.doing, Doing::Stirs | Doing::Looks | Doing::Sighs);
        let region = (beast.region.x, beast.region.y);
        if let Some((at, ..)) = beside.filter(|_| still) {
            let right = turned(yaw, Vec2::X);
            beast.side = if (at.xz() - middle).dot(right) < 0.0 { -1 } else { 1 };
            beast.doing = Doing::Kneels;
            regions.tracks.insert(region, (beast.rest, true));
            continue;
        }
        let next = match beast.doing {
            Doing::Dozes => {
                let close = near < HEARS && (!mind.looked || mind.since > DOZES.0);
                (close || near < WATCHES && mind.since > DOZES.1).then_some(Doing::Stirs)
            }
            Doing::Stirs => (mind.since >= STIRS).then_some(Doing::Looks),
            Doing::Looks => {
                let seen = mind.since > GRACE && around.clone().any(|(_, gap, moving)| moving && gap < SEES);
                mind.moved = if seen { mind.moved + dt } else { 0.0 };
                if mind.moved >= SEEN {
                    Some(if tired {
                        Doing::Sighs
                    } else {
                        // Kept at once: a game left while it runs finds it where it was going.
                        regions.tracks.insert(region, (beast.rest + 1, false));
                        Doing::Rises
                    })
                } else {
                    (mind.since >= LOOKS).then_some(Doing::Dozes)
                }
            }
            Doing::Sighs => (mind.since >= SIGHS).then_some(Doing::Dozes),
            Doing::Rises => (mind.since >= RISES).then_some(Doing::Trots),
            Doing::Trots => {
                mind.along += TROT * dt;
                let long = flight(tracks, beast.rest);
                // Told some thirty times on the way: guests carry on between.
                let gone = (mind.along / long * 255.0).min(255.0) as u8;
                if gone >= beast.gone.saturating_add(8) {
                    beast.gone = gone;
                }
                (mind.along >= long).then_some(Doing::Settles)
            }
            Doing::Settles => (mind.since >= SETTLES).then_some(if near < HEARS { Doing::Stirs } else { Doing::Dozes }),
            Doing::Kneels => None,
        };
        let Some(next) = next else { continue };
        if beast.doing == Doing::Trots {
            (beast.rest, beast.gone) = (beast.rest + 1, 0);
            mind.along = 0.0;
        }
        mind.looked = matches!(beast.doing, Doing::Looks | Doing::Sighs);
        (beast.doing, mind.since, mind.moved) = (next, 0.0, 0.0);
    }
}

/// The chest goes where its beast goes, and opens to whoever once it kneels.
pub(crate) fn carry(place: Res<Place>, beasts: Query<&Beast>, mut chests: Query<(&Lair, &mut Chest)>) {
    for beast in &beasts {
        let Some(site) = place.0.site(beast.region) else { continue };
        let Some((tracks, which)) = site.tracks.as_ref().zip(site.finds.iter().find(|find| find.kind == FindKind::Tracks).and_then(|find| find.chest)) else { continue };
        let Some((_, mut chest)) = chests.iter_mut().find(|(lair, _)| lair.region == beast.region && lair.which == which) else { continue };
        // While it trots nobody is beside it: its chest goes ahead to where it will lie.
        let rest = tracks.rests[if beast.doing == Doing::Trots { beast.rest as usize + 1 } else { beast.rest as usize }.min(2)];
        let (at, yaw) = tracks::chest_spot(rest.at.xz(), rest.yaw, beast.side as f32);
        let at = Vec3::new(at.x, place.0.floor(at.x, at.y, rest.at.y + 1.0), at.y);
        let seal = (beast.doing != Doing::Kneels && !chest.open).then_some(Seal::Beast);
        if chest.at != at || chest.yaw != yaw || chest.seal != seal {
            (chest.at, chest.yaw, chest.seal) = (at, yaw, seal);
        }
    }
}

/// A beast at rest stops whoever walks into it. Outside the phases: a guest does the same with what
/// it was told, or it would walk through and be brought back.
pub(crate) fn bulk(mut place: ResMut<Place>, beasts: Query<&Beast>) {
    let solids: Vec<Solid> = beasts
        .iter()
        .filter(|beast| beast.doing != Doing::Trots)
        .filter_map(|beast| Some((beast, tracks_of(&place.0, beast.region)?)))
        .flat_map(|(beast, tracks)| {
            let (middle, yaw) = pose(tracks, beast, 0.0);
            tracks::BODY.into_iter().map(move |(at, radius)| Solid::round(middle + turned(yaw, at), radius))
        })
        .collect();
    let same = place.0.beasts().len() == solids.len() && place.0.beasts().iter().zip(&solids).all(|(a, b)| a.at == b.at);
    if !same {
        place.bypass_change_detection().0.set_beasts(solids);
    }
}

#[cfg(test)]
#[path = "tracks_tests.rs"]
mod tests;
