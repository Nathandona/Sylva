//! One list for both ends. Replicon holds dependent messages until the
//! corresponding entity insertions have been applied.
use super::*;
use bevy::ecs::entity::EntityMapper;
use bevy_replicon::shared::{server_entity_map::ServerEntityMap, replication::registry::{receive_fns::default_remove, rule_fns::{default_serialize, default_deserialize}}};

/// The same in every copy: a program is host or guest at run time, so both ends are set up, and
/// what only one does waits for it.
pub(super) fn install(app: &mut App) {
    macro_rules! objects {
        ($($kind:ty),*) => {$(
            app.register_required_components::<$kind, Replicated>();
            app.replicate::<$kind>();
        )*};
    }
    objects!(Body, loot::Fallen, loot::Chest, finds::Lantern, finds::Spring, ground::Sprout,
        region::Lotus, magic::Shot, magic::Roots, magic::Blast, canyon::Vent, forest::Spoke,
        clouds::Tide, fungal::Cloud, gardener::Hex, gardener::Stroke, spell::Field);
    app.replicate::<Player>().replicate::<Gait>().replicate::<Vitals>().replicate::<Arms>()
        .replicate::<mastery::Mastery>().replicate::<foe::Foe>().replicate::<foe::Brain>()
        .replicate::<wild::Lair>().replicate::<forest::Woken>().replicate::<elites::Elite>()
        .replicate::<packs::Role>().replicate::<packs::Band>().replicate::<packs::Called>()
        .replicate::<packs::Cast>().replicate::<reasons::Quarry>().replicate::<night::Prowls>()
        .replicate::<ending::Waiting>().replicate::<gardener::Gardener>().replicate::<gardener::Weak>();
    // The HUD needs these even before a connection is established. Sign
    // the existing resource entities so replication reuses them.
    macro_rules! shared {
        ($($kind:ty => $id:literal),*) => {$(
            app.init_resource::<$kind>().replicate::<$kind>();
            let id = app.world().resource_entity::<$kind>().unwrap();
            let mut resource = app.world_mut().entity_mut(id);
            resource.insert(Signature::from_hash($id));
            resource.insert(Replicated);
        )*};
    }
    shared!(hours::Clock => 1, region::Regions => 2, risk::Remnants => 3, ending::Tally => 4, risk::Beaten => 5);
    // Entity references inside tuples and nested values aren't component fields.
    app.replicate_with(RuleFns::<Fighter>::new(default_serialize, |ctx, bytes| {
        let mut fighter: Fighter = default_deserialize(ctx, bytes)?;
        if let Some(seed) = &mut fighter.marks.seed { seed.by = ctx.get_mapped(seed.by); }
        if let Some((_, foe, _)) = &mut fighter.shield.earned { *foe = ctx.get_mapped(*foe); }
        Ok(fighter)
    }));
    app.replicate_with(RuleFns::<risk::Flasks>::new(default_serialize, |ctx, bytes| {
        let mut flasks: risk::Flasks = default_deserialize(ctx, bytes)?;
        if let Some((friend, _)) = &mut flasks.helping { *friend = ctx.get_mapped(*friend); }
        Ok(flasks)
    }));
    // A host receives nothing, so these only ever run for a guest.
    app.set_receive_fns::<Body>(smooth::keep_told::<Body>, default_remove::<Body>)
        .set_receive_fns::<Fighter>(smooth::keep_told::<Fighter>, default_remove::<Fighter>);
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
            app.add_server_message::<News>(Channel::Ordered);
            $(app.add_message::<$kind>();
            app.add_systems(FixedPostUpdate, (|mut events: MessageReader<$kind>, mut out: MessageWriter<ToClients<News>>| {
                for event in events.read() {
                    out.write(ToClients { targets: SendTargets::CLIENTS_ONLY, message: News::$name(*event) });
                }
            }).run_if(in_state(ServerState::Running)));)*
            app.add_systems(PreUpdate, deliver.after(ClientSystems::Receive).run_if(resource_exists::<Guest>));
        }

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
    Rested(risk::Rested) who, Revived(risk::Revived) who by, Solved(finds::Solved),
}
