use super::*;
use std::collections::VecDeque;

// Six ticks behind the host. Fill missing samples between two packets.
const DELAY: usize = 6;
const SNAP: f32 = 2.0;

#[derive(Component, Default)]
pub(super) struct Trail {
    samples: VecDeque<Vec3>,
    age: usize,
}

pub(super) fn others(mut commands: Commands, me: Res<Me>, mut bodies: Query<(Entity, Option<&Player>, &mut Body, Option<&mut Trail>)>) {
    for (entity, player, mut body, trail) in &mut bodies {
        if player == Some(&me.0) { continue }
        let Some(mut trail) = trail else {
            commands.entity(entity).insert(Trail { samples: VecDeque::from([body.at; DELAY]), age: 0 });
            continue;
        };
        trail.age += 1;
        if body.is_changed() {
            let a = trail.samples.back().copied().unwrap_or(body.before);
            let count = trail.age.min(DELAY);
            if a.distance(body.at) > SNAP { trail.samples.clear(); }
            for i in 1..=count {
                let pos = if a.distance(body.at) > SNAP { body.at } else { a.lerp(body.at, i as f32 / count as f32) };
                trail.samples.push_back(pos);
            }
            trail.age = 0;
        }
        let body = body.bypass_change_detection();
        if trail.samples.len() > DELAY + 1 { trail.samples.pop_front(); }
        if trail.samples.len() > 1 {
            body.before = trail.samples.pop_front().unwrap();
            body.at = trail.samples[0];
        } else if let Some(&at) = trail.samples.front() {
            body.before = at;
            body.at = at;
        }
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
    let Some((id, _, ack, body, gait, vitals, arms)) = world.query::<(Entity, &Player, Ref<Ack>, &Body, &Gait, &Vitals, &Arms)>()
        .iter(world).find(|(_, player, ..)| **player == me) else { return };
    let (reset, used) = (ack.is_changed() || preview.shown.is_none(), ack.0);
    let (body, gait, vitals, arms) = (*body, *gait, *vitals, arms.clone());
    let hero = preview.hero;
    if reset {
        let mut fighter = world.get_mut::<Fighter>(id).unwrap();
        let actual = std::mem::replace(fighter.bypass_change_detection(), Fighter::new(Side::Heroes));
        preview.world.entity_mut(hero).insert((body, gait, vitals, arms, actual));
    } else {
        let mut fighter = world.get_mut::<Fighter>(id).unwrap();
        std::mem::swap(fighter.bypass_change_detection(), &mut *preview.world.get_mut::<Fighter>(hero).unwrap());
    }
    let mut place = world.remove_resource::<Place>().unwrap();
    let points = [body.at.xz()];
    if place.0.lacks(&points) { place.0.follow(&points); }
    // Only the host creates sprouts and fields, but ice and the gate also
    // change collision in the deterministic land used for prediction.
    let regions = world.resource::<region::Regions>();
    let frozen: Vec<_> = place.0.sites().filter(|site| !site.frozen && regions.planted(site.id) == Some(arms::Seed::Frost))
        .map(|site| site.id).collect();
    for id in frozen { place.0.freeze(id); }
    let first = place.0.terrain.first_tree();
    if ending::progress(regions, first).open() { place.0.open_gate(first); }
    preview.world.insert_resource(place);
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
    *world.get_mut::<Body>(id).unwrap().bypass_change_detection() = predicted;
    let mut fighter = world.get_mut::<Fighter>(id).unwrap();
    std::mem::swap(fighter.bypass_change_detection(), &mut *preview.world.get_mut::<Fighter>(hero).unwrap());
}
