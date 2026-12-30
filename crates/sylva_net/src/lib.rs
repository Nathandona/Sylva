//! A host runs the usual simulation. A guest only sends keys and draws its replica. Both live in
//! one program: the link is opened and closed while it runs, and what a system does depends on
//! whether this window is a guest.
mod input;
mod lean;
pub mod link;
mod replica;
mod smooth;
pub mod check;
#[cfg(test)]
mod line_tests;
#[cfg(test)]
mod named_tests;
#[cfg(test)]
mod detour_tests;
#[cfg(test)]
#[path = "tracks_tests.rs"]
mod tracks_tests;
#[cfg(test)]
mod shrine_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod bridge_tests;
#[cfg(test)]
mod mushroom_tests;

/// The tests that play two copies against the clock take turns: side by side they cannot keep
/// its pace, and a late frame looks like a bad line.
#[cfg(test)]
fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

use bevy::{ecs::system::SystemState, prelude::*};
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};
use sylva_sim::{
    *,
    arms::{Arms, BAGS, Seed as Kind},
    fight::{Fighter, Side, Vitals},
    loot::{Luck, SPARED},
    mastery::Mastery,
    region::Regions,
    risk::Flasks,
    trials::{self, Kept, Trials},
    roster::{Carried, Roster, Seated},
};
use sylva_sim::{newspells::SPRING_AGAIN, skills::{PER_TREE, PER_WANTED, Skills}};
use sylva_sim::book::{Book, Combo, NAMES_MOST};
use sylva_worldgen::{HOME, RegionId, Site};
pub use link::{Line, Loss, PORT, Reach, Where, at_home, close, host, join};

/// The most health a visitor can bring.
const HEALTH_MOST: f32 = 400.0;
/// Bump for incompatible changes even when the registered type names stay the same.
const PROTOCOL: u32 = 11;
/// Friends in one world, beside the host.
const GUESTS: usize = 3;
/// The longest name anybody carries, in letters.
pub const NAME_MOST: usize = 14;

#[derive(Resource, Clone, Copy)]
pub struct Me(pub Player);

/// Present while this window is a guest: it runs none of the rules.
#[derive(Resource)]
pub struct Guest;

/// The host's world, by its own id: what grew there is told apart from what grew elsewhere.
#[derive(Resource)]
pub struct Visiting(pub u64);

/// Who a hero is, the same in every world.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Identity {
    pub id: u64,
    pub name: String,
}

/// How long a hero has awaited a weapon and a stalker's gift: rolled by the host, kept with the
/// hero.
#[derive(Component, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Fortune(pub u32, pub u32);

/// What a guest brings along: their hero.
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct Visitor {
    pub id: u64,
    pub name: String,
    pub arms: Arms,
    pub health_most: f32,
    pub health: f32,
    /// Empty flasks.
    pub flasks: u8,
    pub mastery: Mastery,
    pub awaited: (u32, u32),
    /// How far each seed grew in each world, by its id, and how large a bag they earned.
    pub grown: Vec<(u64, [u8; Kind::ALL.len()])>,
    /// The Wanted beaten where a seed of theirs grows, by world.
    pub bounties: Vec<(u64, [u8; Kind::ALL.len()])>,
    /// The skills taken and the spells on the keys.
    pub skills: Skills,
    /// The deepest they have been in the Roots.
    pub deepest: u32,
    /// The combinations they have found.
    pub book: Book,
}

impl Default for Visitor {
    fn default() -> Self {
        let vitals = Vitals::hero(Vec3::ZERO);
        Self { id: 1, name: "Wren".into(), arms: Arms::hero(), health_most: vitals.health_most, health: vitals.health_most, flasks: 0, mastery: default(), awaited: (0, SPARED), grown: Vec::new(), bounties: Vec::new(), skills: default(), deepest: 0, book: default() }
    }
}

/// What a hero brings from every world but this one.
pub fn carried(grown: &[(u64, [u8; Kind::ALL.len()])], bags: usize, world: u64) -> Carried {
    let mut out = Carried { bags: bags.min(BAGS) as u8, ..default() };
    for (_, trees) in grown.iter().filter(|(id, _)| *id != world) {
        for (all, more) in out.grown.iter_mut().zip(trees) {
            *all = all.saturating_add(*more).min(4);
        }
    }
    out
}

/// The points of the skill tree a hero earned in every world but this one. There is no most.
pub fn earned(grown: &[(u64, [u8; Kind::ALL.len()])], bounties: &[(u64, [u8; Kind::ALL.len()])], world: u64) -> [u16; Kind::ALL.len()] {
    let mut points = [0u16; Kind::ALL.len()];
    for (of, each) in [(grown, PER_TREE), (bounties, PER_WANTED)] {
        for (_, counts) in of.iter().filter(|(id, _)| *id != world) {
            for (all, more) in points.iter_mut().zip(counts) {
                *all = all.saturating_add(*more as u16 * each);
            }
        }
    }
    points
}

/// A name as it may be shown: letters of the game, and not too long.
pub fn named(name: &str) -> String {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').take(NAME_MOST).collect();
    let name = name.trim();
    if name.is_empty() { "Wren".into() } else { name.into() }
}

/// Writes into the roster what the world keeps of a hero who is here: where they rest and the
/// heart-seeds they carry.
pub fn note(seated: &mut Seated, arms: &Arms, vitals: &Vitals, place: &Place, regions: &Regions) {
    seated.hearts = arms.hearts;
    let at = vitals.returns_to();
    let region = place.0.terrain.region(at.xz());
    if regions.reached.contains(&region) {
        seated.rests = Some((region.x, region.y));
    }
}

#[derive(Message, Serialize, Deserialize)]
struct Join(Visitor);

#[derive(Message, Serialize, Deserialize)]
struct Welcome {
    player: Player,
    world: u64,
    /// The seed of the land, which the guest lays for itself.
    seed: i32,
}

#[derive(Component)]
struct Owner(Entity);

#[derive(Component, Default, PartialEq, Serialize, Deserialize)]
struct Ack(u64);

#[derive(SystemSet, Hash, Debug, PartialEq, Eq, Clone)]
pub struct Received;

/// Once, at the start, for host and guest alike. Opens nothing.
pub fn plugin(app: &mut App) {
    app.add_plugins(replica::replicon());
    link::plugin(app);
    app.add_observer(|_: On<ProtocolMismatch>, mut line: ResMut<Line>| *line = Line::Lost(Loss::Version));
    protocol(app);
    app.configure_sets(FixedUpdate, SimSystems.run_if(not(resource_exists::<Guest>)));
}

fn protocol(app: &mut App) {
    app.add_client_message::<Join>(Channel::Ordered)
        .add_client_message::<input::Keys>(Channel::Unreliable)
        .add_server_message::<Welcome>(Channel::Ordered)
        .replicate::<Ack>()
        .replicate::<Identity>()
        .replicate::<Fortune>();
    app.world_mut().resource_mut::<ProtocolHasher>().add_custom((env!("CARGO_PKG_VERSION"), PROTOCOL));
    replica::install(app);
    app.init_resource::<input::History>()
        .configure_sets(PreUpdate, Received.after(ClientSystems::Receive))
        .add_systems(PreUpdate, (admit, input::receive).chain().after(ServerSystems::Receive).run_if(in_state(ServerState::Running)))
        .add_systems(FixedUpdate, input::play.before(SimSystems).run_if(in_state(ServerState::Running)))
        .add_systems(FixedPostUpdate, (acknowledge, fortunes).run_if(in_state(ServerState::Running)))
        .add_systems(OnEnter(ClientState::Connected), greet.run_if(resource_exists::<Guest>))
        .add_systems(PreUpdate, (welcome, smooth::fighters).in_set(Received).run_if(resource_exists::<Guest>))
        .add_systems(FixedUpdate, (input::send, smooth::predict, smooth::others, smooth::swings).chain().run_if(resource_exists::<Guest>.and_then(in_state(ClientState::Connected))));
}

fn greet(visitor: Res<Visitor>, mut hello: MessageWriter<Join>) {
    hello.write(Join(visitor.clone()));
}

/// The host's part of a hero who is leaving, written down before the hero goes.
fn depart(world: &mut World, hero: Entity) {
    let mut state = SystemState::<(Query<(&Player, &Identity, &Arms, &Vitals, &Body, &Flasks)>, ResMut<Roster>, Res<Place>, Res<Regions>, ResMut<Trials>, ResMut<Kept>)>::new(world);
    if let Ok((heroes, mut roster, place, regions, mut trials, mut kept)) = state.get_mut(world)
        && let Ok((player, who, arms, vitals, body, flasks)) = heroes.get(hero)
    {
        // The host closed: nobody was cut off.
        trials::departs(&mut trials, &mut kept, player.0, false, vitals, flasks);
        if let Some(seated) = roster.heroes.iter_mut().find(|seated| seated.id == who.id) {
            note(seated, arms, vitals, &place, &regions);
            seated.stood = Some(body.at);
        }
    }
    world.despawn(hero);
}

#[allow(clippy::too_many_arguments)]
fn admit(
    mut commands: Commands,
    mut arrivals: MessageReader<FromClient<Join>>,
    clients: Query<(), With<AuthorizedClient>>,
    heroes: Query<(Entity, &Player, &Body, &Arms, &Vitals, &Flasks, Option<&Identity>, Option<&Owner>)>,
    me: Res<Me>,
    (mut roster, mut luck, place, regions): (ResMut<Roster>, ResMut<Luck>, Res<Place>, Res<Regions>),
    mut answers: MessageWriter<ToClients<Welcome>>,
    mut close: MessageWriter<DisconnectRequest>,
    (mut trials, mut kept, mut cuts): (ResMut<Trials>, ResMut<Kept>, ResMut<link::Cuts>),
) {
    let mut here: Vec<(Entity, u64)> = Vec::new();
    let mut home = None;
    let mut inside: Vec<u64> = Vec::new();
    for (id, player, body, arms, vitals, flasks, who, owner) in &heroes {
        if let Some(owner) = owner {
            if !clients.contains(owner.0) {
                // Whoever drops does not stay as a punching bag.
                trials::departs(&mut trials, &mut kept, player.0, cuts.0.contains(&owner.0), vitals, flasks);
                if let Some(seated) = who.and_then(|who| roster.heroes.iter_mut().find(|seated| seated.id == who.id)) {
                    note(seated, arms, vitals, &place, &regions);
                    seated.stood = Some(body.at);
                }
                commands.entity(id).despawn();
                continue;
            }
            here.push((owner.0, who.map_or(0, |who| who.id)));
        } else if *player == me.0 {
            home = Some(body.at);
        }
        inside.extend(who.map(|who| who.id));
    }
    cuts.0.clear();
    for request in arrivals.read() {
        let Some(client) = request.client_id.entity() else { continue };
        if !clients.contains(client) || here.iter().any(|(id, _)| *id == client) { continue }
        let visitor = &request.message.0;
        let sane = visitor.health_most.is_finite() && visitor.health.is_finite();
        let (Some(at), Some(arms), Some(mastery), true) = (home, input::equipment(&visitor.arms), input::learnt(&visitor.mastery), sane) else {
            close.write(DisconnectRequest { client });
            continue;
        };
        // A hero who is already in the world cannot come twice.
        if here.len() >= GUESTS || inside.contains(&visitor.id) {
            close.write(DisconnectRequest { client });
            continue;
        }
        let name = named(&visitor.name);
        let world = roster.world;
        let Some(seated) = roster.seat(visitor.id, &name) else {
            close.write(DisconnectRequest { client });
            continue;
        };
        let player = Player(seated.seat);
        // Where they stood when the line was lost, else where they rest, else beside the host.
        let rests = seated.rests.map(|(x, z)| RegionId::new(x, z)).filter(|id| regions.reached.contains(id));
        let rests = rests.map(|id| if id == HOME { place.0.home().spawn } else { Site::new(place.0.terrain, id).spawn });
        let at = seated.stood.take().unwrap_or_else(|| rests.unwrap_or(at));
        let mut vitals = Vitals::hero(at);
        vitals.health_most = visitor.health_most.clamp(vitals.health_most, HEALTH_MOST);
        // An old oak or a glass heart first: the health they bring was measured with it.
        visitor.skills.fit(&mut vitals);
        vitals.health = visitor.health.clamp(1.0, vitals.health_most);
        if let Some(rests) = rests {
            vitals.return_to(rests);
        }
        let mut arms = arms;
        arms.hearts = std::mem::take(&mut seated.hearts);
        let awaited = (visitor.awaited.0, visitor.awaited.1.min(SPARED));
        luck.resume_for(player, awaited);
        let mut flasks = Flasks::default();
        flasks.used = visitor.flasks.min(flasks.most);
        trials::returns(&trials, &mut kept, player.0, &mut vitals, &mut flasks);
        here.push((client, visitor.id));
        inside.push(visitor.id);
        let carried = carried(&visitor.grown, visitor.arms.bags, world);
        // What they claim to have taken is checked by the rules, as anyone's is.
        // The wait of a Second spring comes with them, within what it can be.
        let spring = if visitor.skills.spring.is_finite() { visitor.skills.spring.clamp(0.0, SPRING_AGAIN) } else { 0.0 };
        let skills = Skills { away: earned(&visitor.grown, &visitor.bounties, world), spring, ..visitor.skills };
        // Their book, under the name they are known by here.
        let mut book = visitor.book.clone();
        book.name = name.clone();
        book.found.truncate(Combo::ALL.len());
        for (_, names) in &mut book.found {
            names.truncate(NAMES_MOST);
            names.iter_mut().for_each(|name| *name = named(name));
        }
        commands.spawn(((skills, book), player, Body::new(at), arms, mastery, Fighter::new(Side::Heroes), vitals, flasks, carried,
            Identity { id: visitor.id, name }, Fortune(awaited.0, awaited.1), Owner(client), input::Queue::default(), Ack::default(), sylva_sim::roots::Deepest(visitor.deepest)));
        answers.write(ToClients { targets: SendTargets::Single(request.client_id), message: Welcome { player, world, seed: place.0.terrain.seed } });
    }
}

fn acknowledge(mut heroes: Query<(&input::Queue, &mut Ack)>) {
    for (queue, mut ack) in &mut heroes {
        ack.set_if_neq(Ack(queue.used));
    }
}

fn fortunes(luck: Res<Luck>, mut heroes: Query<(&Player, &mut Fortune)>) {
    for (player, mut fortune) in &mut heroes {
        let (dry, spared) = luck.awaited_for(*player);
        fortune.set_if_neq(Fortune(dry, spared));
    }
}

/// Every guest's hero leaves the world, with what is theirs written down.
fn send_home(world: &mut World) {
    let gone: Vec<Entity> = world.query_filtered::<Entity, With<Owner>>().iter(world).collect();
    for hero in gone {
        depart(world, hero);
    }
}

/// Bytes a second a guest receives and sends.
pub fn traffic(world: &World) -> (f64, f64) {
    world.get_resource::<ClientStats>().map_or((0.0, 0.0), |stats| (stats.received_bps, stats.sent_bps))
}

/// Keys pressed by guests since they joined, as used by the host or as sent by this guest.
pub fn presses(world: &mut World) -> u64 {
    if world.contains_resource::<Guest>() {
        world.resource::<input::History>().presses
    } else {
        world.query::<&input::Queue>().iter(world).map(|queue| queue.presses).sum()
    }
}

fn welcome(mut commands: Commands, mut me: ResMut<Me>, mut line: ResMut<Line>, mut replies: MessageReader<Welcome>, mut place: ResMut<Place>) {
    for reply in replies.read() {
        if place.0.terrain.seed != reply.seed {
            place.0 = sylva_worldgen::World::new(reply.seed);
        }
        me.0 = reply.player;
        commands.insert_resource(Visiting(reply.world));
        *line = Line::Joined;
    }
}
