use super::*;
use std::collections::VecDeque;

// Six ticks behind the host. Fill missing samples between two packets.
const DELAY: usize = 6;
const SNAP: f32 = 2.0;
/// How far the guest's count of a blow may run ahead of the host's word, in seconds.
const AHEAD: f32 = 0.3;

/// What the host last said of a body or of a fighter. The guest draws from it: replication
/// would otherwise overwrite what is smoothed or predicted, between two ticks.
#[derive(Component)]
pub(super) struct Told<C>(pub C);

#[derive(Component, Default)]
pub(super) struct Trail {
    samples: VecDeque<Vec3>,
    age: usize,
}

/// The fighters of others are shown as the host says, the guest's own is predicted.
pub(super) fn fighters(me: Res<Me>, mut told: Query<(Option<&Player>, Ref<Told<Fighter>>, &mut Fighter)>) {
    for (player, told, mut fighter) in &mut told {
        if player != Some(&me.0) && told.is_changed() {
            let (swing, since) = (fighter.swing, fighter.since);
            *fighter = told.0.clone();
            // An enemy's blow is told of in steps: what was filled in between stays.
            if swing == fighter.swing && since > fighter.since && since - fighter.since < AHEAD {
                fighter.since = since;
            }
        }
    }
}

/// The host says less often than a tick how far a blow has got: it goes on in between.
pub(super) fn swings(me: Res<Me>, mut fighters: Query<(Option<&Player>, Ref<Told<Fighter>>, &mut Fighter, Option<&Arms>)>) {
    for (player, told, mut fighter, arms) in &mut fighters {
        if player != Some(&me.0) && !told.is_changed() && fighter.swing.is_some() {
            fighter.since += arms.map_or(1.0, |arms| arms.gear.speed()) / TICKS_PER_SECOND as f32;
        }
    }
}

pub(super) fn others(mut commands: Commands, me: Res<Me>, mut bodies: Query<(Entity, Option<&Player>, Ref<Told<Body>>, &mut Body, Option<&mut Trail>)>) {
    for (entity, player, told, mut body, trail) in &mut bodies {
        if player == Some(&me.0) { continue }
        let latest = told.0.at;
        let Some(mut trail) = trail else {
            commands.entity(entity).insert(Trail { samples: VecDeque::from([latest; DELAY]), age: 0 });
            continue;
        };
        trail.age += 1;
        if told.is_changed() {
            let a = trail.samples.back().copied().unwrap_or(body.at);
            let count = trail.age.min(DELAY);
            if a.distance(latest) > SNAP {
                trail.samples.clear();
            }
            for i in 1..=count {
                let pos = if a.distance(latest) > SNAP { latest } else { a.lerp(latest, i as f32 / count as f32) };
                trail.samples.push_back(pos);
            }
            trail.age = 0;
        }
        while trail.samples.len() > DELAY + 1 {
            trail.samples.pop_front();
        }
        let (before, at) = if trail.samples.len() > 1 {
            let before = trail.samples.pop_front().unwrap();
            (before, trail.samples[0])
        } else {
            let at = trail.samples.front().copied().unwrap_or(latest);
            (at, at)
        };
        *body = Body { before, at, ..told.0 };
    }
}

// Only one actor lives here. No hits, drops, spending or other rules can
// escape this world. Borrow the land while replaying, never copy it.
pub(super) struct Preview {
    world: World,
    hero: Entity,
    shown: Option<Vec3>,
}

impl Default for Preview {
    fn default() -> Self {
        let mut world = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs_f64(1.0 / TICKS_PER_SECOND));
        world.insert_resource(time);
        world.init_resource::<Messages<fight::Struck>>();
        world.init_resource::<Messages<spell::Refused>>();
        let hero = world.spawn_empty().id();
        Self { world, hero, shown: None }
    }
}

pub(super) fn predict(world: &mut World, mut preview: Local<Preview>) {
    let me = world.resource::<Me>().0;
    let Some((id, _, ack, told, fought, gait, vitals, arms)) = world
        .query::<(Entity, &Player, Ref<Ack>, &Told<Body>, &Told<Fighter>, &Gait, &Vitals, &Arms)>()
        .iter(world).find(|(_, player, ..)| **player == me) else { preview.shown = None; return };
    let (reset, used) = (ack.is_changed() || preview.shown.is_none(), ack.0);
    let radius = gait.radius;
    let hero = preview.hero;
    // Start again from the host, or go on from the tick before.
    if reset {
        let (body, fighter) = (told.0, fought.0.clone());
        preview.world.entity_mut(hero).insert((body, *gait, *vitals, arms.clone(), fighter));
    }
    let at = preview.world.get::<Body>(hero).map_or(told.0.at, |body| body.at);
    let mut place = world.remove_resource::<Place>().unwrap();
    let points = [at.xz()];
    if place.0.lacks(&points) { place.0.follow(&points); }
    // Only the host creates sprouts and fields, but ice and the gate also
    // change collision in the deterministic land used for prediction.
    let regions = world.resource::<region::Regions>();
    let frozen: Vec<_> = place.0.sites().filter(|site| !site.frozen && regions.planted(site.id) == Some(arms::Seed::Frost))
        .map(|site| site.id).collect();
    for id in frozen { place.0.freeze(id); }
    let first = place.0.terrain.first_tree();
    if ending::progress(regions, first).open() { place.0.open_gate(first); }
    if reset {
        let mut body = preview.world.get_mut::<Body>(hero).unwrap();
        movement::unbury(&place.0, &mut body, radius);
    }
    preview.world.insert_resource(place);
    // The columns of air that spells raised, which carry the guest's own hero as they do on the host.
    let columns: Vec<spell::Field> = world.query::<&spell::Field>().iter(world).filter(|field| field.kind == spell::Kind::Updraft).copied().collect();
    let old: Vec<Entity> = preview.world.query_filtered::<Entity, With<spell::Field>>().iter(&preview.world).collect();
    old.into_iter().for_each(|column| {
        preview.world.despawn(column);
    });
    preview.world.spawn_batch(columns);
    let mut history = world.resource_mut::<input::History>();
    while history.pending.front().is_some_and(|t| t.0 <= used) { history.pending.pop_front(); }
    let skip = if reset { 0 } else { history.pending.len().saturating_sub(1) };
    for key in history.pending.iter().skip(skip) {
        *preview.world.get_mut::<Intent>(hero).unwrap() = key.1;
        preview.world.run_system_cached(fight::act).unwrap();
        preview.world.run_system_cached(movement::step).unwrap();
    }
    preview.world.resource_mut::<Messages<spell::Refused>>().clear();
    world.insert_resource(preview.world.remove_resource::<Place>().unwrap());
    let mut predicted = *preview.world.get::<Body>(hero).unwrap();
    if let Some(last) = preview.shown && last.distance(predicted.before) < SNAP {
        predicted.at += (last - predicted.before) * 0.75;
        predicted.before = last;
    }
    preview.shown = Some(predicted.at);
    let fighter = preview.world.get::<Fighter>(hero).unwrap().clone();
    *world.get_mut::<Body>(id).unwrap() = predicted;
    *world.get_mut::<Fighter>(id).unwrap() = fighter;
}
