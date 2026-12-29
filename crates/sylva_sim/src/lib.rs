//! The rules of the game. Runs on a fixed tick and never touches rendering or devices:
//! players send an `Intent`, the simulation decides what happens. A co-op server will run
//! this same crate, so nothing here may assume there is only one player.

pub mod answers;
pub mod arms;
pub mod balance;
pub mod book;
pub mod bot;
pub mod bout;
pub mod canyon;
pub mod elites;
pub mod clouds;
pub mod crowd;
pub mod ending;
pub mod fight;
#[cfg(test)]
mod fingerprint;
pub mod finds;
pub mod foe;
pub mod frostthorn;
pub mod gale;
pub mod forest;
pub mod fungal;
pub mod gardener;
pub mod glide;
pub mod goal;
pub mod ground;
pub mod group;
pub mod hours;
pub mod laws;
pub mod loot;
pub mod magic;
pub mod movement;
pub mod newspells;
pub mod night;
pub mod numbers;
pub mod packs;
pub mod reasons;
pub mod region;
pub mod risk;
pub mod roots;
pub mod roster;
pub mod mastery;
pub mod shield;
pub mod skills;
pub mod spell;
pub mod spells;
pub mod trials;
#[cfg(test)]
mod testing;
pub mod wear;
pub mod wild;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3};
use bevy_time::{Fixed, Time};
use sylva_worldgen::World;

pub const TICKS_PER_SECOND: f64 = 60.0;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .add_message::<fight::Struck>()
            .add_message::<mastery::Earned>()
            .add_message::<book::Deed>()
            .add_message::<book::Discovered>()
            .add_message::<magic::Fizzled>()
            .add_message::<magic::Burst>()
            .add_message::<forest::Turned>()
            .add_message::<spell::Spelled>()
            .add_message::<spell::Refused>()
            .add_message::<spell::Reacted>()
            .add_message::<spell::Dodged>()
            .add_message::<spell::Returned>()
            .add_message::<shield::Guarded>()
            .add_message::<loot::Picked>()
            .add_message::<region::Planted>()
            .add_message::<region::Gave>()
            .add_message::<wild::Reached>()
            .add_message::<wild::Fell>()
            .add_message::<wild::Travelled>()
            .init_resource::<region::Regions>()
            .init_resource::<roster::Roster>()
            .init_resource::<hours::Clock>()
            .init_resource::<risk::Beaten>()
            .init_resource::<risk::Remnants>()
            .add_message::<risk::Resting>()
            .add_message::<risk::Rested>()
            .add_message::<risk::Revived>()
            .init_resource::<finds::Slain>()
            .add_message::<finds::Solved>()
            .init_resource::<loot::Luck>()
            .init_resource::<ending::Tally>()
            .init_resource::<ending::Patrols>()
            .init_resource::<ending::Chambers>()
            // The way to the end, and its keeper.
            .add_systems(FixedUpdate, (ending::unseal, ending::patrols, ending::chambers, ending::shelter, ending::stay_down, gardener::tend, gardener::works).chain().after(wild::reach).before(foe::think).in_set(SimSystems))
            .add_systems(FixedUpdate, (gardener::strokes, gardener::hexes, gardener::weak_points, ending::laws, ending::tally).chain().after(spell::resolve).before(loot::leave).in_set(SimSystems))
            .add_systems(FixedUpdate, ending::light.after(risk::rise).in_set(SimSystems))
            .add_systems(FixedUpdate, gardener::shut_in.after(movement::step).in_set(SimSystems))
            .add_systems(FixedUpdate, goal::remember.after(risk::rest).in_set(SimSystems))
            .add_systems(FixedUpdate, reasons::waits.after(wild::reach).before(foe::think).in_set(SimSystems))
            .add_systems(FixedUpdate, (reasons::populate.after(wild::populate).before(elites::raise), reasons::harden.after(elites::raise).before(foe::think)).in_set(SimSystems))
            .add_systems(FixedUpdate, reasons::arm.after(risk::rest).before(loot::leave).in_set(SimSystems))
            .add_systems(FixedUpdate, reasons::claim.after(spell::resolve).before(loot::leave).in_set(SimSystems))
            .add_systems(FixedUpdate, mastery::equip.after(forest::wake).before(fight::act).in_set(SimSystems))
            .add_systems(FixedUpdate, skills::equip.after(forest::wake).before(fight::act).in_set(SimSystems))
            .add_systems(FixedUpdate, newspells::spring.after(spell::resolve).before(risk::count).in_set(SimSystems))
            .add_systems(FixedUpdate, (frostthorn::linger, frostthorn::tend).chain().after(spell::dodge).after(shield::answer).before(balance::weigh).in_set(SimSystems))
            .add_systems(FixedUpdate, (gale::count, gale::tend).chain().after(frostthorn::tend).before(balance::weigh).in_set(SimSystems))
            .add_systems(FixedUpdate, (book::watch.after(balance::weigh).before(newspells::spring), book::write.after(newspells::spring).before(loot::leave)).in_set(SimSystems))
            .add_systems(FixedUpdate, mastery::count.after(shield::answer).before(loot::leave).in_set(SimSystems))
            .add_systems(FixedUpdate, crowd::press.after(foe::think).before(night::lob).in_set(SimSystems))
            .init_resource::<trials::Trials>()
            .init_resource::<trials::Kept>()
            .add_message::<trials::Called>()
            .add_message::<trials::Over>()
            .add_systems(FixedUpdate, (trials::begin.after(region::plant).before(laws::mark), trials::watch.after(risk::fall).before(risk::rise), trials::leave.after(trials::watch)).in_set(SimSystems))
            .add_plugins(roots::plugin)
            .add_systems(FixedUpdate, (laws::mark, laws::weigh_down).chain().after(wild::reach).before(foe::think).in_set(SimSystems))
            .add_systems(FixedUpdate, laws::twins.after(wild::populate).before(elites::raise).in_set(SimSystems))
            .add_systems(FixedUpdate, (laws::dodges, laws::fallen).after(spell::resolve).after(spell::dodge).before(loot::leave).in_set(SimSystems))
            .add_systems(FixedUpdate, laws::restless.after(movement::step).in_set(SimSystems))
            .init_resource::<night::Beaten>()
            .add_systems(
                FixedUpdate,
                (
                    (hours::tick, wild::follow, wild::populate, packs::mark, night::stir, elites::raise, wild::furnish, finds::lay, wild::reach, finds::read).chain(),
                    (wild::travel, region::plant, region::adapt, group::gather.after(reasons::harden).after(gardener::tend), foe::think, (night::lob, elites::rules, packs::work, packs::leave_again, fungal::shells).chain(), (risk::revive, risk::take, loot::handle, risk::rest).chain(), (risk::drink, forest::wake, fight::act, spell::cast, fight::strike, fungal::sow, spell::send_back).chain(), fight::bleed, wild::fall, (magic::fly, magic::spread, magic::burst, spell::resolve, fungal::spores, spell::dodge, shield::answer, balance::weigh).chain(), (fight::answer, fight::tread, region::mend, ground::smoulder, ground::stir, canyon::vents).chain(), (region::nectar, finds::storm, finds::burn, finds::soak).chain(), loot::leave, night::leave, loot::pick, (risk::count, risk::fall, fight::fall_and_return, risk::rise, risk::remember).chain(), movement::keep_apart, movement::step, (forest::roots, clouds::tide).chain()).chain(),
                )
                    .chain()
                    .in_set(SimSystems),
            );
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SimSystems;

/// The world everyone is in.
#[derive(Resource)]
pub struct Place(pub World);

/// Identifies whose body this is.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
#[require(risk::Flasks, skills::Skills, roots::Deepest, book::Book)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Player(pub u8);

/// What a player wants to do. The only thing a client may write.
#[derive(Component, Clone, Copy, Default, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Intent {
    /// Direction on the ground (x, z), at most 1 long.
    pub walk: Vec2,
    pub run: bool,
    /// Presses stay set until a tick has used them, so none is lost between ticks.
    pub jump: bool,
    /// The jump key is still down: letting go early makes a lower jump.
    pub jump_held: bool,
    pub roll: bool,
    /// Drink from a flask.
    pub drink: bool,
    pub attack: bool,
    pub heavy: bool,
    /// Still pressed: holds a heavy attack back.
    pub heavy_held: bool,
    /// Spell to cast, by the place of its seed: 0, 1 or 2, empty ones included.
    pub cast: Option<u8>,
    /// Seed to plant in the weapon, or to take out of it.
    pub plant: Option<arms::Seed>,
    /// The key that seed is for: 0, 1 or 2. Without one it goes to the first free one, or out.
    pub socket: Option<u8>,
    /// What the heart-seed becomes, once and for all.
    pub grow: Option<arms::Seed>,
    /// Heart-tree to go to, from another one.
    pub travel: Option<sylva_worldgen::RegionId>,
    /// Open or take the closest thing in reach.
    pub reach_out: bool,
    /// Hold a weapon, put clothes on, or take them off.
    pub hold: Option<arms::Own>,
    /// Put something down, for whoever wants it.
    pub toss: Option<arms::Own>,
    /// The attack a foe means to make, for those that have several. A hero's weapon decides.
    pub art: Option<arms::Attack>,
    /// The guardian of the heart-tree here, called again with these hardships (`trials.rs`).
    pub trial: Option<u8>,
    /// What is asked of the Roots (`roots/`).
    pub roots: Option<roots::Ask>,
    /// A change of mastery to take: the feat, and 0 to have neither of its two, 1 or 2.
    pub choose: Option<(u8, u8)>,
    /// Something taken or given back in the skill tree, or a spell put on a key.
    pub lesson: Option<skills::Lesson>,
    /// Where the player looks, to aim when no enemy is locked.
    pub look: Option<Vec2>,
    /// Direction to keep looking at, such as a locked enemy.
    pub face: Option<Vec2>,
}

/// How someone moves.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Gait {
    pub walk: f32,
    pub run: f32,
    /// How quickly they turn.
    pub turn: f32,
    pub radius: f32,
}

impl Default for Gait {
    fn default() -> Self {
        Self { walk: 4.2, run: 7.4, turn: 14.0, radius: 0.32 }
    }
}

#[derive(Component, Clone, Copy, Debug)]
#[require(Intent, Gait)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub at: Vec3,
    /// Position one tick ago, for smooth drawing between ticks.
    pub before: Vec3,
    pub velocity: Vec3,
    /// Heading in radians, 0 looks towards -z.
    pub yaw: f32,
    pub grounded: bool,
    /// Seconds left in which a jump is still allowed after leaving the ground.
    pub footing: f32,
    /// Seconds left in which a jump asked for too early still counts.
    pub jump_asked: f32,
    /// Seconds left in the current roll.
    pub roll: f32,
    pub roll_rest: f32,
    /// Ground speed imposed by an attack or a wound, instead of walking.
    pub driven: Option<Vec2>,
    /// Speed of a push, which fades.
    pub shove: Vec2,
    /// Seconds left of the short stop when a hit lands.
    pub freeze: f32,
    /// Share of the usual speed, less when cold.
    pub pace: f32,
    /// In a column of wind, where a jump goes far, and carried by it until the ground.
    pub lifts: bool,
    pub borne: bool,
    /// How far a roll goes, compared to a usual one, and whether feet hold on ice: see `wear.rs`.
    pub rolls: f32,
    pub rooted: bool,
    /// The last place with solid ground all around: a fall into the clouds ends there.
    pub firm: Vec3,
    /// Under the glider, and how: see `glide.rs`.
    pub gliding: bool,
    /// Hands on a wall: the way into it.
    pub climbing: Option<Vec2>,
    /// Seconds left of pulling over its edge, and how high that is.
    pub mantle: f32,
    pub lip: f32,
    /// Seconds spent pushing against a wall, and seconds before one can be taken again.
    pub pushing: f32,
    pub unclung: f32,
    /// Came down or leapt with more speed than legs give: they run out of it.
    pub coasting: bool,
    /// Seconds of the run that makes the stride grow, and since the last blow given or taken.
    pub strides: f32,
    pub quiet: f32,
    /// The column of air made by a spell that holds this hero: its middle and its top. Found again
    /// at every tick, so it is never sent.
    #[serde(skip)]
    pub spout: Option<(Vec2, f32)>,
}

impl Body {
    pub fn new(at: Vec3) -> Self {
        Self {
            at,
            before: at,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            grounded: true,
            footing: 0.0,
            jump_asked: 0.0,
            roll: 0.0,
            roll_rest: 0.0,
            driven: None,
            shove: Vec2::ZERO,
            freeze: 0.0,
            pace: 1.0,
            lifts: false,
            borne: false,
            rolls: 1.0,
            rooted: false,
            firm: at,
            gliding: false,
            climbing: None,
            mantle: 0.0,
            lip: 0.0,
            pushing: 0.0,
            unclung: 0.0,
            coasting: false,
            strides: 0.0,
            quiet: glide::NO_FIGHT,
            spout: None,
        }
    }

    pub fn can_roll(&self) -> bool {
        self.grounded && self.roll_rest == 0.0
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos())
    }
}
