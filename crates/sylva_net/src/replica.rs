//! One list for both ends. Replicon holds dependent messages until the
//! corresponding entity insertions have been applied.
use super::{lean::{Turn, tell}, *};
use sylva_sim::roots;
use bevy_replicon::{client::confirm_history::ConfirmHistory, server::server_tick::ServerTick, shared::server_entity_map::ServerEntityMap};

/// The one setting of replicon: it sends when told to, and not on every tick.
pub(super) fn replicon() -> impl PluginGroup {
    RepliconPlugins.set(ServerPlugin { tick_schedule: None, ..ServerPlugin::default() })
}

/// What the host does at the end of a tick, in this order.
#[derive(SystemSet, Hash, Debug, PartialEq, Eq, Clone)]
struct Packing;

/// The same in every copy: a program is host or guest at run time, so both ends are set up, and
/// what only one does waits for it.
pub(super) fn install(app: &mut App) {
    macro_rules! objects {
        ($($kind:ty),*) => {$(
            app.register_required_components::<$kind, Replicated>();
            app.replicate::<$kind>();
        )*};
    }
    objects!(loot::Fallen, loot::Chest, finds::Lantern, finds::Spring, ground::Sprout,
        region::Lotus, magic::Roots, magic::Blast, canyon::Vent, forest::Spoke,
        clouds::Tide, fungal::Cloud, gardener::Hex, gardener::Stroke, spell::Field, places::temple::Sluice, places::mine::Lamps, sylva_sim::named::Chimed, sylva_sim::tracks::Beast,
        sylva_sim::shrine::Shrine);
    app.register_required_components::<Body, Replicated>();
    app.register_required_components::<magic::Shot, Replicated>();
    app.replicate::<Player>().replicate::<Gait>().replicate::<Arms>()
        .replicate::<mastery::Mastery>().replicate::<foe::Foe>()
        .replicate::<roots::Delver>().replicate::<roots::Deepest>().replicate::<roots::Prey>()
        .replicate::<wild::Lair>().replicate::<forest::Woken>().replicate::<elites::Elite>()
        .replicate::<packs::Role>().replicate::<packs::Band>().replicate::<packs::Called>()
        .replicate::<packs::Cast>().replicate::<reasons::Quarry>().replicate::<places::Keeper>().replicate::<places::Dormant>()
        .replicate::<night::Prowls>()
        .replicate::<ending::Waiting>().replicate::<gardener::Gardener>().replicate::<gardener::Weak>()
        .replicate::<sylva_sim::book::Book>();
    app.register_required_components::<roots::Knot, Replicated>();
    app.replicate::<roots::Knot>();
    app.init_resource::<Turn>()
        .configure_sets(FixedPostUpdate, Packing.run_if(in_state(ServerState::Running)))
        .add_systems(FixedPostUpdate, (
            (|mut turn: ResMut<Turn>| turn.0 = turn.0.wrapping_add(1), lean::far_away).chain().before(Packing),
            (|turn: Res<Turn>, mut tick: ResMut<ServerTick>| {
                if turn.sends() { tick.increment() }
            }).after(Packing),
        ).chain().run_if(in_state(ServerState::Running)));
    tell::<Body>(app, Packing);
    tell::<Fighter>(app, Packing);
    tell::<Vitals>(app, Packing);
    tell::<magic::Shot>(app, Packing);
    tell::<foe::Brain>(app, Packing);
    tell::<risk::Flasks>(app, Packing);
    tell::<hours::Clock>(app, Packing);
    tell::<roots::Delve>(app, Packing);
    tell::<sylva_sim::skills::Skills>(app, Packing);
    tell::<sylva_sim::spells::double::Double>(app, Packing);
    tell::<trials::Trials>(app, Packing);
    // The HUD needs these even before a connection is established. Sign
    // the existing resource entities so replication reuses them.
    macro_rules! shared {
        ($($kind:ty => $id:literal),*) => {$(
            app.init_resource::<$kind>();
            let id = app.world().resource_entity::<$kind>().unwrap();
            app.world_mut().entity_mut(id).insert((Signature::from_hash($id), Replicated));
        )*};
    }
    shared!(hours::Clock => 1, region::Regions => 2, risk::Remnants => 3, ending::Tally => 4, risk::Beaten => 5, trials::Trials => 6, roots::Delve => 7);
    app.replicate::<region::Regions>().replicate::<risk::Remnants>().replicate::<ending::Tally>().replicate::<risk::Beaten>();
    // Those stay from one visit to the next, with the count of the host of before. A host that has
    // opened again counts from nothing, and replicon does not allow a count to go back.
    app.add_systems(OnEnter(ClientState::Connecting), |mut commands: Commands, shared: Query<Entity, (With<Signature>, With<ConfirmHistory>)>| {
        shared.iter().for_each(|entity| { commands.entity(entity).remove::<ConfirmHistory>(); });
    });
    // A guest who comes again starts counting their ticks anew, as the host does.
    app.add_systems(OnEnter(ClientState::Connected), |history: Option<ResMut<input::History>>| {
        if let Some(mut history) = history { *history = default(); }
    });
    messages(app);
}

// A shot can already be gone. Never invent an entity for a message or use
// a server ID to look up an unrelated local entity.
fn local(map: &ServerEntityMap, id: Entity) -> Entity {
    map.to_client().get(&id).copied().unwrap_or(Entity::PLACEHOLDER)
}

macro_rules! news {
    ($($name:ident($kind:ty) $($field:ident)* $(? $optional:ident)?),* $(,)?) => {
        #[derive(Message, Serialize, Deserialize, Clone, Copy)]
        enum News { $($name($kind)),* }

        fn messages(app: &mut App) {
            app.add_server_message::<News>(Channel::Ordered).init_resource::<Gathered>()
                .add_systems(PreUpdate, deliver.after(ClientSystems::Receive).run_if(in_state(ClientState::Connected)))
                // What happened is told together with what it left behind.
                .add_systems(FixedPostUpdate, (|turn: Res<Turn>, mut news: ResMut<Gathered>, mut out: MessageWriter<ToClients<News>>| {
                    if turn.sends() {
                        for message in news.0.drain(..) {
                            out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message });
                        }
                    }
                }).after(Packing).run_if(in_state(ServerState::Running)));
            $(
                app.add_message::<$kind>();
                app.add_systems(FixedPostUpdate, (|mut events: MessageReader<$kind>, mut news: ResMut<Gathered>| {
                    news.0.extend(events.read().map(|event| News::$name(*event)));
                }).in_set(Packing));
            )*
        }

        #[derive(Resource, Default)]
        struct Gathered(Vec<News>);

        #[allow(unused_mut)]
        fn deliver(mut commands: Commands, mut incoming: MessageReader<News>, map: Res<ServerEntityMap>) {
            for &event in incoming.read() {
                match event {
                    $(News::$name(mut value) => {
                        $(value.$field = local(&map, value.$field);)*
                        $(value.$optional = value.$optional.map(|id| local(&map, id));)?
                        commands.write_message(value);
                    })*
                }
            }
        }
    }
}

news! {
    Struck(fight::Struck) by victim, Earned(mastery::Earned) by,
    Fizzled(magic::Fizzled), Burst(magic::Burst), Turned(forest::Turned) boss,
    Spelled(spell::Spelled) by, Refused(spell::Refused) by, Reacted(spell::Reacted) by ?victim,
    Dodged(spell::Dodged) by whom, Returned(spell::Returned) by whom, Guarded(shield::Guarded) by whom,
    Picked(loot::Picked) by, Planted(region::Planted) by, Reached(wild::Reached) by,
    Fell(wild::Fell) who, Travelled(wild::Travelled) by, Resting(risk::Resting) who,
    Gave(region::Gave) by,
    Found(sylva_sim::book::Discovered) by,
    Called(trials::Called) by, Over(trials::Over), Ended(roots::Ended) who,
    Rested(risk::Rested) who, Revived(risk::Revived) who by, Solved(finds::Solved),
    Rattled(places::nest::Rattled),
}
