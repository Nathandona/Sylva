//! The puzzle of the sunken temple: a stone wheel raises or lowers the water of its hall, lily pads
//! float on it, and a blow pushes a pad to the next square. Where the squares, the gates and the
//! wheels are is the plan of the hall (`sylva_worldgen/src/temple.rs`): the rules here know
//! nothing else, so another hall is only another plan.
//!
//! What has to be told to a guest is in `Sluice`, which changes only when somebody does something.
//! Every machine moves its own water and pads towards it (`flow`), and stands on what it moved.

use crate::{
    arms::Arms,
    arms::{Attack, Seed},
    Body, Gait, movement, Intent, Place, Player,
    fight::{Fighter, Vitals},
    loot::Luck,
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::{HashMap, HashSet, VecDeque};
use sylva_worldgen::{
    Great, GreatKind, RegionId,
    temple::{CELL, HIGH, Hall, LOW, PAD, UPPER},
};

/// How fast the water moves, slow enough to be watched, and how fast a pad glides.
pub const TIDE: f32 = 0.6;
pub const GLIDE: f32 = 3.0;
/// From how far a wheel is turned, and from how far off its edge a blow reaches a pad.
pub const WHEEL_REACH: f32 = 4.2;
const BLOW_REACH: f32 = 2.5;
/// Seconds a pad that frost has taken stays where it is.
const HOLDS: f32 = 8.0;
/// When in an attack the blow is struck.
const STRUCK: f32 = 0.15;
/// How deep feet may be before the water takes someone.
const DEEP: f32 = 0.3;
/// Seconds without anything moving before fireflies show the next thing to do.
const PATIENCE: f32 = 180.0;
/// A temple is there this close to a hero.
const WAKES: f32 = 90.0;

/// The state of one temple, as the host decides it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sluice {
    pub region: RegionId,
    /// Whether the water of each hall is high, or on its way there.
    pub high: [bool; 2],
    /// The square the pad of each hall lies on, or glides to.
    pub pads: [u8; 2],
    /// Whether frost holds the pad of each hall, so that no blow moves it. It lets go by itself.
    pub held: [bool; 2],
    /// Where the fireflies gather: the hall, and whether it is a wheel rather than the pad.
    pub hint: Option<(u8, bool)>,
}

/// The water and the pads as they are now, on this machine.
#[derive(Component, Clone, Copy, Debug)]
pub struct Flow {
    /// Over the bed.
    pub level: [f32; 2],
    /// The middle of each pad, and what it did in the last tick.
    pub pads: [Vec2; 2],
    pub drift: [Vec2; 2],
}

impl Flow {
    /// The height a pad is stood on.
    pub fn top(&self, great: &Great, hall: usize) -> f32 {
        great.at.y + self.level[hall] + PAD
    }

    /// Water and pads are where they were told to be.
    pub fn at_rest(&self, great: &Great, sluice: &Sluice) -> bool {
        (0..great.halls.len()).all(|i| (self.level[i] - level_of(sluice.high[i])).abs() < 0.001 && self.pads[i].distance(place_of(great, i, sluice.pads[i])) < 0.001)
    }
}

/// What a hero keeps in mind of the water: the last dry stone, and the last no water reaches.
#[derive(Component, Clone, Copy, Debug)]
pub struct Ashore {
    stone: Vec3,
    high: Vec3,
    /// Of the attack under way, to know when it is struck.
    since: f32,
}

fn level_of(high: bool) -> f32 {
    if high { HIGH } else { LOW }
}

/// The middle of a square of a hall, in the world.
pub fn place_of(great: &Great, hall: usize, cell: u8) -> Vec2 {
    great.world(great.halls[hall].cells[cell as usize])
}

/// Whether a point of the world is over the water of a hall.
pub fn over_water(great: &Great, hall: &Hall, p: Vec2) -> bool {
    let q = great.local(p);
    q.cmpgt(hall.min).all() && q.cmplt(hall.max).all()
}

fn great_of(place: &Place, region: RegionId) -> Option<std::sync::Arc<Great>> {
    place.0.site(region)?.great.clone().filter(|great| great.kind == GreatKind::Temple)
}

// The rules of one hall: what a wheel and a blow do, whoever and whatever draws them.

/// The water of a hall and the square of its pad.
pub type State = (bool, u8);

/// The square a blow of this direction sends a pad to, if it can go: `way` is in the frame of the
/// hall. A gate under water lets nothing through.
pub fn pushed(hall: &Hall, (high, pad): State, way: Vec2) -> Option<u8> {
    let way = if way.x.abs() > way.y.abs() { Vec2::new(way.x.signum(), 0.0) } else { Vec2::new(0.0, way.y.signum()) };
    hall.links.iter().find_map(|&(a, b, gated)| {
        let other = if a == pad { b } else if b == pad { a } else { return None };
        let towards = (hall.cells[other as usize] - hall.cells[pad as usize]).normalize_or_zero();
        (towards.dot(way) > 0.9 && !(gated && high)).then_some(other)
    })
}

/// Whether a pad on this square, with the water high, carries to the floor the hall is crossed for.
pub fn lands(hall: &Hall, (high, pad): State) -> bool {
    let at = hall.cells[pad as usize];
    high && at.distance(at.clamp(hall.goal.0, hall.goal.1)) < CELL * 0.5 + 0.2
}

/// The first thing to do on a shortest way from here to the floor to be reached: true for a wheel,
/// false for a blow at the pad.
pub fn next_step(hall: &Hall, from: State) -> Option<bool> {
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([(from, None)]);
    while let Some((state, first)) = queue.pop_front() {
        if lands(hall, state) {
            return Some(first.unwrap_or(false));
        }
        let turned = std::iter::once(((!state.0, state.1), true));
        let pushes = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().filter_map(|way| pushed(hall, state, way).map(|to| ((state.0, to), false)));
        for (to, wheel) in turned.chain(pushes) {
            if seen.insert(to) {
                queue.push_back((to, first.or(Some(wheel))));
            }
        }
    }
    None
}

// The systems.

/// A temple comes to life when somebody is near, as it was left or as it starts.
pub(crate) fn wake(mut commands: Commands, place: Res<Place>, heroes: Query<&Body, With<Player>>, there: Query<&Sluice>) {
    for site in place.0.sites() {
        let Some(great) = site.great.as_ref().filter(|great| great.kind == GreatKind::Temple) else { continue };
        let near = heroes.iter().any(|hero| hero.at.xz().distance(great.at.xz()) < WAKES);
        if near && !there.iter().any(|sluice| sluice.region == site.id) {
            let mut pads = [0; 2];
            for (pad, hall) in pads.iter_mut().zip(&great.halls) {
                *pad = hall.start;
            }
            commands.spawn(Sluice { region: site.id, high: [false; 2], pads, held: [false; 2], hint: None });
        }
    }
}

/// Water and pads move towards what was decided, and become something to stand on. On every
/// machine, host or guest.
pub(crate) fn flow(mut commands: Commands, time: Res<Time>, mut place: ResMut<Place>, mut temples: Query<(Entity, &Sluice, Option<&mut Flow>)>) {
    if temples.is_empty() {
        // Nothing left to stand on of one that is gone.
        if !place.0.floats().is_empty() {
            place.bypass_change_detection().0.set_floats(Vec::new());
        }
        return;
    }
    let dt = time.delta_secs();
    let mut floats = Vec::new();
    for (entity, sluice, flow) in &mut temples {
        let Some(great) = great_of(&place, sluice.region) else { continue };
        let target = |i: usize| place_of(&great, i, sluice.pads[i]);
        let mut now = match &flow {
            Some(flow) => **flow,
            // Come upon as it is.
            None => Flow { level: sluice.high.map(level_of), pads: [target(0), target(1)], drift: [Vec2::ZERO; 2] },
        };
        for i in 0..great.halls.len() {
            let rise = level_of(sluice.high[i]) - now.level[i];
            now.level[i] += rise.clamp(-TIDE * dt, TIDE * dt);
            let before = now.pads[i];
            now.pads[i] = before.move_towards(target(i), GLIDE * dt);
            now.drift[i] = now.pads[i] - before;
            let half = Vec2::splat(CELL / 2.0);
            floats.push((now.pads[i] - half, now.pads[i] + half, now.top(&great, i)));
        }
        match flow {
            Some(mut flow) => *flow = now,
            None => {
                commands.entity(entity).insert(now);
            }
        }
    }
    // Only when something moved: whoever watches the land for changes is not to be woken.
    if place.0.floats() != floats {
        place.bypass_change_detection().0.set_floats(floats);
    }
}

/// Who rides a pad goes with it, unless something stands in the way at their height: the round
/// gate is too low to ride under, so the pad goes on and leaves them to the water.
pub(crate) fn carry(place: Res<Place>, temples: Query<(&Sluice, &Flow)>, mut heroes: Query<(&mut Body, &Gait), With<Player>>) {
    for (sluice, flow) in &temples {
        let Some(great) = great_of(&place, sluice.region) else { continue };
        for i in 0..great.halls.len() {
            if flow.drift[i] == Vec2::ZERO {
                continue;
            }
            let from = flow.pads[i] - flow.drift[i];
            for (mut body, gait) in &mut heroes {
                let rides = (body.at.xz() - from).abs().max_element() <= CELL / 2.0 && (body.at.y - flow.top(&great, i)).abs() < 0.3;
                let next = body.at + Vec3::new(flow.drift[i].x, 0.0, flow.drift[i].y);
                if rides && movement::floor(&place.0, next.xz(), next.y, gait.radius) - next.y <= 0.3 {
                    body.at = next;
                }
            }
        }
    }
}

/// A wheel in reach is turned by the key that opens things, before anything else takes it.
pub(crate) fn turn(place: Res<Place>, mut temples: Query<&mut Sluice>, mut heroes: Query<(&Body, &mut Intent, &Vitals), With<Player>>) {
    for mut sluice in &mut temples {
        let Some(great) = great_of(&place, sluice.region) else { continue };
        for (body, mut intent, vitals) in &mut heroes {
            if !intent.reach_out || vitals.is_down() {
                continue;
            }
            if let Some(hall) = wheel_in_reach(&great, body.at) {
                intent.reach_out = false;
                sluice.high[hall] = !sluice.high[hall];
                sluice.hint = None;
            }
        }
    }
}

/// The hall whose wheel someone here could turn. The client asks the same, to show the key.
pub fn wheel_in_reach(great: &Great, at: Vec3) -> Option<usize> {
    let inside = at.y > great.at.y && at.y < great.at.y + UPPER + 1.5;
    let q = great.local(at.xz());
    great.halls.iter().position(|hall| inside && hall.wheels.iter().any(|wheel| wheel.distance(q) < WHEEL_REACH))
}

/// A blow that reaches a pad sends it on, the way the blow goes. A spell of wind is such a blow,
/// and a spell of frost holds the pad instead, for a few seconds.
pub(crate) fn blows(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut temples: Query<(Entity, &mut Sluice, &Flow)>,
    mut heroes: Query<(Entity, &Body, &Fighter, Option<&mut Ashore>), With<Player>>,
    mut frozen: Local<HashMap<(Entity, usize), f32>>,
) {
    // Nothing is kept of anyone until there is a temple about.
    if temples.is_empty() {
        return;
    }
    frozen.retain(|&(temple, hall), left| {
        *left -= time.delta_secs();
        let holds = *left > 0.0;
        if let Ok((_, mut sluice, _)) = temples.get_mut(temple)
            && !holds
        {
            sluice.held[hall] = false;
        }
        holds
    });
    for (entity, body, fighter, ashore) in &mut heroes {
        let since = if fighter.swing.is_some() { fighter.since } else { 0.0 };
        let Some(mut ashore) = ashore else {
            commands.entity(entity).insert(Ashore { stone: Vec3::ZERO, high: Vec3::ZERO, since });
            continue;
        };
        let struck = ashore.since < STRUCK && since >= STRUCK;
        ashore.since = since;
        if !struck {
            continue;
        }
        let facing = Vec2::new(-body.yaw.sin(), -body.yaw.cos());
        for (temple, mut sluice, flow) in &mut temples {
            let Some(great) = great_of(&place, sluice.region) else { continue };
            for (i, hall) in great.halls.iter().enumerate() {
                let top = flow.top(&great, i);
                if !over_water(&great, hall, body.at.xz()) || body.at.y < top - PAD - DEEP || body.at.y > top + 2.0 {
                    continue;
                }
                let gap = flow.pads[i] - body.at.xz();
                let off = (gap.abs() - Vec2::splat(CELL / 2.0)).max(Vec2::ZERO).length();
                let on = off == 0.0;
                if !(on || off < BLOW_REACH && gap.normalize_or_zero().dot(facing) > 0.5) || flow.drift[i] != Vec2::ZERO {
                    continue;
                }
                if fighter.swing == Some(Attack::Spell) && fighter.casting.is_some_and(|spell| spell.seed() == Seed::Frost) {
                    sluice.held[i] = true;
                    frozen.insert((temple, i), HOLDS);
                }
                if sluice.held[i] {
                    continue;
                }
                // The frame of the hall is the world turned by quarters.
                let way = great.local(great.at.xz() + facing);
                let Some(to) = pushed(hall, (sluice.high[i], sluice.pads[i]), way) else { continue };
                // A gate is clear once the water is all the way down.
                if flow.level[i] > LOW + 0.05 && hall.links.iter().any(|&(a, b, gated)| gated && [(a, b), (b, a)].contains(&(sluice.pads[i], to))) {
                    continue;
                }
                sluice.pads[i] = to;
                sluice.hint = None;
            }
        }
    }
}

/// Nobody swims: whoever is in deep water is back on the last dry stone, unhurt.
pub(crate) fn ashore(place: Res<Place>, temples: Query<(&Sluice, &Flow)>, mut heroes: Query<(&mut Body, &mut Ashore), With<Player>>) {
    for (sluice, flow) in &temples {
        let Some(great) = great_of(&place, sluice.region) else { continue };
        for (mut body, mut ashore) in &mut heroes {
            for (i, hall) in great.halls.iter().enumerate() {
                if !over_water(&great, hall, body.at.xz()) {
                    continue;
                }
                let surface = great.at.y + flow.level[i];
                let upper = great.at.y + UPPER;
                let riding = (body.at.xz() - flow.pads[i]).abs().max_element() <= CELL / 2.0;
                if body.grounded && !riding && body.at.y > surface + 0.1 {
                    ashore.stone = body.at;
                    if body.at.y > upper - 0.1 {
                        ashore.high = body.at;
                    }
                }
                if body.at.y < surface - DEEP && body.at.y > great.at.y - 1.0 {
                    let entry = great.way[great.way.len() - 1];
                    let dry = [ashore.stone, ashore.high].into_iter().find(|p| great.covers(p.xz(), 0.0) && p.y > surface + 0.1).unwrap_or(entry);
                    *body = Body { yaw: body.yaw, ..Body::new(dry) };
                }
            }
        }
    }
}

/// Whoever first stands on the balcony finds a piece for each hero in the temple, and it is done
/// for this world.
pub(crate) fn win(mut commands: Commands, place: Res<Place>, temples: Query<&Sluice>, mut regions: ResMut<Regions>, mut luck: ResMut<Luck>, mut heroes: Query<(&Player, &Body, &mut Arms)>) {
    for sluice in &temples {
        let region = sluice.region;
        if regions.conquered.contains(&(region.x, region.y)) {
            continue;
        }
        let Some(great) = great_of(&place, region) else { continue };
        let Some(last) = great.halls.last() else { continue };
        let reached = heroes.iter().any(|(_, body, _)| {
            let q = great.local(body.at.xz());
            body.grounded && (body.at.y - great.at.y - UPPER).abs() < 0.2 && q.cmpge(last.goal.0).all() && q.cmple(last.goal.1).all()
        });
        if !reached {
            continue;
        }
        regions.conquered.insert((region.x, region.y));
        // Side by side, by their place among those who are there: a seat is kept for good in a
        // world, so its number says nothing of how many stand here.
        let mut there: Vec<Player> = heroes.iter().filter(|(_, body, _)| great.covers(body.at.xz(), 2.0)).map(|(player, ..)| *player).collect();
        there.sort_unstable_by_key(|player| player.0);
        let middle = (there.len() as f32 - 1.0) / 2.0;
        for (i, player) in there.into_iter().enumerate() {
            let along = great.world(Vec2::new((i as f32 - middle) * 0.8, 0.0)) - great.world(Vec2::ZERO);
            if let Some((.., mut arms)) = heroes.iter_mut().find(|(other, ..)| **other == player) {
                super::award(&mut commands, &mut regions, &mut luck, &place, region, player, &mut arms, great.keep + Vec3::new(along.x, 0.0, along.y));
            }
        }
    }
}

/// After a long while with nothing moving, the next useful thing is shown.
pub(crate) fn hint(time: Res<Time>, place: Res<Place>, regions: Res<Regions>, mut temples: Query<(Entity, &mut Sluice)>, heroes: Query<&Body, With<Player>>, mut stale: Local<HashMap<Entity, (Sluice, f32)>>) {
    for (entity, mut sluice) in &mut temples {
        let Some(great) = great_of(&place, sluice.region) else { continue };
        let inside: Vec<Vec2> = heroes.iter().filter(|body| great.covers(body.at.xz(), 0.0) && body.at.y > great.at.y).map(|body| great.local(body.at.xz())).collect();
        let (seen, waited) = stale.entry(entity).or_insert((*sluice, 0.0));
        let moved = (seen.high, seen.pads) != (sluice.high, sluice.pads);
        *seen = *sluice;
        if moved || inside.is_empty() || regions.conquered.contains(&(sluice.region.x, sluice.region.y)) {
            *waited = 0.0;
            continue;
        }
        *waited += time.delta_secs();
        if *waited > PATIENCE && sluice.hint.is_none() {
            // The hall of whoever has gone furthest.
            let second = great.halls[1].min.y;
            let i = usize::from(inside.iter().any(|q| q.y > second));
            let step = next_step(&great.halls[i], (sluice.high[i], sluice.pads[i]));
            sluice.hint = step.map(|wheel| (i as u8, wheel));
        }
    }
}

#[cfg(test)]
mod tests;
