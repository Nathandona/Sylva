//! Fights of the player made of numbers (`bot.rs`), and what is counted in them. Each one is a
//! small world of its own: the first glade, a hero at the spawn, and enemies that hunt them.
//! `cargo run -p sylva_sim --example duel` prints the tables, `docs/balance.md` reads them.

use crate::elites::Rule;
use crate::places;
use crate::{
    Body, Intent, Place, Player as Hero, SimPlugin, SimSystems,
    arms::{Knack, Arms, Attack, Seed, Weapon},
    bot::{Danger, Me, Player, Seen, Sight, Skill},
    canyon::Vent,
    fungal::Cloud,
    gardener::{Hex, Stroke},
    clouds::Tide,
    crowd::Upheaved,
    elites::Elite,
    fight::{Fighter, Side, Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    forest::Spoke,
    loot::first_seeds,
    skills as tree,
    magic::{Blast, Roots, Shot},
    packs::{Band, Cast, Role, lots},
    reasons,
    risk::{FLASK_HEALS, Flasks},
    spell::{Dodged, Reacted, Returned, Spelled, drawn_by},
    shield::Guarded,
    laws::{Decreed, Law, Laws, Under},
    region::Regions,
    wild::Quiet,
};
use bevy_app::{App, FixedUpdate};
use bevy_ecs::{message::{MessageCursor, message_update_system}, prelude::*, schedule::SingleThreadedExecutor};
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::{Fixed, Time, TimePlugin};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, atomic::{AtomicUsize, Ordering}},
    time::Duration,
};
use sylva_worldgen::{Dweller, Odd, World, first_tree::{ARENA_AT, ground_at}};

const SEED: i32 = 7;
const TICK: f32 = 1.0 / 60.0;
/// A fight that lasts longer is lost: nobody stays that long.
const GIVES_UP: f32 = 150.0;
const GIVES_UP_GUARDIAN: f32 = 300.0;
/// How far ahead of the hero enemies are when a fight begins, and between two of them.
const AWAY: f32 = 7.0;
const BESIDE: f32 = 2.5;

/// One enemy of a fight.
#[derive(Clone, Copy, Debug)]
pub enum Who {
    Plain(Dweller),
    Elite(Dweller),
    Role(Dweller, Role),
    /// The wanted of a region, with this rule.
    Wanted(Dweller, Odd),
    /// The keeper of a fort.
    Keeper,
}

impl Who {
    pub fn kind(self) -> Dweller {
        match self {
            Who::Keeper => Dweller::Scorpion,
            Who::Plain(kind) | Who::Elite(kind) | Who::Role(kind, _) | Who::Wanted(kind, _) => kind,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub name: String,
    pub foes: Vec<Who>,
}

impl Scene {
    pub fn new(name: impl Into<String>, foes: &[Who]) -> Self {
        Self { name: name.into(), foes: foes.to_vec() }
    }

    pub fn guardian(&self) -> bool {
        self.foes.iter().any(|who| who.kind().guards())
    }
}

/// The guardians that are measured. The Gardener will be one more line here.
pub const GUARDIANS: [Dweller; 4] = [Dweller::Elder, Dweller::Lion, Dweller::Mantis, Dweller::Moth];
pub const ORDINARY: [Dweller; 13] = [
    Dweller::Hollow, Dweller::Thistle, Dweller::Boulder, Dweller::Crane, Dweller::Bell, Dweller::Ram,
    Dweller::Scorpion, Dweller::Lizard, Dweller::Whirl, Dweller::Stalker,
    Dweller::Puffball, Dweller::Shellcap, Dweller::Glimmer,
];

pub fn name(kind: Dweller) -> String {
    format!("{kind:?}").to_lowercase()
}

pub fn alone(kind: Dweller) -> Scene {
    Scene::new(name(kind), &[Who::Plain(kind)])
}

pub fn elites() -> Vec<Scene> {
    ORDINARY.into_iter().filter(|kind| Elite::of(*kind).is_some()).map(|kind| Scene::new(format!("elite {}", name(kind)), &[Who::Elite(kind)])).collect()
}

/// Groups of two and three, and camps as `finds.rs` fills them: three in the first region, four or
/// five further, mostly with a role.
pub fn groups() -> Vec<Scene> {
    use Dweller::*;
    use Who::Plain as P;
    vec![
        Scene::new("2 hollows", &[P(Hollow), P(Hollow)]),
        Scene::new("hollow+thistle", &[P(Hollow), P(Thistle)]),
        Scene::new("2 hollows+thistle", &[P(Hollow), P(Hollow), P(Thistle)]),
        Scene::new("hollow+thistle+boulder", &[P(Hollow), P(Thistle), P(Boulder)]),
        Scene::new("camp", &[P(Hollow), Who::Role(Hollow, Role::Mender), P(Thistle)]),
        Scene::new("camp of 4", &[Who::Role(Hollow, Role::Shield), P(Hollow), P(Thistle), P(Boulder)]),
    ]
}

/// What a hero plausibly has this many regions from the start. See `docs/balance.md`.
#[derive(Clone, Debug)]
pub struct Kit {
    pub weapon: Weapon,
    pub power: u32,
    pub slots: usize,
    pub health: f32,
    pub seeds: Vec<Seed>,
    /// What was taken in the skill tree, and the spells on the keys. With neither, the seeds keep
    /// their spells on the keys.
    pub taken: Vec<tree::Skill>,
    pub keys: Vec<tree::Spell>,
    /// What the weapon does besides, for a named one (`named.rs`).
    pub knack: Option<Knack>,
}

impl Kit {
    /// The worn weapon one sets out with, and no seed.
    pub fn start(weapon: Weapon) -> Self {
        Self { weapon, power: 10, slots: 1, health: 100.0, seeds: Vec::new(), taken: Vec::new(), keys: Vec::new(), knack: None }
    }

    /// The same hero with `points` of the tree in each branch named, taken the way a player takes
    /// them: boosts, a change, both new spells, the last power (the first or the second of its row,
    /// neither past that) and the other changes. The keys hold the new spells, then the free ones.
    pub fn grown(mut self, branches: &[(Seed, u16)], last: usize) -> Self {
        use crate::skills::{Row, Skill, Spell};
        let mut new = Vec::new();
        for &(seed, points) in branches {
            let of = |row| Skill::of(seed).filter(move |skill| skill.row() == row);
            let wanted = of(Row::Boost).chain(of(Row::Change).take(1)).chain(of(Row::Spell)).chain(of(Row::Last).skip(last).take(1)).chain(of(Row::Change).skip(1));
            let mut spent = 0;
            for skill in wanted {
                let row = skill.row();
                if spent + row.price() <= points && spent >= row.opens() {
                    spent += row.price();
                    new.extend(skill.teaches());
                    self.taken.push(skill);
                }
            }
            self.seeds.push(seed);
        }
        new.truncate(2);
        self.keys = new.into_iter().chain(branches.iter().map(|(seed, _)| Spell::of(*seed))).take(3).collect();
        self
    }

    /// `seeded`: with the seeds one usually has there, or with none.
    pub fn at(far: u32, weapon: Weapon, seeded: bool) -> Self {
        let mut kit = Self::start(weapon);
        if far == 0 {
            kit.seeds = if seeded { vec![Seed::Ember] } else { Vec::new() };
            return kit;
        }
        // A rare weapon of the region before: 15 to 20, and 2 more for each region on the way.
        kit.power = (16 + 2 * far).min(crate::arms::POWER_LIMIT);
        kit.slots = 3;
        // The heart-fruit of each guardian on the way.
        kit.health = (100.0 + 20.0 * far as f32).min(crate::loot::HEALTH_LIMIT);
        // The two of the first region, and from two regions out, one that a guardian kept.
        let seeds = if far == 1 { 2 } else { 3 };
        kit.seeds = if seeded { [Seed::Ember, Seed::Frost, Seed::Thorn][..seeds].to_vec() } else { Vec::new() };
        kit
    }

    /// The hero who meets the first guardian: a fine weapon from the first chests, and the seeds of
    /// two of them.
    pub fn glade(weapon: Weapon) -> Self {
        Self { power: 14, slots: 2, seeds: vec![Seed::Ember, Seed::Frost], ..Self::start(weapon) }
    }

    /// Who goes straight for the guardian with what the road gave.
    pub fn road(weapon: Weapon) -> Self {
        Self { power: 13, seeds: vec![Seed::Ember], ..Self::start(weapon) }
    }

    /// Who opened every chest of the glade and was lucky.
    pub fn thorough(weapon: Weapon) -> Self {
        Self { power: 17, slots: 3, seeds: vec![Seed::Ember, Seed::Frost], ..Self::start(weapon) }
    }
}

/// What a hero carries from one fight into the next.
#[derive(Clone, Copy, Debug)]
pub struct Carry {
    pub health: f32,
    pub used: u8,
    pub sap: f32,
}

/// Where the damage of the hero came from.
pub const SHARES: [&str; 5] = ["light", "heavy", "spell", "reaction", "over time"];

/// What happened in one fight, or the sum of many.
#[derive(Clone, Default, Debug)]
pub struct Tally {
    pub fights: u32,
    pub won: u32,
    /// Lost because nobody fell in time.
    pub slow: u32,
    /// Seconds of the fights that were won.
    pub seconds: f32,
    /// Health lost, as a share of all of it.
    pub lost: f32,
    pub flasks: f32,
    pub dodges: f32,
    pub breaks: f32,
    /// Damage dealt, by `SHARES`.
    pub dealt: [f32; 5],
    /// Sap that came when there was no room for it, and all that came.
    pub wasted: f32,
    pub drawn: f32,
    pub casts: BTreeMap<&'static str, u32>,
    /// By attack of the enemy: times it was begun, times it hurt, the hardest it hit as a share of
    /// all health, and how often it was the last blow.
    pub blows: BTreeMap<String, Blows>,
    pub end: Option<Carry>,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Blows {
    pub begun: u32,
    pub hit: u32,
    pub hardest: f32,
    pub killed: u32,
}

impl Tally {
    pub fn add(&mut self, other: &Tally) {
        self.fights += other.fights;
        self.won += other.won;
        self.slow += other.slow;
        self.seconds += other.seconds;
        self.lost += other.lost;
        self.flasks += other.flasks;
        self.dodges += other.dodges;
        self.breaks += other.breaks;
        (0..5).for_each(|i| self.dealt[i] += other.dealt[i]);
        self.wasted += other.wasted;
        self.drawn += other.drawn;
        for (seed, times) in &other.casts {
            *self.casts.entry(seed).or_default() += times;
        }
        for (attack, blows) in &other.blows {
            let mine = self.blows.entry(attack.clone()).or_default();
            mine.begun += blows.begun;
            mine.hit += blows.hit;
            mine.killed += blows.killed;
            mine.hardest = mine.hardest.max(blows.hardest);
        }
    }

    pub fn win(&self) -> f32 {
        100.0 * self.won as f32 / self.fights.max(1) as f32
    }

    pub fn time(&self) -> f32 {
        self.seconds / self.won.max(1) as f32
    }

    pub fn each(&self, sum: f32) -> f32 {
        sum / self.fights.max(1) as f32
    }
}

type FoeParts = (Entity, &'static Foe, &'static Body, &'static Fighter, &'static Vitals, Has<Cast>);
type HeroParts = (&'static Body, &'static Fighter, &'static Vitals, &'static Flasks, &'static Arms);

/// The cursors and queries one fight reads the world with.
pub(crate) struct Eyes {
    hero: Entity,
    foes: QueryState<FoeParts>,
    heroes: QueryState<HeroParts>,
    shots: QueryState<(Entity, &'static Shot)>,
    blasts: QueryState<&'static Blast, Without<Upheaved>>,
    ground: QueryState<(Entity, &'static Blast), With<Upheaved>>,
    roots: QueryState<&'static Roots>,
    tides: QueryState<&'static Tide>,
    spokes: QueryState<&'static Spoke>,
    vents: QueryState<&'static Vent>,
    clouds: QueryState<&'static Cloud>,
    strokes: QueryState<(Entity, &'static Stroke)>,
    hexes: QueryState<(Entity, &'static Hex)>,
}

impl Eyes {
    pub(crate) fn new(world: &mut bevy_ecs::world::World, hero: Entity) -> Self {
        Self { hero, foes: world.query(), heroes: world.query(), shots: world.query(), blasts: world.query_filtered(), ground: world.query_filtered(), roots: world.query(), tides: world.query(), spokes: world.query(), vents: world.query(), clouds: world.query(), strokes: world.query(), hexes: world.query() }
    }

    /// What a person would see on the screen at this moment.
    pub(crate) fn look(&mut self, world: &bevy_ecs::world::World) -> Sight {
        let (body, fighter, vitals, flasks, arms) = self.heroes.get(world, self.hero).expect("the hero stays");
        let me = Me {
            at: body.at,
            weapon: arms.weapon(),
            health: vitals.health,
            health_most: vitals.health_most,
            stamina: vitals.stamina,
            sap: vitals.sap,
            swing: fighter.swing,
            since: fighter.since,
            rolling: body.roll > 0.0,
            can_roll: body.can_roll(),
            flasks: flasks.left(),
            drinking: flasks.drinking.is_some(),
            spells: world.get::<tree::Skills>(self.hero).map_or([None; 3], |skills| skills.keys),
            skills: world.get::<tree::Skills>(self.hero).map_or(0, |skills| skills.taken),
            winded: world.get::<Under>(self.hero).is_some_and(|under| under.0.has(Law::Still)),
        };
        let mut foes: Vec<Seen> = self
            .foes
            .iter(world)
            .filter(|(.., vitals, _)| !vitals.is_down())
            .map(|(who, _, body, fighter, vitals, casting)| Seen {
                who,
                at: body.at,
                forward: body.forward(),
                health: vitals.health,
                health_share: vitals.health / vitals.health_most,
                swing: fighter.swing,
                since: fighter.since,
                rate: if fighter.is_angry(vitals) { 1.3 } else { 1.0 } * if fighter.chill > 0.0 { 0.75 } else { 1.0 },
                lands: fighter.lands(body).map(|(at, _)| at),
                down: fighter.balance.down > 0.0,
                frozen: fighter.marks.frozen > 0.0,
                open: fighter.marks.open > 0.0,
                reels: fighter.flinch > 0.0,
                bleeds: fighter.marks.bleeding > 0.0,
                casting,
            })
            .collect();
        foes.sort_by_key(|foe| foe.who);
        let mut dangers = Vec::new();
        for (id, shot) in self.shots.iter(world).filter(|(_, shot)| shot.side == Side::Foes) {
            let crate::arms::Shape::Shot { speed, .. } = shot.attack.blow().shape else { continue };
            dangers.push(Danger::Shot { id, at: shot.at, way: shot.way.xz().normalize_or_zero(), speed });
        }
        dangers.extend(self.blasts.iter(world).filter(|blast| blast.warns()).map(|blast| Danger::Burst { at: blast.at, fuse: blast.fuse }));
        dangers.extend(self.ground.iter(world).map(|(id, blast)| Danger::Ground { id, at: blast.at, fuse: blast.fuse }));
        dangers.extend(self.roots.iter(world).filter(|roots| roots.side == Side::Foes).map(|roots| Danger::Roots { from: roots.from, way: roots.way, reached: roots.reached, length: roots.length }));
        dangers.extend(self.vents.iter(world).filter(|vent| vent.wait < 0.5).map(|vent| Danger::Burst { at: vent.at, fuse: vent.wait + crate::canyon::WARNS }));
        dangers.extend(self.clouds.iter(world).map(|cloud| Danger::Burst { at: cloud.at, fuse: cloud.warns.max(0.0) }));
        dangers.extend(self.tides.iter(world).map(|tide| Danger::Clouds { middle: tide.home, radius: tide.radius() }));
        dangers.extend(self.spokes.iter(world).filter(|spoke| spoke.stands()).map(|spoke| Danger::Wall { home: spoke.home, way: spoke.way(), from: crate::forest::SPOKE.0, to: crate::forest::SPOKE.1 }));
        // The way out of what covers the hero: the closest of eight that is clear.
        let here = me.at.xz();
        let way_out = |covers: &dyn Fn(Vec2) -> bool| {
            [2.0, 4.0, 7.0].into_iter().flat_map(|far| (0..8).map(move |i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * far))
                .find(|step| !covers(here + *step))
                .map_or(Vec2::X, |step| step.normalize())
        };
        for (id, stroke) in self.strokes.iter(world) {
            let covers = |p: Vec2| stroke.covers(p, 0.5);
            if (stroke.warning() || stroke.lands()) && covers(here) {
                let fuse = (stroke.work.times().0 - stroke.age).max(0.0);
                dangers.push(Danger::Stroke { id, fuse, low: stroke.work.low(), out: way_out(&covers) });
            }
        }
        for (id, hex) in self.hexes.iter(world) {
            let covers = |p: Vec2| hex.off(p) < hex.radius() + 0.5;
            if covers(here) {
                dangers.push(Danger::Stroke { id, fuse: (hex.warns - hex.age).max(0.0), low: false, out: way_out(&covers) });
            }
        }
        Sight { me, foes, dangers }
    }
}

/// A foe winding up this close leaves no time to help anyone.
const THREATENS: f32 = 6.0;

/// One thread's share of the land: laying it out takes longer than a fight.
pub struct Bench {
    pub heroes: u8,
    /// Laws of the land the fight is in.
    pub laws: Laws,
    world: Option<World>,
    /// Every second of the fight goes here, when somebody wants to read it.
    pub log: Option<Vec<String>>,
}

impl Default for Bench {
    fn default() -> Self {
        let mut world = World::new(SEED);
        world.home_mut().lairs.clear();
        Self { heroes: 1, laws: Laws::default(), world: Some(world), log: None }
    }
}

/// What a fight is made of.
#[derive(Clone, Debug)]
pub struct Setup<'a> {
    pub scene: &'a Scene,
    pub far: u32,
    pub kit: &'a Kit,
    pub skill: Skill,
    pub seed: u32,
    pub carry: Option<Carry>,
}

impl Bench {
    pub fn fight(&mut self, setup: &Setup) -> Tally {
        let mut app = App::new();
        let world = self.world.take().expect("given back after each fight");
        let spawn = world.home().spawn;
        let ground = |x: f32, z: f32| world.floor(x, z, spawn.y + 1.0);
        let count = setup.scene.foes.len();
        let places: Vec<Vec3> = (0..count)
            .map(|i| {
                let x = (i as f32 - (count - 1) as f32 / 2.0) * BESIDE + spawn.x;
                let z = spawn.z - AWAY - if setup.scene.guardian() { 1.0 } else { (i % 2) as f32 * 1.5 };
                Vec3::new(x, ground(x, z), z)
            })
            .collect();
        app.insert_resource(Place(world)).insert_resource(Quiet).add_plugins((TimePlugin, SimPlugin));
        app.insert_resource(Decreed(self.laws));
        app.add_systems(FixedUpdate, message_update_system.before(SimSystems));
        // One thread for each fight: many fights go on beside each other.
        app.edit_schedule(FixedUpdate, |schedule| {
            schedule.set_executor(SingleThreadedExecutor::new());
        });

        // The Gardener lives in the last garden, which opens once enough was planted, and comes by
        // itself to whoever walks in.
        let keeper = setup.scene.foes.first().is_some_and(|who| who.kind() == Dweller::Gardener);
        let spawn = if keeper {
            let mut regions = app.world_mut().resource_mut::<Regions>();
            for (i, seed) in [Seed::Frost, Seed::Ember, Seed::Gale, Seed::Frost, Seed::Ember].into_iter().enumerate() {
                regions.plant(sylva_worldgen::RegionId::new(i as i32 + 1, 0), seed);
            }
            let place = app.world().resource::<Place>();
            ground_at(&place.0.terrain, place.0.terrain.last().at(ARENA_AT + 9.0, 0.0))
        } else {
            spawn
        };
        let kit = setup.kit;
        let mut arms = Arms::new(kit.weapon);
        (arms.gear.power, arms.gear.slots, arms.gear.knack) = (kit.power, kit.slots, kit.knack);
        for seed in &kit.seeds {
            arms.found.toggle(*seed);
            arms.plant(*seed);
        }
        let mut vitals = Vitals::hero(spawn);
        (vitals.health, vitals.health_most) = (kit.health, kit.health);
        let mut flasks = Flasks::default();
        if let Some(carry) = setup.carry {
            (vitals.health, vitals.sap, flasks.used) = (carry.health.min(kit.health), carry.sap, carry.used);
        }
        let mut friends = Vec::new();
        for i in 1..self.heroes {
            let at = spawn + Vec3::X * [0.0, 1.6, -1.6, 3.2][i as usize];
            let id = app.world_mut().spawn((Hero(i), arms.clone(), Body::new(at), Fighter::new(Side::Heroes), vitals, flasks)).id();
            friends.push((id, Player::new(setup.skill, setup.seed.wrapping_add(7919 * i as u32)), Eyes::new(app.world_mut(), id), Intent::default()));
        }
        let hero = app.world_mut().spawn((Hero(0), arms, Body::new(spawn), Fighter::new(Side::Heroes), vitals, flasks)).id();

        let dice = setup.seed.wrapping_mul(2246822519) ^ 0x9e37;
        let spawned = if keeper { &[] } else { &setup.scene.foes[..] };
        for (i, (who, at)) in spawned.iter().zip(&places).enumerate() {
            let world = app.world_mut();
            let kind = who.kind();
            let id = world.spawn(foe(kind, *at, dice.wrapping_add(i as u32 * 7919))).id();
            strengthen(&mut world.commands().entity(id), kind, *at, setup.far);
            world.flush();
            let mut foe = world.entity_mut(id);
            foe.get_mut::<Brain>().expect("they all think").mood = Mood::Hunt;
            foe.get_mut::<Body>().expect("they all stand").yaw = std::f32::consts::PI;
            match who {
                Who::Plain(_) => {}
                Who::Elite(_) => drop(foe.insert(Elite::of(kind).expect("an elite of this kind"))),
                Who::Role(_, role) => drop(foe.insert(*role)),
                Who::Keeper => drop(foe.insert((Elite::of(kind).unwrap_or(Elite::with(Rule::Plain)), places::Keeper { region: sylva_worldgen::RegionId::X }))),
                Who::Wanted(_, odd) => {
                    let (rule, role) = reasons::rule(*odd);
                    foe.insert((Elite::with(rule), reasons::Quarry { region: sylva_worldgen::RegionId::X, odd: *odd }));
                    if let Some(role) = role {
                        foe.insert(role);
                    }
                }
            }
            if count > 1 {
                foe.insert(Band(1));
            }
        }

        // Two guardians: the second has less health, as in the world (`laws.rs`).
        if self.laws.has(Law::Twins) && setup.scene.guardian() && !keeper {
            let kind = setup.scene.foes[0].kind();
            let at = places[0] + Vec3::X * 6.0;
            let world = app.world_mut();
            let id = world.spawn(foe(kind, at, dice.wrapping_add(99))).id();
            strengthen(&mut world.commands().entity(id), kind, at, setup.far);
            world.flush();
            let mut twin = world.entity_mut(id);
            twin.get_mut::<Brain>().expect("they all think").mood = Mood::Hunt;
            let mut vitals = twin.get_mut::<Vitals>().expect("they all live");
            (vitals.health_most, vitals.health) = (vitals.health_most * 0.4, vitals.health_most * 0.4);
        }
        if !kit.taken.is_empty() || !kit.keys.is_empty() {
            // Points to spare: what is taken is what counts, the rules check the rows.
            let mut skills = tree::Skills { away: [99; 5], offered: u8::MAX, taken: kit.taken.iter().fold(0, |all, skill| all | skill.bit()), ..Default::default() };
            for (key, spell) in skills.keys.iter_mut().zip(&kit.keys) {
                *key = Some(*spell);
            }
            for id in friends.iter().map(|(id, ..)| *id).chain([hero]) {
                app.world_mut().entity_mut(id).insert(skills);
            }
        }

        let tally = self.play(&mut app, hero, setup, &mut friends);
        self.world = app.world_mut().remove_resource::<Place>().map(|place| place.0);
        tally
    }

    fn play(&mut self, app: &mut App, hero: Entity, setup: &Setup, friends: &mut [(Entity, Player, Eyes, Intent)]) -> Tally {
        let mut tally = Tally { fights: 1, ..Tally::default() };
        let mut player = Player::new(setup.skill, setup.seed);
        let mut eyes = Eyes::new(app.world_mut(), hero);
        let mut struck = MessageCursor::<Struck>::default();
        let mut reacted = MessageCursor::<Reacted>::default();
        let mut dodged = MessageCursor::<Dodged>::default();
        let mut returned = MessageCursor::<Returned>::default();
        let mut spelled = MessageCursor::<Spelled>::default();
        let mut guarded = MessageCursor::<Guarded>::default();
        // Each foe as it was a tick ago: its health, its swing and whether it was down.
        let mut known: HashMap<Entity, (f32, Option<Attack>, f32, bool)> = HashMap::new();
        let flasks_before = setup.carry.map_or(0, |carry| carry.used);
        let limit = if setup.scene.guardian() { GIVES_UP_GUARDIAN } else { GIVES_UP };
        tick(app);

        let mut time = 0.0;
        let mut won = false;
        let mut intent = Intent::default();
        let mut sight = eyes.look(app.world());
        while time < limit {
            let frozen = app.world().get::<Body>(hero).is_some_and(|body| body.freeze > 0.0);
            let before = intent;
            player.play(&sight, &mut intent);
            // A press made while a hit holds the hero still is not lost.
            if frozen {
                intent.attack |= before.attack;
                intent.heavy |= before.heavy;
                intent.roll |= before.roll;
                intent.cast = intent.cast.or(before.cast);
            }
            if let Some(log) = &mut self.log
                && ((time * 60.0) as u32).is_multiple_of(15)
            {
                let foes: Vec<String> = sight.foes.iter().map(|foe| format!("{:.0}hp {:.1}m {}", foe.health, foe.at.xz().distance(sight.me.at.xz()), foe.swing.map_or(String::new(), |a| format!("{a:?} {:.2}", foe.since)))).collect();
                log.push(format!("{time:6.2}  me {:.0}hp {:.0}st {:.0}sap {} | {}", sight.me.health, sight.me.stamina, sight.me.sap, sight.me.swing.map_or(String::new(), |a| format!("{a:?}")), foes.join(" | ")));
            }
            if !friends.is_empty() {
                let others: Vec<Entity> = friends.iter().map(|(id, ..)| *id).collect();
                help_up(app.world(), hero, &others, &sight, &mut intent);
            }
            *app.world_mut().get_mut::<Intent>(hero).expect("the hero stays") = intent;
            let party: Vec<Entity> = [hero].into_iter().chain(friends.iter().map(|(id, ..)| *id)).collect();
            for (id, bot, eyes, keys) in friends.iter_mut() {
                let sight = eyes.look(app.world());
                if sight.me.health > 0.0 {
                    let before = *keys;
                    bot.play(&sight, keys);
                    if app.world().get::<Body>(*id).is_some_and(|body| body.freeze > 0.0) {
                        keys.attack |= before.attack;
                        keys.heavy |= before.heavy;
                        keys.roll |= before.roll;
                        keys.cast = keys.cast.or(before.cast);
                    }
                    help_up(app.world(), *id, &party, &sight, keys);
                    *app.world_mut().get_mut::<Intent>(*id).unwrap() = *keys;
                }
            }
            tick(app);
            time += TICK;

            let world = app.world();
            let after = eyes.look(world);
            let health_most = after.me.health_most;
            let hurt = (sight.me.health - after.me.health).max(0.0);
            tally.lost += hurt / health_most;
            let sap = (after.me.sap - sight.me.sap).max(0.0);
            tally.drawn += sap;
            // What should have come in, against what did.
            let mut due = 0.0;
            let mut touched = 0;

            let hits: Vec<Struck> = struck.read(world.resource::<Messages<Struck>>()).copied().collect();
            let reactions: Vec<Reacted> = reacted.read(world.resource::<Messages<Reacted>>()).copied().collect();
            for hit in &hits {
                if hit.victim == hero {
                    let attack = format!("{:?}", hit.attack);
                    let blows = tally.blows.entry(attack.clone()).or_default();
                    blows.hit += 1;
                    blows.hardest = blows.hardest.max(hurt / health_most);
                    blows.killed += hit.deadly as u32;
                    if let Some(log) = &mut self.log {
                        log.push(format!("{time:6.2}  HIT by {attack} for {hurt:.0}"));
                    }
                } else if hit.by == hero && touched < 2 {
                    due += drawn_by(hit.attack);
                    touched += 1;
                }
            }
            for told in dodged.read(world.resource::<Messages<Dodged>>()) {
                tally.dodges += 1.0;
                due += crate::spell::DODGE_SAP;
                if let Some(log) = &mut self.log {
                    log.push(format!("{time:6.2}  perfect dodge of {:?}", known.get(&told.whom).and_then(|k| k.1)));
                }
            }
            due += returned.read(world.resource::<Messages<Returned>>()).count() as f32 * crate::spell::RETURN_SAP;
            due += reactions.len() as f32 * crate::spell::REACTION_SAP;
            tally.wasted += (due - sap).max(0.0);
            for told in guarded.read(world.resource::<Messages<Guarded>>()) {
                if let Some(log) = &mut self.log {
                    log.push(format!("{time:6.2}  {:?} of {:?}", told.how, told.attack));
                }
            }
            for told in spelled.read(world.resource::<Messages<Spelled>>()) {
                let seed = Seed::ALL.into_iter().find(|seed| *seed == told.seed).map_or("?", |seed| match seed {
                    Seed::Frost => "frost",
                    Seed::Thorn => "thorn",
                    Seed::Bloom => "bloom",
                    Seed::Ember => "ember",
                    Seed::Gale => "gale",
                });
                *tally.casts.entry(seed).or_default() += 1;
                if let Some(log) = &mut self.log {
                    log.push(format!("{time:6.2}  casts {seed}"));
                }
            }

            let mut standing = 0;
            for (who, _, _, fighter, vitals, _) in eyes.foes.iter(world) {
                standing += !vitals.is_down() as u32;
                let was = known.get(&who).copied();
                if let Some(attack) = fighter.swing
                    && was.is_none_or(|(_, swing, since, _)| swing != Some(attack) || fighter.since < since)
                {
                    tally.blows.entry(format!("{attack:?}")).or_default().begun += 1;
                }
                let health = vitals.health.max(0.0);
                let down = fighter.balance.down > 0.0;
                if let Some((before, _, _, fallen)) = was {
                    tally.breaks += (down && !fallen) as u32 as f32;
                    let damage = (before.max(0.0) - health).max(0.0);
                    let blow = hits.iter().find(|hit| hit.victim == who);
                    let share = if reactions.iter().any(|told| told.victim == Some(who)) {
                        3
                    } else {
                        match blow.map(|hit| hit.attack) {
                            Some(Attack::Roots | Attack::Dash | Attack::Riposte | Attack::Bash) => 1,
                            Some(Attack::Spell) => 2,
                            Some(Attack::Blast) if after.me.spells.contains(&Some(tree::Spell::Ember)) => 2,
                            Some(_) => 0,
                            None => 4,
                        }
                    };
                    tally.dealt[share] += damage;
                }
                known.insert(who, (health, fighter.swing, fighter.since, down));
            }
            let fell = after.me.health <= 0.0 && friends.iter().all(|(id, ..)| world.get::<Vitals>(*id).unwrap().is_down());
            sight = after;
            // The Gardener leaves a garden with nobody left in it: only its fall is a victory.
            let keeper = setup.scene.foes.first().is_some_and(|who| who.kind() == Dweller::Gardener);
            if keeper {
                if known.values().any(|(health, ..)| *health <= 0.0) {
                    won = true;
                    break;
                }
                if !known.is_empty() && eyes.foes.iter(world).next().is_none() {
                    break;
                }
            } else if standing == 0 && !known.is_empty() {
                won = true;
                break;
            }
            if fell {
                break;
            }
        }
        let end = eyes.look(app.world());
        let used = app.world().get::<Flasks>(hero).map_or(0, |flasks| flasks.used);
        tally.flasks = used.saturating_sub(flasks_before) as f32;
        tally.won = won as u32;
        tally.slow = (!won && end.me.health > 0.0) as u32;
        tally.seconds = if won { time } else { 0.0 };
        tally.end = Some(Carry { health: end.me.health.max(0.0), used, sap: end.me.sap });
        tally
    }
}

/// Whoever stands closest to a friend on the ground goes to help, between two blows.
pub(crate) fn help_up(world: &bevy_ecs::world::World, me: Entity, party: &[Entity], sight: &Sight, keys: &mut Intent) {
    let at = |who: Entity| world.get::<Body>(who).map_or(Vec3::MAX, |body| body.at);
    let down = |who: Entity| world.get::<Vitals>(who).is_none_or(Vitals::is_down);
    let threatened = sight.foes.iter().any(|foe| foe.swing.is_some() && foe.at.distance(sight.me.at) < THREATENS);
    if down(me) || threatened || keys.roll || keys.jump || keys.drink || sight.me.drinking {
        return;
    }
    for &friend in party.iter().filter(|who| **who != me && down(**who)) {
        let gap = at(friend) - at(me);
        let closer = |other: &Entity| *other != me && !down(*other) && at(*other).distance(at(friend)) < gap.length();
        if party.iter().any(closer) {
            continue;
        }
        (keys.attack, keys.heavy, keys.cast) = (false, false, None);
        keys.run = false;
        if gap.length() > crate::risk::HELP_REACH * 0.8 {
            keys.walk = gap.xz().normalize_or_zero();
        } else {
            keys.walk = Vec2::ZERO;
            keys.reach_out = true;
        }
        return;
    }
}

/// One tick of the rules and nothing else, much faster than a whole frame of the app.
pub(crate) fn tick(app: &mut App) {
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let world = app.world_mut();
    let mut fixed = world.resource_mut::<Time<Fixed>>();
    fixed.advance_by(step);
    let now = fixed.as_generic();
    *world.resource_mut::<Time>() = now;
    world.run_schedule(FixedUpdate);
    #[cfg(test)]
    crate::fingerprint::take(world);
}

/// Many fights of the same kind.
#[derive(Clone, Debug)]
pub struct Cell {
    pub scene: Scene,
    pub far: u32,
    /// Taken in turns, one fight each.
    pub kits: Vec<Kit>,
    pub skill: Skill,
}

impl Cell {
    pub fn run(&self, bench: &mut Bench, fights: u32) -> Tally {
        let mut sum = Tally::default();
        for i in 0..fights {
            let kit = &self.kits[i as usize % self.kits.len()];
            sum.add(&bench.fight(&Setup { scene: &self.scene, far: self.far, kit, skill: self.skill, seed: i * 613 + 11, carry: None }));
        }
        sum
    }
}

/// Runs every cell, each on a thread's own land.
pub fn measure(cells: &[Cell], fights: u32, threads: usize) -> Vec<Tally> {
    together(cells, fights, threads, 1)
}

pub fn together(cells: &[Cell], fights: u32, threads: usize, heroes: u8) -> Vec<Tally> {
    ruled(cells, fights, threads, heroes, Laws::default())
}

/// The same, where these laws hold.
pub fn ruled(cells: &[Cell], fights: u32, threads: usize, heroes: u8, laws: Laws) -> Vec<Tally> {
    let next = AtomicUsize::new(0);
    let done: Vec<Mutex<Tally>> = cells.iter().map(|_| Mutex::default()).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut bench = Bench::default();
                bench.heroes = heroes.clamp(1, 4);
                bench.laws = laws;
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(cell) = cells.get(i) else { break };
                    *done[i].lock().expect("nobody panics") = cell.run(&mut bench, fights);
                }
            });
        }
    });
    done.into_iter().map(|tally| tally.into_inner().expect("nobody panics")).collect()
}

/// Metres walked in a second, between two places.
const WALKS: f32 = 6.0;
/// Seconds to fall and come back.
const RETURNS: f32 = 5.0;
pub const HOUR: f32 = 3600.0;

/// One stop of the first hour: somewhere to walk to, and who waits there.
struct Stop {
    name: String,
    at: Vec2,
    foes: Vec<Who>,
    /// The chest there, by its place among those of the site.
    chest: Option<usize>,
}

/// How one first hour went.
#[derive(Clone, Default, Debug)]
pub struct Hour {
    pub deaths: u32,
    /// Who the hero fell to.
    pub to: Vec<String>,
    pub minutes: f32,
    pub elder: bool,
}

/// The likely way through the first region: the road, the glade, its bands and camps, the elder.
fn route(world: &World) -> Vec<Stop> {
    let site = world.home();
    let lots = lots(SEED, site);
    let flat = |at: Vec3| at.xz();
    let who = |which: usize| {
        let (kind, _) = site.lairs[which];
        match (lots[which].elite, lots[which].role) {
            (true, _) if Elite::of(kind).is_some() => Who::Elite(kind),
            (_, Some(role)) => Who::Role(kind, role),
            _ => Who::Plain(kind),
        }
    };
    let stop = |name: &str, of: &[usize], chest: Option<usize>| {
        let at = of.iter().map(|which| flat(site.lairs[*which].1)).chain(chest.filter(|_| of.is_empty()).map(|chest| flat(site.chests[chest].0))).sum::<Vec2>() / of.len().max(1) as f32;
        Stop { name: name.into(), at, foes: of.iter().map(|which| who(*which)).collect(), chest }
    };
    // The road of a new hero first, then the glade around the tree (the order of `Site::home`).
    let mut way = vec![
        stop("lone hollow", &[7], None),
        stop("chest", &[], Some(0)),
        stop("boulder", &[8], None),
        stop("thistle", &[9], None),
        stop("pair", &[10, 11], None),
        stop("lone boulder", &[0], None),
        stop("west pack", &[1, 2], Some(1)),
        stop("east pack", &[3, 4], Some(2)),
        stop("stalker", &[6], None),
    ];
    let mut wild: Vec<Stop> = site.bands.iter().map(|band| stop("band", &band.clone().collect::<Vec<_>>(), None)).collect();
    wild.extend(site.finds.iter().filter(|find| !find.lairs.is_empty()).map(|find| stop("camp", &find.lairs.clone().collect::<Vec<_>>(), None)));
    wild.retain(|stop| !stop.foes.is_empty());
    let mut here = way.last().map_or(Vec2::ZERO, |stop| stop.at);
    while !wild.is_empty() {
        let closest = (0..wild.len()).min_by(|a, b| wild[*a].at.distance(here).total_cmp(&wild[*b].at.distance(here))).expect("not empty");
        here = wild[closest].at;
        way.push(wild.swap_remove(closest));
    }
    way.push(stop("elder", &[5], None));
    way
}

/// From nothing, until the elder falls or an hour is over.
pub fn first_hour(bench: &mut Bench, skill: Skill, seed: u32) -> Hour {
    let whole = World::new(SEED);
    let way = route(&whole);
    let (start, spawn) = (whole.home().start.xz(), whole.home().spawn.xz());
    let rest = whole.home().rest.xz();
    let mut dice = seed.wrapping_mul(747796405) | 1;
    let mut throw = move || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 8) as f32 / (1 << 24) as f32
    };
    let mut kit = Kit::start(Weapon::Staff);
    let mut carry = Carry { health: kit.health, used: 0, sap: 0.0 };
    let mut hour = Hour::default();
    let mut time = 0.0;
    let mut here = start;
    let tree = way.iter().position(|stop| stop.name == "lone boulder").unwrap_or(0);
    // A new player walks on with little left, the others go back to rest sooner.
    let rests = match skill {
        Skill::New => 0.4,
        Skill::Usual => 0.6,
        Skill::Good => 0.65,
    };
    let mut i = 0;
    while i < way.len() && time < HOUR {
        let stop = &way[i];
        let boss = stop.foes.iter().any(|who| who.kind().guards());
        let flasks = 3 - carry.used.min(3);
        // There is nowhere to rest before the tree is reached, but the spring just before it.
        if i >= tree && carry.health < kit.health && (carry.health < kit.health * rests && flasks == 0 || boss && (carry.used > 1 || carry.health < kit.health * 0.8)) {
            time += (here.distance(rest) / WALKS).max(1.0) + 3.0;
            here = rest;
            (carry.health, carry.used) = (kit.health, 0);
        }
        time += here.distance(stop.at) / WALKS;
        here = stop.at;
        if !stop.foes.is_empty() {
            // A flask between two fights, as anyone would.
            while carry.health < kit.health * 0.6 && carry.used < 3 {
                carry.health = (carry.health + kit.health * FLASK_HEALS).min(kit.health);
                carry.used += 1;
                time += 1.0;
            }
            let scene = Scene::new(stop.name.clone(), &stop.foes);
            let tally = bench.fight(&Setup { scene: &scene, far: 0, kit: &kit, skill, seed: seed * 977 + i as u32 * 31 + hour.deaths * 7 + 1, carry: Some(carry) });
            let end = tally.end.expect("every fight ends");
            time += if tally.won > 0 { tally.seconds } else if tally.slow > 0 { GIVES_UP } else { 30.0 };
            if tally.won == 0 {
                hour.deaths += 1;
                let last = tally.blows.iter().find(|(_, blows)| blows.killed > 0).map_or("time".into(), |(attack, _)| attack.clone());
                hour.to.push(format!("{} ({last})", stop.name));
                // Back from the heart-tree, whole, and whoever was there has mended.
                time += RETURNS;
                here = if i < tree { start } else { spawn };
                (carry.health, carry.used, carry.sap) = (kit.health, 0, 0.0);
                continue;
            }
            carry = end;
        }
        if let Some(chest) = stop.chest {
            kit.seeds.extend(first_seeds(SEED).get(chest).copied());
            // The first one holds a fine weapon, the others a rare one half of the time. What is
            // stronger is taken whatever its kind.
            let rare = chest > 0 && throw() < 0.5;
            let kind = Weapon::HELD[((throw() * 3.0) as usize).min(2)];
            let (power, slots) = if rare { (15 + (throw() * 6.0) as u32, 3) } else { (11 + (throw() * 5.0) as u32, 1 + (throw() * 2.0) as usize) };
            if power > kit.power {
                (kit.weapon, kit.power, kit.slots) = (kind, power, slots);
            }
        }
        hour.elder |= boss;
        i += 1;
    }
    hour.minutes = time / 60.0;
    hour
}

/// Many first hours, on several threads.
pub fn first_hours(skill: Skill, many: u32, threads: usize) -> Vec<Hour> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![Hour::default(); many as usize]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut bench = Bench::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= many as usize {
                        break;
                    }
                    let hour = first_hour(&mut bench, skill, i as u32 + 1);
                    done.lock().expect("nobody panics")[i] = hour;
                }
            });
        }
    });
    done.into_inner().expect("nobody panics")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The targets of `docs/balance.md`, with wide margins: only a change that breaks difficulty
    /// should be caught here.
    #[test]
    fn difficulty_holds() {
        use Dweller::*;
        let kits = |f: fn(Weapon) -> Kit| Weapon::HELD.map(f).to_vec();
        let cell = |scene: Scene, skill, kits: Vec<Kit>| Cell { scene, far: 0, kits, skill };
        let pack = groups().remove(2);
        let cells = [
            cell(alone(Hollow), Skill::Usual, kits(Kit::start)),
            cell(pack, Skill::Usual, kits(Kit::start)),
            cell(alone(Stalker), Skill::New, kits(Kit::start)),
            cell(alone(Stalker), Skill::Good, kits(Kit::start)),
            cell(alone(Elder), Skill::Good, kits(Kit::glade)),
            cell(alone(Elder), Skill::New, kits(Kit::glade)),
        ];
        let t = measure(&cells, 6, 4);
        let [hollow, pack, stalker_new, stalker_good, elder_good, elder_new] = &t[..] else { unreachable!() };
        assert!(hollow.win() == 100.0 && (3.0..16.0).contains(&hollow.time()) && hollow.each(hollow.lost) < 0.3, "a hollow: {hollow:?}");
        assert!(pack.win() >= 66.0, "three at once: {pack:?}");
        assert!(stalker_new.win() <= 70.0, "a stalker is too easy: {stalker_new:?}");
        assert!(stalker_good.win() >= 50.0, "a stalker is too hard: {stalker_good:?}");
        assert!(elder_good.win() >= 66.0 && (30.0..100.0).contains(&elder_good.time()), "the elder, played well: {elder_good:?}");
        assert!(elder_new.each(elder_new.lost) > 0.5, "the elder is harmless: {elder_new:?}");
        for tally in &t {
            assert!(tally.blows.values().all(|blows| blows.hardest <= 0.41), "one blow takes too much: {:?}", tally.blows);
        }
    }

    /// The bench lets a fallen hero rise: what rises them is measured with the rest.
    #[test]
    fn a_hero_who_rises_fights_on() {
        let falls = |last| {
            let mut kit = Kit { seeds: Vec::new(), ..Kit::at(1, Weapon::Staff, false) }.grown(&[(Seed::Bloom, 23)], last);
            kit.health = 45.0;
            let tally = Bench::default().fight(&Setup { scene: &alone(Dweller::Mantis), far: 1, kit: &kit, skill: Skill::New, seed: 11, carry: None });
            tally.blows.values().map(|blows| blows.killed).sum::<u32>()
        };
        // Second spring is the first of the last powers.
        let (without, with) = (falls(1), falls(0));
        assert!(without == 1 && with > 1, "{without} then {with}");
    }
}
