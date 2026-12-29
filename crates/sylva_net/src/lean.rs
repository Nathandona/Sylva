//! What changes all the time goes in few bytes, a few times a second, and only when it changed.
//! For each such component the host keeps beside it the bytes that were last worth sending: the
//! guests are told of those, and make the component out of them again.
use super::*;
use bevy::ecs::component::Mutable;
use bevy_replicon::{bytes::Bytes, shared::replication::{deferred_entity::DeferredEntity, registry::{ctx::WriteCtx, receive_fns::default_remove, rule_fns::RuleFns}}};
use serde::de::DeserializeOwned;
use std::marker::PhantomData;

/// Ticks of the game between two words of the host: 20 a second. A guest draws others a little
/// in the past and fills the gaps.
pub(super) const SEND_EVERY: u32 = 3;
/// A foe further than this from every guest is told of this many times less often.
const FAR: f32 = 90.0;
const FAR_EVERY: u32 = 15;
/// Steps of a place or a speed, and of an angle or a way.
const METRE: f32 = 256.0;
const TURN: f32 = 1024.0;
#[derive(Component, Serialize, Deserialize)]
pub(super) struct Sent<T>(Vec<u8>, #[serde(skip)] PhantomData<fn() -> T>);

impl<T> PartialEq for Sent<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// Ticks of the game since the start, to know which are for sending.
#[derive(Resource, Default)]
pub(super) struct Turn(pub u32);

impl Turn {
    pub fn sends(&self) -> bool {
        self.0 % SEND_EVERY == 0
    }
}

/// Marks a foe no guest can see.
#[derive(Component)]
pub(super) struct Far;

/// A component that is sent this way.
pub(super) trait Lean: Component<Mutability = Mutable> + Serialize + DeserializeOwned {
    /// One word of the host in this many tells of it.
    const EVERY: u32 = 1;

    /// What is sent of it. What nobody would see is dropped, so that what has not really moved
    /// is not sent again.
    fn said(&self) -> postcard::Result<Vec<u8>> {
        postcard::to_allocvec(self)
    }

    fn read(bytes: &[u8]) -> postcard::Result<Self> {
        postcard::from_bytes(bytes)
    }

    /// Puts what was heard on the guest's entity.
    fn heard(self, entity: &mut DeferredEntity) {
        entity.insert(self);
    }
}

fn step(value: f32, steps: f32) -> f32 {
    (value * steps).round() / steps
}

/// What the guest keeps the last word of, to smooth it or to start its prediction from.
fn told<T: Component<Mutability = Mutable> + Clone>(value: T, entity: &mut DeferredEntity) {
    if !entity.contains::<T>() {
        entity.insert(value.clone());
    }
    entity.insert(smooth::Told(value));
}

/// A body as it travels: where it is and how it goes in whole steps, a few bytes each, and the
/// rest as it is, which is almost all nothing and squeezes to little.
#[derive(Serialize, Deserialize)]
struct Moving {
    at: [i32; 3],
    /// From `at`: very little.
    before: [i32; 3],
    velocity: [i32; 3],
    yaw: i32,
    rest: Body,
}

fn steps(v: Vec3) -> [i32; 3] {
    (v * METRE).round().as_ivec3().to_array()
}

fn metres(steps: [i32; 3]) -> Vec3 {
    IVec3::from_array(steps).as_vec3() / METRE
}

impl Lean for Body {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        let mut rest = *self;
        (rest.at, rest.before, rest.velocity, rest.yaw) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0);
        // A push fades without ever reaching nothing.
        rest.shove = (rest.shove * METRE).round() / METRE;
        let (at, before) = (steps(self.at), steps(self.before));
        postcard::to_allocvec(&Moving {
            at, before: [before[0] - at[0], before[1] - at[1], before[2] - at[2]],
            velocity: steps(self.velocity), yaw: (self.yaw * TURN).round() as i32, rest,
        })
    }

    fn read(bytes: &[u8]) -> postcard::Result<Self> {
        let moving: Moving = postcard::from_bytes(bytes)?;
        let mut body = moving.rest;
        body.at = metres(moving.at);
        body.before = body.at + metres(moving.before);
        (body.velocity, body.yaw) = (metres(moving.velocity), moving.yaw as f32 / TURN);
        Ok(body)
    }

    fn heard(self, entity: &mut DeferredEntity) {
        told(self, entity);
    }
}

impl Lean for Fighter {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        if self.side == Side::Heroes {
            return postcard::to_allocvec(self);
        }
        let mut foe = self.clone();
        foe.only_shown();
        postcard::to_allocvec(&foe)
    }

    fn heard(self, entity: &mut DeferredEntity) {
        told(self, entity);
    }
}

impl Lean for Vitals {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        let mut vitals = *self;
        (vitals.health, vitals.stamina, vitals.sap) = (step(vitals.health, METRE), step(vitals.stamina, METRE), step(vitals.sap, METRE));
        // Only the host's enemies ask, in whole seconds or so.
        vitals.calm = vitals.calm.floor();
        postcard::to_allocvec(&vitals)
    }
}

impl Lean for magic::Shot {}

/// The run of the Roots counts its seconds: it changes on every tick while one is played.
impl Lean for sylva_sim::roots::Delve {}

/// The wait of a Second spring only counts down: whole seconds are enough, and the rest of the
/// tree hardly ever changes.
impl Lean for sylva_sim::skills::Skills {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        let mut skills = *self;
        skills.spring = skills.spring.ceil();
        postcard::to_allocvec(&skills)
    }
}

/// So does what a statue has left.
impl Lean for sylva_sim::spells::double::Double {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        let mut double = *self;
        double.left = double.left.ceil();
        postcard::to_allocvec(&double)
    }
}

/// And the age of a trial.
impl Lean for sylva_sim::trials::Trials {
    fn said(&self) -> postcard::Result<Vec<u8>> {
        let mut trials = self.clone();
        if let Some(trial) = &mut trials.running {
            trial.age = trial.age.floor();
        }
        postcard::to_allocvec(&trials)
    }
}

/// What a foe has in mind changes slowly.
impl Lean for foe::Brain {
    const EVERY: u32 = 3;
}

impl Lean for risk::Flasks {
    const EVERY: u32 = 3;
}

/// The hours of the day go by too slowly to be told more than once a second.
impl Lean for hours::Clock {
    const EVERY: u32 = 30;
}

fn pack<T: Lean>(turn: Res<Turn>, mut commands: Commands, mut mine: Query<(Entity, &T, Option<&mut Sent<T>>, Has<Far>)>) {
    if !turn.sends() {
        return;
    }
    let word = turn.0 / SEND_EVERY;
    for (entity, value, sent, far) in &mut mine {
        let every = if far { FAR_EVERY } else { T::EVERY };
        // Not all of them in the same word.
        if sent.is_some() && (word + entity.index_u32()) % every != 0 {
            continue;
        }
        let Ok(bytes) = value.said() else { continue };
        let new = Sent(bytes, PhantomData);
        match sent {
            Some(mut sent) => {
                sent.set_if_neq(new);
            }
            None => {
                commands.entity(entity).insert(new);
            }
        }
    }
}

fn unpack<T: Lean>(
    ctx: &mut WriteCtx, rules: &RuleFns<Sent<T>>, entity: &mut DeferredEntity, message: &mut Bytes,
) -> bevy::ecs::error::Result<()> {
    let sent = rules.deserialize(ctx, message)?;
    let mut value = T::read(&sent.0)?;
    T::map_entities(&mut value, ctx);
    value.heard(entity);
    Ok(())
}

/// Marks the foes that are far from everyone who is told of them.
pub(super) fn far_away(
    turn: Res<Turn>, mut commands: Commands, me: Res<Me>,
    guests: Query<(&Player, &Body)>, foes: Query<(Entity, &Body, Has<Far>), With<foe::Foe>>,
) {
    if !turn.sends() {
        return;
    }
    let theirs: Vec<Vec3> = guests.iter().filter(|(player, _)| **player != me.0).map(|(_, body)| body.at).collect();
    for (entity, body, far) in &foes {
        let now = theirs.iter().all(|at| at.distance_squared(body.at) > FAR * FAR);
        if now != far {
            if now { commands.entity(entity).insert(Far); } else { commands.entity(entity).remove::<Far>(); }
        }
    }
}

/// Tells of `T` the lean way. The same for host and guest.
pub(super) fn tell<T: Lean>(app: &mut App, sending: impl SystemSet + Clone) {
    app.replicate::<Sent<T>>()
        .set_receive_fns::<Sent<T>>(unpack::<T>, default_remove::<Sent<T>>)
        .add_systems(FixedPostUpdate, pack::<T>.in_set(sending));
}
