//! The great places (`sylva_worldgen/src/places.rs`): who holds them, what stands at the end, and
//! that the world remembers them as done. The one who keeps a place (`Design::keeper`) is an elite
//! far hardier than others, and leaves one rare piece for each hero who was there, once in each
//! world.

use crate::{
    Body, Gait, Place, Player,
    arms::Arms,
    named::Named,
    elites::{Elite, Rule},
    fight::{Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    loot::{Fallen, Gift, Luck},
    movement::heading,
    region::{Owed, Regions},
    risk::Beaten,
    wear::Wear,
    wild::{Lair, Quiet},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{Dweller, GreatKind, RegionId};

pub mod bridge;
pub mod mine;
pub mod mushroom;
pub mod nest;
pub mod temple;

/// The place of a keeper among the enemies of a region: apart from all others.
pub const KEEPER: usize = 201;
/// They are there this close to a hero, as all enemies are.
const WAKES: f32 = 88.0;
/// How much hardier than an elite, and how much harder its blows.
const HARDY: f32 = 2.6;
const MIGHT: f32 = 1.2;
/// Metres from its post, up or down, at which one of the holders is lost, and for how long.
const LOST: f32 = 2.0;
const PATIENCE: f32 = 3.0;
/// A keeper that for this long has neither come to anyone nor landed a blow mends, this share of
/// its health each second: whoever shoots it from where it cannot go gets nothing by it.
pub const KEPT_OFF: f32 = 6.0;
const MENDS_KEPT_OFF: f32 = 0.2;
/// Come to someone: this far beside its own width, on about the same floor.
const COME: f32 = 2.0;

/// What someone who has not woken looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Shape {
    /// A boulder among the eggs of the nest.
    Egg,
    /// A lizard of the mine under a heap of broken stone.
    Rubble,
    /// The great glimmer of the giant mushroom, which passes for the light of the place.
    Light,
}

/// Still and out of the way until woken: it neither thinks nor moves.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Dormant(pub Shape);

/// The one who keeps the great place of a region.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Keeper {
    pub region: RegionId,
}

/// Holds a great place. It leaves nothing: what is there to be won is with the keeper.
#[derive(Component, Default)]
pub struct Garrison {
    lost: f32,
    kept_off: f32,
}

/// Where a prize of a great place waits among what is owed: beside the regions of the world, so
/// that it is nobody else's.
const APART: i32 = 1 << 20;

fn spoil(region: RegionId, player: Player) -> Owed {
    ((region.x + APART, region.y), false, Some(player.0), 0)
}

/// The keeper stands at its post as long as nobody has beaten it.
#[allow(clippy::type_complexity)]
pub(crate) fn populate(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    beaten: Res<Beaten>,
    heroes: Query<&Body, With<Player>>,
    there: Query<&Lair, With<Keeper>>,
    quiet: Option<Res<Quiet>>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || quiet.is_some() {
        return;
    }
    *wait = 0.4;
    for site in place.0.sites() {
        let Some(great) = site.great.as_ref() else { continue };
        let Some(kind) = great.kind.design().keeper else { continue };
        let lair = Lair { region: site.id, which: KEEPER };
        let near = heroes.iter().any(|hero| hero.at.xz().distance(great.keep.xz()) < WAKES);
        if !near || regions.conquered.contains(&(site.id.x, site.id.y)) || there.iter().any(|other| *other == lair) || beaten.down.contains(&lair) {
            continue;
        }
        let dice = 7919 * (KEEPER as u32) + (site.id.x * 31 + site.id.y * 1009).unsigned_abs();
        let mut new = commands.spawn((foe(kind, great.keep, dice), lair));
        new.insert(Body { yaw: heading((great.way[0] - great.keep).xz()), ..Body::new(great.keep) });
        strengthen(&mut new, kind, great.keep, place.0.terrain.far(site.id));
        let rule = Elite::of(kind).unwrap_or(Elite::with(Rule::Plain));
        new.insert((rule, Keeper { region: site.id }, Garrison::default()));
        if great.kind == GreatKind::Nest {
            new.insert((Dormant(Shape::Egg), nest::Clutch(site.id)));
        }
        if great.kind == GreatKind::Mushroom {
            new.insert((Dormant(Shape::Light), mushroom::Light::new(site.id)));
        }
        if great.kind == GreatKind::Bridge {
            new.insert(bridge::Climbs::default());
        }
    }
}

/// Marks those of the garrison as they come.
pub(crate) fn mark(mut commands: Commands, place: Res<Place>, new: Query<(Entity, &Lair, Option<&Foe>, Option<&Body>), Added<Lair>>) {
    for (entity, lair, foe, body) in &new {
        let Some(great) = place.0.site(lair.region).and_then(|site| site.great.as_ref()) else { continue };
        if !great.garrison.contains(&lair.which) {
            continue;
        }
        commands.entity(entity).insert(Garrison::default());
        // The boulders posted on the floor of a nest sleep among its eggs.
        let egg = great.kind == GreatKind::Nest && foe.is_some_and(|foe| foe.0 == Dweller::Boulder);
        if egg && body.is_some_and(|body| body.at.xz().distance(great.at.xz()) < sylva_worldgen::nest::BOWL && body.at.y > great.at.y + 1.0) {
            commands.entity(entity).insert((Dormant(Shape::Egg), nest::Clutch(lair.region)));
        }
        if great.kind == GreatKind::Mine && foe.is_some_and(|foe| foe.0 == Dweller::Lizard) {
            commands.entity(entity).insert(Dormant(Shape::Rubble));
        }
    }
}

/// Once it is an elite (`elites::raise`), the health that is its alone.
pub(crate) fn harden(mut new: Query<(&mut Vitals, &mut crate::arms::Arms, &mut Gait, Option<&Dormant>), (With<Keeper>, Added<Elite>)>) {
    for (mut vitals, mut arms, mut gait, dormant) in &mut new {
        match dormant.map(|dormant| dormant.0) {
            Some(Shape::Egg) => gait.radius = nest::KEEPER_WIDTH,
            Some(Shape::Light) => gait.radius = mushroom::WIDTH,
            _ => {}
        }
        *vitals = Vitals::foe(vitals.returns_to(), (vitals.health_most * HARDY).round(), f32::MAX);
        arms.gear.power = (arms.gear.power as f32 * MIGHT).round() as u32;
    }
}

/// One who was thrown off its wall and lost its way back is at its post again.
pub(crate) fn unstick(mut commands: Commands, time: Res<Time>, mut lost: Query<(Entity, &Body, &Brain, &mut Garrison)>) {
    for (entity, body, brain, mut garrison) in &mut lost {
        let astray = brain.mood == Mood::Rest && (body.at.y - brain.home().y).abs() > LOST;
        garrison.lost = if astray { garrison.lost + time.delta_secs() } else { 0.0 };
        if garrison.lost > PATIENCE {
            commands.entity(entity).despawn();
        }
    }
}

/// A keeper that nobody lets near closes its wounds: the fight is on its floor or not at all.
pub(crate) fn answer(time: Res<Time>, place: Res<Place>, mut news: MessageReader<Struck>, heroes: Query<(Entity, &Body, &Vitals), With<Player>>, mut keepers: Query<(Entity, &Keeper, &Body, &Gait, &mut Vitals, &mut Garrison), Without<Player>>) {
    let hits: Vec<(Entity, Entity)> = news.read().map(|hit| (hit.by, hit.victim)).collect();
    for (me, keeper, body, gait, mut vitals, mut garrison) in &mut keepers {
        // On the dome of the mushroom the glimmer fights from afar, and comes to whoever is there.
        let near = heroes.iter().any(|(_, hero, vitals)| !vitals.is_down() && ((hero.at.y - body.at.y).abs() < 1.2 && hero.at.xz().distance(body.at.xz()) < gait.radius + COME || mushroom::faces(&place, keeper.region, hero.at)));
        let landed = hits.iter().any(|(by, victim)| *by == me && heroes.contains(*victim));
        garrison.kept_off = if near || landed { 0.0 } else { garrison.kept_off + time.delta_secs() };
        if garrison.kept_off > KEPT_OFF && !vitals.is_down() && vitals.health < vitals.health_most {
            vitals.health = (vitals.health + vitals.health_most * MENDS_KEPT_OFF * time.delta_secs()).min(vitals.health_most);
        }
    }
}

/// Whoever beats the keeper finds their piece, which waits, and the place is done for this world.
pub(crate) fn claim(mut commands: Commands, mut news: MessageReader<Struck>, mut regions: ResMut<Regions>, mut luck: ResMut<Luck>, place: Res<Place>, keepers: Query<(&Keeper, &Body, &crate::group::Fight)>, mut heroes: Query<(Entity, &Player, &Body, &mut Arms)>) {
    for hit in news.read().filter(|hit| hit.deadly) {
        let Ok((keeper, body, fight)) = keepers.get(hit.victim) else { continue };
        let region = keeper.region;
        if !regions.conquered.insert((region.x, region.y)) {
            continue;
        }
        let alone = heroes.iter().count() == 1;
        for (who, player, hero, mut arms) in &mut heroes {
            if !alone && hit.by != who && !fight.includes(*player, hero.at, body.at) {
                continue;
            }
            award(&mut commands, &mut regions, &mut luck, &place, region, *player, &mut arms, body.at);
        }
    }
}

/// What a great place gives one hero, which lies there until they take it: its named item, or a
/// rare piece of clothing for one who has it already, whose named weapon grows to the power of
/// this region. One thrown away is not had, and can be won again in another such place.
#[allow(clippy::too_many_arguments)]
fn award(commands: &mut Commands, regions: &mut Regions, luck: &mut Luck, place: &Place, region: RegionId, player: Player, arms: &mut Arms, at: Vec3) {
    let luck = luck.of(player);
    let far = place.0.terrain.far(region);
    let named = place.0.site(region).and_then(|site| site.great.as_ref()).and_then(|great| Named::of_place(great.kind.design().short));
    // One that waits on the ground to be taken is had too.
    let waits = |named: Named| regions.owed.iter().any(|((_, _, owner, _), (gift, _))| *owner == Some(player.0) && named.is(gift));
    let gift = match named.filter(|named| !named.had(arms) && !waits(*named)) {
        Some(named) => named.gift(arms, far, luck),
        None => {
            if let Some(named) = named {
                let power = luck.find(1.0, far).power;
                named.raise(arms, power);
            }
            let common: Vec<Wear> = Wear::ALL.into_iter().filter(|wear| wear.grows_with().is_none()).collect();
            let wear = common[luck.below(common.len())];
            Gift::Wear(luck.sew(wear, 1.0))
        }
    };
    let owed = spoil(region, player);
    regions.owed.insert(owed, (gift, at));
    commands.spawn(Fallen { owner: Some(player), stays: true, owed: Some(owed), ..Fallen::new(gift, at) });
}

/// A piece that was not taken lies there again after a quit.
pub(crate) fn waits(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, fallen: Query<&Fallen>) {
    for (owed, (gift, at)) in &regions.owed {
        let ((x, y), _, owner, _) = owed;
        let near = place.0.sites().any(|site| (site.id.x + APART, site.id.y) == (*x, *y));
        if near && !fallen.iter().any(|fallen| fallen.owed == Some(*owed)) {
            commands.spawn(Fallen { owner: owner.map(Player), stays: true, owed: Some(*owed), ..Fallen::new(*gift, *at) });
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod mushroom_tests;
