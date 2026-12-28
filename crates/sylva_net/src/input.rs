//! A sliding window with cumulative acknowledgements. Always repeat the oldest
//! unacknowledged tick too, so a longer burst of loss cannot leave a permanent gap.
use super::*;
use std::collections::{BTreeMap, VecDeque};
use sylva_sim::arms::{Own, BAG, BAGS, BAG_MORE, POWER_LIMIT, SLOTS_LIMIT, Weapon};

const WINDOW: usize = 240;
const REPEAT: usize = 5;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Tick(pub u64, pub Intent);

#[derive(Message, Serialize, Deserialize)]
pub(super) struct Keys([Option<Tick>; REPEAT]);

#[derive(Resource, Default)]
pub(super) struct History {
    pub sent: u64,
    pub pending: VecDeque<Tick>,
}

#[derive(Component, Default)]
pub(super) struct Queue {
    pub used: u64,
    waiting: BTreeMap<u64, Intent>,
    held: Intent,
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
        for &Tick(tick, key) in packet.0.iter().flatten() {
            if tick > self.used && tick - self.used <= WINDOW as u64 {
                self.waiting.entry(tick).or_insert_with(|| checked(key).unwrap_or_default());
            }
        }
    }

    fn next(&mut self) -> Intent {
        if let Some(key) = self.waiting.remove(&(self.used + 1)) {
            self.used += 1;
            self.held = held(key);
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
        *intent = queue.next();
    }
}

pub(super) fn send(me: Res<Me>, mut heroes: Query<(&Player, &mut Intent)>, mut history: ResMut<History>, mut packets: MessageWriter<Keys>) {
    let Some((_, mut key)) = heroes.iter_mut().find(|(p, _)| **p == me.0) else { return };
    if history.pending.len() < WINDOW {
        history.sent += 1;
        let tick = Tick(history.sent, *key);
        history.pending.push_back(tick);
        *key = held(*key);
    }
    let mut packet = [None; REPEAT];
    packet[0] = history.pending.front().copied();
    for (out, tick) in packet[1..].iter_mut().zip(history.pending.iter().skip(1).rev()) {
        *out = Some(*tick);
    }
    packets.write(Keys(packet));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_waits_and_repetition_never_replays_a_press() {
        let mut q = Queue::default();
        let key = |n| Some(Tick(n, Intent { jump: n == 1, roll: n == 2, attack: n == 3, ..default() }));
        q.receive(&Keys([key(3), key(2), None, None, None]));
        assert!(!q.next().roll);
        q.receive(&Keys([key(1), key(2), key(2), None, None]));
        assert!(q.next().jump);
        q.receive(&Keys([key(1), key(3), None, None, None]));
        assert!(q.next().roll);
        assert!(q.next().attack);
        let idle = q.next();
        assert!(!idle.jump && !idle.roll && !idle.attack);
        assert_eq!(q.used, 3);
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
