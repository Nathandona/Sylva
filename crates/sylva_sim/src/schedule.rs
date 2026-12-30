//! The order of one tick: eight phases one after the other, and in each the systems in the order
//! they run. A new system goes into the list of its phase, where it must run. Nothing is left to
//! chance: the test at the bottom fails if two systems that touch the same thing have no order.
//!
//! What a system spawns or adds is there for every system after it, in the same tick. So moving
//! one up or down a list can change a fight, and the fingerprint says when it did.

use bevy_app::{App, FixedUpdate};
use bevy_ecs::prelude::*;

use crate::{
    SimSystems, balance, book, canyon, clouds, crowd, elites, ending, fight, finds, foe, forest, frostthorn, fungal, gale, gardener, goal, ground, group, hours, laws, loot,
    magic, mastery, movement, named, newspells, night, packs, places, reasons, region, risk, roots, shield, shrine, skills, spell, tracks, trials, wild,
};

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The hour, the land, who lives in it and what each of them is: everyone is there and ready.
    World,
    /// Enemies make up their minds.
    Think,
    /// Heroes do what they asked for: help up, take, rest, drink, attack, cast.
    Act,
    /// What flies lands, and every blow and spell is settled.
    Hits,
    /// What follows from the blows: wounds answered, combinations, gifts and the ground itself.
    Consequences,
    /// What the beaten leave, and who picks it up.
    Loot,
    /// Heroes who fall, and get up again.
    Falls,
    /// Bodies move, and what depends on where they now are.
    Move,
}

pub(crate) fn plugin(app: &mut App) {
    use Phase::*;
    app.configure_sets(FixedUpdate, (World, Think, Act, Hits, Consequences, Loot, Falls, Move).chain().in_set(SimSystems));
    // Outside the phases: a guest moves the water and the pads it was told of, too.
    app.add_systems(FixedUpdate, (places::temple::flow, places::bridge::ropes, tracks::bulk).chain().before(World));

    app.add_systems(
        FixedUpdate,
        (
            (roots::command, hours::tick, roots::gifts::sustain, roots::lay, wild::follow, wild::populate, reasons::populate, places::populate, places::temple::wake, places::mine::wake, places::mark, places::nest::wake, places::mine::rouse, places::mushroom::wake, packs::mark, night::stir, laws::twins).chain(),
            (elites::raise, reasons::harden, places::harden, wild::furnish, finds::lay, tracks::lay, shrine::lay, wild::reach, reasons::waits, places::waits, finds::read, places::unstick).chain(),
            // `roots::spawn` comes after those four: they have never seen a foe of the Roots on the
            // tick it appears, and the runs play differently if they do.
            (wild::travel, region::plant, trials::begin, region::adapt, roots::spawn, ending::unseal, ending::patrols, ending::chambers, roots::adopt, laws::mark).chain(),
            (ending::shelter, ending::stay_down, gardener::tend, gardener::works, group::gather, laws::weigh_down).chain(),
        )
            .chain()
            .in_set(World),
    );
    app.add_systems(
        FixedUpdate,
        (foe::think, roots::hinder, trials::hinder, crowd::press, night::lob, elites::rules, packs::work, packs::leave_again, fungal::shells).chain().in_set(Think),
    );
    app.add_systems(
        FixedUpdate,
        (
            (risk::revive, risk::take, places::temple::turn, places::bridge::let_down, places::mine::light, shrine::touch, loot::handle, risk::rest, goal::remember, reasons::arm, risk::drink, forest::wake, mastery::equip, skills::equip).chain(),
            (fight::act, places::mine::burrows, places::temple::blows, spell::cast, fight::strike, fungal::sow, spell::send_back, fight::bleed, wild::fall).chain(),
        )
            .chain()
            .in_set(Act),
    );
    app.add_systems(
        FixedUpdate,
        (
            (magic::fly, magic::spread, magic::burst, spell::resolve, gardener::strokes, reasons::claim, places::claim, places::answer, fungal::spores, places::nest::pen).chain(),
            (gardener::hexes, named::fade, named::echoes, named::ready, named::falls, spell::dodge, named::lights, laws::fallen, laws::dodges, shield::answer, mastery::count, frostthorn::linger, frostthorn::tend).chain(),
            (gardener::weak_points, gale::count, gale::tend, ending::laws, balance::weigh).chain(),
        )
            .chain()
            .in_set(Hits),
    );
    app.add_systems(
        FixedUpdate,
        (
            (book::watch, newspells::spring, roots::gifts::react, book::write, fight::answer, fight::tread, ending::tally).chain(),
            (region::mend, ground::smoulder, ground::stir, canyon::vents, region::nectar, finds::storm, finds::burn, finds::soak).chain(),
        )
            .chain()
            .in_set(Consequences),
    );
    app.add_systems(
        FixedUpdate,
        (loot::leave, night::leave, loot::pick).chain().in_set(Loot),
    );
    app.add_systems(
        FixedUpdate,
        (named::shells, risk::count, risk::fall, roots::stay, trials::watch, shrine::tend, fight::fall_and_return, trials::leave, risk::rise, ending::light, risk::remember).chain().in_set(Falls),
    );
    app.add_systems(
        FixedUpdate,
        (places::temple::carry, movement::keep_apart, movement::step, places::bridge::climbs, places::temple::ashore, places::temple::win, places::temple::hint, laws::restless, roots::hold_still, roots::progress, gardener::shut_in, forest::roots, clouds::tide, tracks::mind, tracks::carry).chain().in_set(Move),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings};

    /// Two systems that write what the other reads must say which goes first.
    #[test]
    fn nothing_is_left_to_chance() {
        let mut app = App::new();
        app.add_plugins(crate::SimPlugin);
        app.world_mut().schedule_scope(FixedUpdate, |world, schedule| {
            schedule.set_build_settings(ScheduleBuildSettings { ambiguity_detection: LogLevel::Error, ..Default::default() });
            if let Err(error) = schedule.initialize(world) {
                panic!("{}", error.to_string(schedule.graph(), world));
            }
        });
    }
}
