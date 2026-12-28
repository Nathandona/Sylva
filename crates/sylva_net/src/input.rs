//! A sliding window with cumulative acknowledgements. Always repeat the oldest
//! unacknowledged tick too, so a longer burst of loss cannot leave a permanent gap.
use sylva_sim::skills::Lesson;
use super::*;
use std::collections::{BTreeMap, VecDeque};
use sylva_sim::{arms::{Own, BAG, BAGS, BAG_MORE, POWER_LIMIT, SLOTS_LIMIT, Weapon}, mastery::Mastery};

/// Ticks a guest keeps until the host says it has used them: four seconds.
const WINDOW: usize = 240;
/// The newest ticks, repeated in every packet.
const NEWEST: usize = 5;
/// When the oldest one has waited this long, a burst of packets was lost: the oldest ones go
/// too, this many at a time, so that the gap fills faster than new ticks arrive.
const STALLED: u32 = 12;
const RESENT: usize = 20;
/// Ticks that may wait at the host before the quiet ones are dropped to catch up.
const LAG: usize = 6;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Tick(pub u64, pub Intent);

#[derive(Message, Serialize, Deserialize)]
pub(super) struct Keys(Vec<Tick>);

#[derive(Resource, Default)]
pub(super) struct History {
    pub sent: u64,
    pub pending: VecDeque<Tick>,
    /// Presses sent since the start, to check that the host uses each one once.
    pub presses: u64,
    /// The oldest tick still waiting, and for how long it has been that one.
    oldest: (u64, u32),
}

impl History {
    fn packet(&mut self) -> Keys {
        let first = self.pending.front().map_or(0, |tick| tick.0);
        self.oldest = if self.oldest.0 == first { (first, self.oldest.1 + 1) } else { (first, 0) };
        let resent = if self.oldest.1 >= STALLED { RESENT } else { 1 };
        let newest = self.pending.len().saturating_sub(NEWEST);
        Keys(self.pending.iter().enumerate().filter(|(i, _)| *i < resent || *i >= newest).map(|(_, tick)| *tick).collect())
    }
}

/// How many keys were pressed in one tick, not counting what is held.
pub(super) fn presses(key: &Intent) -> u64 {
    let flags = [key.jump, key.roll, key.drink, key.attack, key.heavy, key.reach_out];
    let chosen = [key.cast.is_some(), key.plant.is_some(), key.grow.is_some(), key.travel.is_some(),
        key.hold.is_some(), key.toss.is_some(), key.choose.is_some(), key.lesson.is_some(), key.trial.is_some(), key.roots.is_some()];
    flags.into_iter().chain(chosen).filter(|pressed| *pressed).count() as u64
}

/// A press the rules have not used yet (a hit stops a hero for a moment) stays with the next
/// tick, as it does for who plays alone.
fn carry(mut next: Intent, left: &Intent) -> Intent {
    next.jump |= left.jump;
    next.roll |= left.roll;
    next.drink |= left.drink;
    next.attack |= left.attack;
    next.heavy |= left.heavy;
    next.reach_out |= left.reach_out;
    next.cast = next.cast.or(left.cast);
    next.plant = next.plant.or(left.plant);
    next.socket = next.socket.or(left.socket);
    next.grow = next.grow.or(left.grow);
    next.travel = next.travel.or(left.travel);
    next.hold = next.hold.or(left.hold);
    next.toss = next.toss.or(left.toss);
    next.choose = next.choose.or(left.choose);
    next.lesson = next.lesson.or(left.lesson);
    next.trial = next.trial.or(left.trial);
    next.roots = next.roots.or(left.roots);
    next
}

#[derive(Component, Default)]
pub(super) struct Queue {
    pub used: u64,
    waiting: BTreeMap<u64, Intent>,
    held: Intent,
    /// Presses handed to the rules.
    pub presses: u64,
}

fn checked(mut key: Intent) -> Option<Intent> {
    let valid = |v: Vec2| v.is_finite() && v.length_squared() <= 1.01;
    let item = |own| match own {
        Own::Gear(i) | Own::Folded(i) => i < BAG + BAG_MORE * BAGS + Weapon::HELD.len(),
        Own::Worn(_) => true,
    };
    if !valid(key.walk) || !key.face.is_none_or(valid) || !key.look.is_none_or(valid)
        || !key.hold.is_none_or(item) || !key.toss.is_none_or(item)
        || key.art.is_some() || key.cast.is_some_and(|i| i >= 3) || key.socket.is_some_and(|i| i >= 3)
        || key.choose.is_some_and(|(i, p)| i as usize >= mastery::FEATS || p > 2)
        || matches!(key.lesson, Some(Lesson::Bind(i, _)) if i >= 3)
        || key.travel.is_some_and(|p| p.x.unsigned_abs().max(p.y.unsigned_abs()) > 100_000)
    {
        return None;
    }
    key.walk = key.walk.clamp_length_max(1.0);
    key.face = key.face.and_then(Vec2::try_normalize);
    key.look = key.look.and_then(Vec2::try_normalize);
    Some(key)
}

fn held(key: Intent) -> Intent {
    Intent { walk: key.walk, run: key.run, jump_held: key.jump_held, heavy_held: key.heavy_held,
        face: key.face, look: key.look, ..default() }
}

impl Queue {
    fn receive(&mut self, packet: &Keys) {
        for &Tick(tick, key) in packet.0.iter().take(NEWEST + RESENT) {
            if tick > self.used && tick - self.used <= WINDOW as u64 {
                self.waiting.entry(tick).or_insert_with(|| checked(key).unwrap_or_default());
            }
        }
    }

    fn next(&mut self) -> Intent {
        // Behind: ticks without a press only say where to walk, which the next one says too.
        while self.waiting.len() > LAG && self.waiting.get(&(self.used + 1)).is_some_and(|key| presses(key) == 0) {
            self.waiting.remove(&(self.used + 1));
            self.used += 1;
        }
        if let Some(key) = self.waiting.remove(&(self.used + 1)) {
            self.used += 1;
            self.held = held(key);
            self.presses += presses(&key);
            key
        } else {
            self.held
        }
    }
}

pub(super) fn receive(mut packets: MessageReader<FromClient<Keys>>, mut heroes: Query<(&Owner, &mut Queue)>) {
    for packet in packets.read() {
        if let Some((_, mut queue)) = heroes.iter_mut().find(|(owner, _)| packet.client_id == ClientId::Client(owner.0)) {
            queue.receive(&packet.message);
        }
    }
}

pub(super) fn play(mut heroes: Query<(&mut Queue, &mut Intent)>) {
    for (mut queue, mut intent) in &mut heroes {
        *intent = carry(queue.next(), &intent);
    }
}

pub(super) fn send(me: Res<Me>, mut heroes: Query<(&Player, &mut Intent)>, mut history: ResMut<History>, mut packets: MessageWriter<Keys>) {
    let Some((_, mut key)) = heroes.iter_mut().find(|(p, _)| **p == me.0) else { return };
    if history.pending.len() < WINDOW {
        history.sent += 1;
        let tick = Tick(history.sent, *key);
        history.presses += presses(&key);
        history.pending.push_back(tick);
        *key = held(*key);
    }
    packets.write(history.packet());
}

// A saved weapon can never turn a hero into a foe. Rebuild private socket and
// depth tables from the public equipment, exactly as loading a save does.
pub(super) fn equipment(source: &Arms) -> Option<Arms> {
    if source.bags > BAGS || source.folded.len() > source.room() || source.bag.len() > source.room() * Weapon::HELD.len()
        || Weapon::HELD.iter().any(|kind| source.bag.iter().filter(|gear| gear.kind == *kind).count() > source.room()) {
        return None;
    }
    for gear in std::iter::once(&source.gear).chain(&source.bag).chain(&source.rested) {
        if !Weapon::HELD.contains(&gear.kind) || !(1..=POWER_LIMIT).contains(&gear.power)
            || !(1..=SLOTS_LIMIT).contains(&gear.slots)
            || gear.temper.is_some_and(|(t, n)| { let (lo, hi) = t.range(); !(lo..=hi).contains(&n) })
        {
            return None;
        }
    }
    for piece in source.clothes() {
        let (lo, hi) = piece.wear.range();
        if !(lo..=hi).contains(&piece.gain) { return None }
    }
    let mut arms = Arms::new(source.weapon());
    arms.gear = source.gear;
    arms.bags = source.bags;
    arms.bag.clone_from(&source.bag);
    arms.folded.clone_from(&source.folded);
    arms.rested = source.rested;
    for spot in [wear::Spot::Hat, wear::Spot::Cloak, wear::Spot::Boots] {
        if let Some(piece) = source.outfit.at(spot) {
            if piece.wear.spot() != spot { return None }
            arms.outfit.put(piece);
        }
    }
    for seed in arms::Seed::ALL {
        if source.found.has(seed) { arms.found.toggle(seed) }
        if let Some(i) = source.socket_of(seed) { arms.place(seed, i) }
    }
    Some(arms)
}

/// Only feats and changes that exist.
pub(super) fn learnt(source: &Mastery) -> Option<Mastery> {
    if source.picks.iter().any(|pick| *pick > 2) || source.done >> mastery::FEATS != 0 {
        return None;
    }
    let mut mastery = Mastery::default();
    (mastery.done, mastery.picks, mastery.counts) = (source.done, source.picks, source.counts);
    Some(mastery)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_waits_and_repetition_never_replays_a_press() {
        let mut q = Queue::default();
        let key = |n| Tick(n, Intent { jump: n == 1, roll: n == 2, attack: n == 3, ..default() });
        q.receive(&Keys(vec![key(3), key(2)]));
        assert!(!q.next().roll);
        q.receive(&Keys(vec![key(1), key(2), key(2)]));
        assert!(q.next().jump);
        q.receive(&Keys(vec![key(1), key(3)]));
        assert!(q.next().roll);
        assert!(q.next().attack);
        let idle = q.next();
        assert!(!idle.jump && !idle.roll && !idle.attack);
        assert_eq!(q.used, 3);
    }

    /// A guest and a host with a bad link between them: packets are lost, repeated and late.
    fn play_through(mut arrives: impl FnMut(u64) -> (bool, u64)) -> (u64, u64, usize) {
        let (mut history, mut queue) = (History::default(), Queue::default());
        let mut flying: Vec<(u64, u64, Keys)> = Vec::new();
        let (mut order, mut pressed) = (Vec::new(), 0);
        for frame in 0..1200 {
            let key = Intent { attack: frame < 900 && frame % 7 == 0, roll: frame < 900 && frame % 31 == 3, ..default() };
            if history.pending.len() < WINDOW {
                history.sent += 1;
                history.pending.push_back(Tick(history.sent, key));
                pressed += presses(&key);
            }
            let (kept, late) = arrives(frame);
            if kept {
                let packet = history.packet();
                flying.push((frame + late, queue.used, packet));
            } else {
                history.packet();
            }
            for (_, _, packet) in flying.iter().filter(|(at, ..)| *at == frame) {
                queue.receive(packet);
                queue.receive(packet);
            }
            flying.retain(|(at, ..)| *at > frame);
            let before = queue.used;
            queue.next();
            if queue.used > before { order.push(queue.used) }
            // The answer takes as long to come back.
            while history.pending.front().is_some_and(|t| frame % 3 == 0 && t.0 <= queue.used) {
                history.pending.pop_front();
            }
        }
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "out of order");
        (pressed, queue.presses, history.pending.len())
    }

    #[test]
    fn every_press_is_used_once_over_a_bad_link() {
        for case in 0..4 {
            let (pressed, used, left) = play_through(|frame| {
                let dice = sylva_worldgen::noise::hash(frame as i32, case, 3);
                // A second of nothing, then one packet in three lost and the others late.
                let kept = !(200..260).contains(&frame) && dice > 0.33;
                (kept, (sylva_worldgen::noise::hash(frame as i32, case, 4) * 8.0) as u64)
            });
            assert_eq!(used, pressed, "case {case}");
            assert!(left < 12, "the host never caught up: {left} ticks left");
        }
    }

    #[test]
    fn a_press_the_rules_have_not_used_stays() {
        let left = Intent { attack: true, cast: Some(1), ..default() };
        let next = carry(Intent { walk: Vec2::X, ..default() }, &left);
        assert!(next.attack && next.cast == Some(1) && next.walk == Vec2::X && !next.roll);
    }

    #[test]
    fn impossible_keys_and_gear_are_rejected() {
        for key in [
            Intent { walk: Vec2::NAN, ..default() },
            Intent { face: Some(Vec2::splat(5.0)), ..default() },
            Intent { cast: Some(3), ..default() },
            Intent { hold: Some(Own::Gear(usize::MAX)), ..default() },
            Intent { art: Some(arms::Attack::Bolt), ..default() },
        ] { assert!(checked(key).is_none()); }
        let mut arms = Arms::hero();
        assert!(equipment(&arms).is_some());
        arms.gear.kind = Weapon::Stone;
        assert!(equipment(&arms).is_none());
    }
}
