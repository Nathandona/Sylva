use super::*;
use crate::skills::Spell;
use crate::{
    SimPlugin,
    arms::{Arms, Weapon},
    fight::Side,
    testing::{run, wish},
};
use bevy_app::App;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use std::{sync::Arc, time::Duration};
use sylva_worldgen::{Character, Terrain, World, world::HEADROOM};

/// A temple for each way the seed can build one: turned by quarters, and mirrored or not.
fn plans() -> Vec<(i32, RegionId, Arc<Great>)> {
    let mut seen = HashSet::new();
    let mut plans = Vec::new();
    for seed in 0..200 {
        let terrain = Terrain { seed };
        let Some(id) = terrain.first_of(Character::Lakes) else { continue };
        let Some(great) = terrain.great(id) else { continue };
        let turn = (great.yaw / std::f32::consts::FRAC_PI_2).round() as i32;
        if seen.insert((turn.rem_euclid(4), great.halls[1].cells[0].x > 0.0)) {
            plans.push((seed, id, great));
        }
        if seen.len() == 8 {
            break;
        }
    }
    assert_eq!(plans.len(), 8, "a temple turned each way and its mirror");
    plans
}

// A search over all the states of a hall: the level, the square of the pad, and where one stands.

const FINE: f32 = 0.5;
/// What one walks up, and what a jump adds to it, and how far a running jump carries.
const STEP: f32 = 0.55;
const LEAP: (f32, f32) = (1.35, 5.0);

/// A place to stand: a point of a fine grid in the frame of the temple, a height over its bed, and
/// whether it is the pad.
#[derive(Clone, Copy)]
struct Node {
    at: (i32, i32),
    y: f32,
    pad: bool,
}

fn point((x, z): (i32, i32)) -> Vec2 {
    Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * FINE
}

/// The floors of one state, in clusters one can go about in.
struct Floors {
    nodes: Vec<Node>,
    by_point: HashMap<(i32, i32), Vec<usize>>,
    /// Where each node can go.
    ways: Vec<Vec<usize>>,
}

/// Whether something solid lies between two heights over a point.
fn solid(great: &Great, q: Vec2, from: f32, to: f32) -> bool {
    let p = great.world(q);
    great.columns(p.x, p.y).any(|(bottom, top)| bottom - great.at.y < to && top - great.at.y > from)
}

fn floors(great: &Great, hall: &Hall, (high, pad): State, leaps: bool) -> Floors {
    let level = level_of(high);
    let middle = hall.cells[pad as usize];
    let mut nodes = Vec::new();
    for x in -12..12 {
        for z in -31..25 {
            let q = point((x, z));
            // This hall alone, from the floor one comes in on to the one to be reached.
            if q.y < hall.min.y - 0.6 || q.y > hall.max.y.max(hall.goal.1.y) {
                continue;
            }
            let p = great.world(q);
            let wet = q.cmpgt(hall.min).all() && q.cmplt(hall.max).all();
            let mut heights: Vec<(f32, bool)> = great.columns(p.x, p.y).map(|(_, top)| (top - great.at.y, false)).collect();
            if wet && (q - middle).abs().max_element() < CELL / 2.0 {
                heights.push((level + PAD, true));
            }
            for (y, on_pad) in heights {
                // Wall tops are left out: nothing here climbs.
                let dry = !wet || y > level - DEEP;
                if dry && y <= UPPER + 0.6 && !solid(great, q, y + 0.05, y + HEADROOM - 0.2) {
                    nodes.push(Node { at: (x, z), y, pad: on_pad });
                }
            }
        }
    }
    let mut by_point: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        by_point.entry(node.at).or_default().push(i);
    }
    let reach = if leaps { (LEAP.1 / FINE) as i32 } else { 1 };
    let ways = nodes
        .iter()
        .map(|from| {
            let mut ways = Vec::new();
            for dx in -reach..=reach {
                for dz in -reach..=reach {
                    let next = dx.abs() + dz.abs() == 1;
                    if !leaps && !next || Vec2::new(dx as f32, dz as f32).length() * FINE > LEAP.1 {
                        continue;
                    }
                    for &j in by_point.get(&(from.at.0 + dx, from.at.1 + dz)).into_iter().flatten() {
                        let to = nodes[j];
                        let rise = to.y - from.y;
                        if rise > if leaps { LEAP.0 } else { STEP } {
                            continue;
                        }
                        // Nothing stands in the way, at the height of the higher end.
                        let over = from.y.max(to.y);
                        let (a, b) = (point(from.at), point(to.at));
                        let steps = (a.distance(b) / 0.25).ceil() as i32;
                        let open = (1..=steps).all(|k| !solid(great, a.lerp(b, k as f32 / steps as f32), over + STEP, over + 1.2));
                        if open {
                            ways.push(j);
                        }
                    }
                }
            }
            ways
        })
        .collect();
    Floors { nodes, by_point, ways }
}

impl Floors {
    /// Everywhere one can walk to from here, as a set that names itself by its smallest node.
    fn about(&self, from: usize) -> Vec<usize> {
        let mut seen = HashSet::from([from]);
        let mut queue = vec![from];
        while let Some(node) = queue.pop() {
            queue.extend(self.ways[node].iter().copied().filter(|&next| seen.insert(next)));
        }
        let mut all: Vec<usize> = seen.into_iter().collect();
        all.sort_unstable();
        all
    }

    fn at(&self, at: (i32, i32), y: f32) -> Option<usize> {
        self.by_point.get(&at)?.iter().copied().find(|&i| (self.nodes[i].y - y).abs() < 0.01)
    }
}

/// Whether someone standing here could turn a wheel of the hall.
fn turns(great: &Great, hall: usize, node: Node) -> bool {
    let p = great.world(point(node.at));
    wheel_in_reach(great, Vec3::new(p.x, great.at.y + node.y, p.y)) == Some(hall)
}

/// Where a blow from here can send the pad.
fn blown(hall: &Hall, (high, pad): State, node: Node) -> Vec<u8> {
    let (q, level) = (point(node.at), level_of(high));
    let wet = q.cmpgt(hall.min).all() && q.cmplt(hall.max).all();
    if !wet || node.y < level - DEEP || node.y > level + PAD + 2.0 {
        return Vec::new();
    }
    let gap = hall.cells[pad as usize] - q;
    let off = (gap.abs() - Vec2::splat(CELL / 2.0)).max(Vec2::ZERO).length();
    [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
        .into_iter()
        .filter(|way| off == 0.0 || off < BLOW_REACH && gap.normalize_or_zero().dot(*way) > 0.5)
        .filter_map(|way| pushed(hall, (high, pad), way))
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
struct Allowed {
    turns: bool,
    pushes: bool,
    leaps: bool,
}

/// Every state that can be reached, what each leads to, and which of them hold the floor to be
/// reached.
fn search(great: &Great, i: usize, start: State, allowed: Allowed) -> (Vec<Vec<usize>>, Vec<bool>) {
    let hall = &great.halls[i];
    let mut built: HashMap<State, Floors> = HashMap::new();
    let mut make = |state: State| {
        built.entry(state).or_insert_with(|| floors(great, hall, state, allowed.leaps));
    };
    make(start);
    // Where one comes in: the floor before the water, at the height of the way in.
    let entry = |floors: &Floors| {
        let before = hall.min.y - 0.25;
        floors.at((0, (before / FINE).floor() as i32), UPPER).expect("a floor to come in on")
    };
    // A state is the water and the pad, and from where one stands: named by all one can get to
    // from there, since a drop is one way.
    let came = entry(&built[&start]);
    let mut states = vec![(start, came)];
    let mut ids = HashMap::from([((start, built[&start].about(came)), 0)]);
    let (mut next, mut goals): (Vec<Vec<usize>>, Vec<bool>) = (Vec::new(), Vec::new());
    let mut done = 0;
    while done < states.len() {
        let (state, root) = states[done];
        done += 1;
        let about = built[&state].about(root);
        let goal = about.iter().any(|&n| {
            let node = built[&state].nodes[n];
            let q = point(node.at);
            (node.y - UPPER).abs() < 0.01 && q.cmpge(hall.goal.0).all() && q.cmple(hall.goal.1).all()
        });
        goals.push(goal);
        let mut moves: Vec<(State, Node)> = Vec::new();
        for &n in &about {
            let node = built[&state].nodes[n];
            if allowed.turns && turns(great, i, node) {
                moves.push(((!state.0, state.1), node));
            }
            if allowed.pushes {
                moves.extend(blown(hall, state, node).into_iter().map(|to| ((state.0, to), node)));
            }
        }
        let mut leads = Vec::new();
        for (to, node) in moves {
            built.entry(to).or_insert_with(|| floors(great, hall, to, allowed.leaps));
            let floors = &built[&to];
            // Who rides goes with the pad. Whoever the water takes is back where they came in.
            let gone = hall.cells[to.1 as usize] - hall.cells[state.1 as usize];
            let landed = if node.pad {
                let at = point(node.at) + gone;
                floors.at(((at.x / FINE).floor() as i32, (at.y / FINE).floor() as i32), level_of(to.0) + PAD)
            } else {
                floors.at(node.at, node.y)
            };
            let landed = landed.unwrap_or_else(|| entry(floors));
            let id = *ids.entry((to, floors.about(landed))).or_insert_with(|| {
                states.push((to, landed));
                states.len() - 1
            });
            if !leads.contains(&id) {
                leads.push(id);
            }
        }
        next.push(leads);
    }
    (next, goals)
}

/// Which states can still get to the floor to be reached.
fn winning(next: &[Vec<usize>], goals: &[bool]) -> Vec<bool> {
    let mut won = goals.to_vec();
    loop {
        let mut more = false;
        for i in 0..won.len() {
            if !won[i] && next[i].iter().any(|&j| won[j]) {
                (won[i], more) = (true, true);
            }
        }
        if !more {
            return won;
        }
    }
}

const WALKING: Allowed = Allowed { turns: true, pushes: true, leaps: false };

/// From every state that walking, turning and pushing can bring about, the floor to be reached is
/// still to be reached, by one hero alone.
#[test]
fn no_hall_can_be_stuck() {
    for (seed, _, great) in plans() {
        for (i, hall) in great.halls.iter().enumerate() {
            let (next, goals) = search(&great, i, (false, hall.start), WALKING);
            let won = winning(&next, &goals);
            assert!(won[0], "seed {seed}, hall {i}: cannot be solved");
            let stuck = won.iter().filter(|won| !**won).count();
            assert_eq!(stuck, 0, "seed {seed}, hall {i}: {stuck} of {} states lead nowhere", won.len());
            assert!(!goals[0], "seed {seed}, hall {i}: solved before anything is done");
        }
    }
}

/// The trap of the second hall: the water raised at once carries to nothing, even to one who leaps,
/// and no amount of turning the wheels alone does.
#[test]
fn raising_the_water_at_once_does_not_solve_the_second_hall() {
    for (seed, _, great) in plans() {
        let start = great.halls[1].start;
        let raised = Allowed { turns: false, pushes: true, leaps: true };
        let (_, goals) = search(&great, 1, (true, start), raised);
        assert!(!goals.contains(&true), "seed {seed}: pushed about in high water, the pad still carries over");
        let only_wheels = Allowed { turns: true, pushes: false, leaps: true };
        let (_, goals) = search(&great, 1, (false, start), only_wheels);
        assert!(!goals.contains(&true), "seed {seed}: the wheels alone solve it");
    }
}

// The same played by the rules that move everybody.

struct Play {
    app: App,
    hero: Entity,
    great: Arc<Great>,
    region: RegionId,
    /// The side the second hall is laid on.
    s: f32,
}

impl Play {
    fn new(seed: i32, region: RegionId, great: Arc<Great>) -> Self {
        let mut world = World::new(seed);
        world.follow(&[great.at.xz(), Terrain { seed }.heart(region)]);
        let mut app = App::new();
        app.insert_resource(Place(world)).add_plugins((TimePlugin, SimPlugin)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        app.insert_resource(crate::places::Quiet);
        let start = great.way[great.way.len() - 1];
        let hero = app.world_mut().spawn((Player(0), Arms::new(Weapon::Staff), Body::new(start), Fighter::new(Side::Heroes), Vitals::hero(start))).id();
        let s = -great.halls[1].cells[0].x.signum();
        run(&mut app, 3);
        Self { app, hero, great, region, s }
    }

    fn at(&self) -> Vec3 {
        self.app.world().get::<Body>(self.hero).unwrap().at
    }

    fn sluice(&mut self) -> Sluice {
        *self.app.world_mut().query::<&Sluice>().single(self.app.world()).unwrap()
    }

    /// Straight from point to point, in the frame of the unmirrored temple.
    fn walk(&mut self, points: &[(f32, f32)]) {
        for &(u, v) in points {
            let to = self.great.world(Vec2::new(self.s * u, v));
            let there = (0..400).any(|_| {
                let gap = to - self.at().xz();
                wish(&mut self.app, self.hero, |intent| (intent.walk, intent.run) = (gap.normalize_or_zero() * (gap.length() * 2.0).min(1.0), false));
                self.app.update();
                gap.length() < 0.25
            });
            wish(&mut self.app, self.hero, |intent| intent.walk = Vec2::ZERO);
            assert!(there, "stopped on the way to {u} {v}, at {} {:?}", self.great.local(self.at().xz()), self.at().y - self.great.at.y);
        }
        run(&mut self.app, 20);
    }

    fn turn(&mut self) {
        wish(&mut self.app, self.hero, |intent| intent.reach_out = true);
        self.app.update();
        // The time the water takes.
        run(&mut self.app, ((HIGH - LOW) / TIDE * 60.0) as usize + 30);
    }

    fn strike(&mut self, u: f32, v: f32) {
        let way = self.great.world(Vec2::new(self.s * u, v)) - self.great.at.xz();
        wish(&mut self.app, self.hero, |intent| intent.face = Some(way));
        run(&mut self.app, 40);
        wish(&mut self.app, self.hero, |intent| intent.attack = true);
        self.app.update();
        wish(&mut self.app, self.hero, |intent| intent.attack = false);
        run(&mut self.app, 150);
    }

    fn height(&self) -> f32 {
        self.at().y - self.great.at.y
    }

    fn done(&self) -> bool {
        self.app.world().resource::<Regions>().conquered.contains(&(self.region.x, self.region.y))
    }
}

#[test]
fn a_hero_alone_solves_it_in_every_plan() {
    for (seed, region, great) in plans() {
        let mut play = Play::new(seed, region, great);
        // The first hall: onto the pad, and up with it.
        play.walk(&[(0.0, -10.2), (0.8, -8.8)]);
        assert!((play.height() - LOW - PAD).abs() < 0.1, "seed {seed}: on the pad, not at {}", play.height());
        play.turn();
        assert!((play.height() - UPPER).abs() < 0.1, "seed {seed}: carried up, not at {}", play.height());
        play.walk(&[(0.0, -5.0), (0.0, -2.5)]);
        // The second: the pad across, through the gate while the water is low, and up.
        play.walk(&[(-3.0, -2.0), (-3.0, -0.75), (-5.4, -0.75), (-5.4, 2.5)]);
        play.strike(1.0, 0.0);
        assert_eq!(play.sluice().pads[1], 1, "seed {seed}");
        play.walk(&[(-5.4, -0.75), (-1.0, -0.75), (2.0, -0.6)]);
        play.strike(0.0, 1.0);
        assert_eq!(play.sluice().pads[1], 3, "seed {seed}: through the gate");
        play.walk(&[(5.3, -0.5), (5.3, 7.5), (2.0, 8.5)]);
        assert!(!play.done());
        play.turn();
        assert!((play.height() - UPPER).abs() < 0.1, "seed {seed}: carried up, not at {}", play.height());
        play.walk(&[(2.0, 11.0)]);
        assert!(play.done(), "seed {seed}: on the balcony");
        let owed = &play.app.world().resource::<Regions>().owed;
        assert_eq!(owed.len(), 1, "one piece for the one who was there");
        play.walk(&[(2.0, 11.5), (0.0, 11.0)]);
        run(&mut play.app, 60);
        assert!(play.app.world().resource::<Regions>().owed.len() <= 1, "once");
    }
}

/// A seat is kept for good in a world: the tenth hero who ever came finds their piece on the
/// balcony all the same.
#[test]
fn the_pieces_lie_on_the_balcony_whatever_the_seats() {
    let (seed, region, great) = plans().remove(0);
    let mut play = Play::new(seed, region, great.clone());
    play.app.world_mut().get_mut::<Player>(play.hero).unwrap().0 = 9;
    *play.app.world_mut().get_mut::<Body>(play.hero).unwrap() = Body::new(great.keep);
    run(&mut play.app, 10);
    let owed = &play.app.world().resource::<Regions>().owed;
    assert_eq!(owed.len(), 1);
    let (_, at) = owed.values().next().unwrap();
    assert!(at.distance(great.keep) < 0.5, "laid at {at}, the balcony is at {}", great.keep);
}

/// Water and pads that are gone are nothing to stand on.
#[test]
fn nothing_of_a_temple_that_is_gone_is_stood_on() {
    let (seed, region, great) = plans().remove(0);
    let mut play = Play::new(seed, region, great);
    let temple = play.app.world_mut().query_filtered::<Entity, With<Sluice>>().single(play.app.world()).unwrap();
    assert!(!play.app.world().resource::<Place>().0.floats().is_empty());
    // Away, so that it does not wake again.
    *play.app.world_mut().get_mut::<Body>(play.hero).unwrap() = Body::new(Vec3::ZERO);
    play.app.world_mut().despawn(temple);
    run(&mut play.app, 3);
    assert!(play.app.world().resource::<Place>().0.floats().is_empty());
}

/// Pushing at a wall and jumping at it for a while: where one ends up.
fn assault(play: &mut Play, from: Vec3, towards: Vec2) -> (f32, bool) {
    *play.app.world_mut().get_mut::<Body>(play.hero).unwrap() = Body::new(from);
    let way = play.great.world(towards) - play.great.world(Vec2::ZERO);
    let (mut highest, mut inside) = (f32::MIN, false);
    for tick in 0..300 {
        play.app.world_mut().get_mut::<Vitals>(play.hero).unwrap().stamina = 100.0;
        wish(&mut play.app, play.hero, |intent| (intent.walk, intent.jump, intent.jump_held) = (way.normalize(), tick % 50 == 20, tick % 50 >= 20));
        play.app.update();
        let body = play.app.world().get::<Body>(play.hero).unwrap();
        let q = play.great.local(body.at.xz());
        if body.grounded {
            highest = highest.max(body.at.y - play.great.at.y);
        }
        inside |= q.x.abs() < 5.9 && q.y > -3.9 && q.y < 12.4;
    }
    wish(&mut play.app, play.hero, |intent| (intent.walk, intent.jump, intent.jump_held) = (Vec2::ZERO, false, false));
    (highest, inside)
}

/// The walls give no hold: from the terraces, from behind and from the walks, nobody climbs over
/// into the second hall or onto the balcony. The outside of a terrace is climbed as any rock is.
#[test]
fn nobody_climbs_round_the_puzzle() {
    for (seed, region, great) in plans() {
        let mut play = Play::new(seed, region, great.clone());
        let at = |u: f32, v: f32, y: f32| {
            let p = great.world(Vec2::new(u, v));
            Vec3::new(p.x, great.at.y + y, p.y)
        };
        let ground = |u: f32, v: f32| {
            let p = great.world(Vec2::new(u, v));
            Terrain { seed }.surface(p.x, p.y) - great.at.y
        };
        for side in [-1.0, 1.0] {
            for v in [-2.25, 2.5, 7.5, 11.0] {
                let (highest, inside) = assault(&mut play, at(side * 9.0, v, UPPER), Vec2::new(-side, 0.0));
                // The crack of the hidden way leads in on one side, at the floor one comes in on.
                let crack = v < 0.0 && side * great.local(great.hidden[1].xz()).x > 0.0;
                assert!(highest < UPPER + 1.4 && (crack || !inside), "seed {seed}: from the terrace {side} {v}: up to {highest}");
            }
        }
        for u in [-4.0, 0.0, 4.0] {
            let (highest, inside) = assault(&mut play, at(u, 15.5, ground(u, 15.5)), Vec2::NEG_Y);
            assert!(highest < UPPER + 1.4 && !inside, "seed {seed}: from behind at {u}: up to {highest}");
        }
        for u in [-5.0, 5.0] {
            for way in [Vec2::X * f32::signum(u), Vec2::Y] {
                let (highest, _) = assault(&mut play, at(u, 8.0, 1.25), way);
                assert!(highest < UPPER - 0.1, "seed {seed}: from the walk {u} towards {way}: up to {highest}");
            }
        }
    }
}

/// Without a hold on any wall, there is still a way out on foot and by jumping from everywhere one
/// can come down in a temple. Deep water gives back to dry stone by itself.
#[test]
fn nobody_is_stuck_for_lack_of_climbing() {
    for (seed, _, great) in plans() {
        let terrain = Terrain { seed };
        let reach = (great.half.max_element() / FINE) as i32 + 6;
        let mut nodes: HashMap<(i32, i32), Vec<f32>> = HashMap::new();
        for x in -reach..reach {
            for z in -reach..reach {
                let q = point((x, z));
                let p = great.world(q);
                let ground = terrain.surface(p.x, p.y) - great.at.y;
                let wet = great.halls.iter().any(|hall| q.cmpgt(hall.min).all() && q.cmplt(hall.max).all());
                let heights = great.columns(p.x, p.y).map(|(_, top)| top - great.at.y).chain([ground]);
                // Under the low water, one is given back.
                let free = heights.filter(|y| !(wet && *y < LOW - DEEP) && !solid(&great, q, y + 0.05, y + HEADROOM - 0.2)).collect();
                nodes.insert((x, z), free);
            }
        }
        // Back from outside: who can leave is whoever a walk backwards from there finds.
        let mut out: HashSet<(i32, i32, usize)> = HashSet::new();
        let mut queue = Vec::new();
        for (&(x, z), heights) in &nodes {
            if !great.covers(great.world(point((x, z))), 1.0) {
                for k in 0..heights.len() {
                    out.insert((x, z, k));
                    queue.push((x, z, k));
                }
            }
        }
        while let Some((x, z, k)) = queue.pop() {
            let y = nodes[&(x, z)][k];
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for (j, &from) in nodes.get(&(x + dx, z + dz)).into_iter().flatten().enumerate() {
                    // Up by a jump at most, down from anywhere.
                    if y - from <= LEAP.0 && out.insert((x + dx, z + dz, j)) {
                        queue.push((x + dx, z + dz, j));
                    }
                }
            }
        }
        for (&(x, z), heights) in &nodes {
            for (k, y) in heights.iter().enumerate() {
                assert!(out.contains(&(x, z, k)), "seed {seed}: no way out from {} at {y}", point((x, z)));
            }
        }
    }
}

/// The round gate is too low to ride under: the pad goes on, its rider is left to the water and
/// found again on dry stone, and nobody ends on top of the wall.
#[test]
fn nobody_is_thrown_over_the_wall_by_riding_through_the_gate() {
    for (seed, region, great) in plans() {
        let mut play = Play::new(seed, region, great.clone());
        // Near the edge of the pad, where the side of the gate comes down to head height.
        let rider = great.world(Vec2::new(play.s * 3.6, 3.5));
        let temple = play.app.world_mut().query_filtered::<Entity, With<Sluice>>().single(play.app.world()).unwrap();
        play.app.world_mut().get_mut::<Sluice>(temple).unwrap().pads[1] = 1;
        run(&mut play.app, 180);
        *play.app.world_mut().get_mut::<Body>(play.hero).unwrap() = Body::new(Vec3::new(rider.x, great.at.y + LOW + PAD, rider.y));
        run(&mut play.app, 10);
        play.app.world_mut().get_mut::<Sluice>(temple).unwrap().pads[1] = 3;
        let mut highest: f32 = 0.0;
        for _ in 0..240 {
            play.app.update();
            highest = highest.max(play.height());
        }
        assert!(highest < UPPER + 0.2, "seed {seed}: thrown up to {highest}");
        assert!(play.height() > LOW, "seed {seed}: in the water at {}", play.height());
    }
}

#[test]
fn frost_holds_a_pad_and_lets_it_go_by_itself() {
    let (seed, region, great) = plans().remove(0);
    let mut play = Play::new(seed, region, great);
    play.walk(&[(0.0, -10.2)]);
    let start = play.sluice().pads[0];
    let temple = play.app.world_mut().query_filtered::<Entity, With<Sluice>>().single(play.app.world()).unwrap();
    // As a spell of frost leaves it.
    let mut fighter = play.app.world_mut().get_mut::<Fighter>(play.hero).unwrap();
    (fighter.casting, fighter.swing, fighter.since) = (Some(Spell::Frost), Some(Attack::Spell), 0.14);
    let way = play.great.world(Vec2::Y) - play.great.world(Vec2::ZERO);
    play.app.world_mut().get_mut::<Body>(play.hero).unwrap().yaw = f32::atan2(-way.x, -way.y);
    run(&mut play.app, 3);
    assert!(play.app.world().get::<Sluice>(temple).unwrap().held[0], "held");
    run(&mut play.app, 60);
    play.strike(0.0, 1.0);
    assert_eq!(play.sluice().pads[0], start, "a blow does not move what frost holds");
    run(&mut play.app, 9 * 60);
    assert!(!play.sluice().held[0], "it lets go by itself");
}

#[test]
fn a_blow_at_high_water_does_not_pass_the_gate_and_nobody_swims() {
    let (seed, region, great) = plans().remove(0);
    let mut play = Play::new(seed, region, great.clone());
    // In the second hall, the pad brought under the wall, then the water raised.
    let start = great.world(Vec2::new(0.0, -2.0));
    *play.app.world_mut().get_mut::<Body>(play.hero).unwrap() = Body::new(Vec3::new(start.x, great.at.y + UPPER, start.y));
    run(&mut play.app, 10);
    play.walk(&[(-3.0, -2.0), (-3.0, -0.75), (-5.4, -0.75), (-5.4, 2.5)]);
    play.strike(1.0, 0.0);
    play.walk(&[(-5.4, -0.75), (-2.0, -0.9), (-2.0, -1.7)]);
    play.turn();
    assert!(play.sluice().high[1]);
    let flow = *play.app.world_mut().query::<&Flow>().single(play.app.world()).unwrap();
    assert!((flow.level[1] - HIGH).abs() < 0.01);
    // The gate is under water.
    play.walk(&[(2.0, -1.5)]);
    play.strike(0.0, 1.0);
    assert_eq!(play.sluice().pads[1], 1, "nothing passes a gate under water");
    // Off the floor, beside the pad: back on dry stone, unhurt.
    let before = *play.app.world().get::<Vitals>(play.hero).unwrap();
    let wet = play.great.world(Vec2::new(play.s * -3.0, 1.0));
    for _ in 0..200 {
        let gap = wet - play.at().xz();
        wish(&mut play.app, play.hero, |intent| intent.walk = gap.normalize_or_zero());
        play.app.update();
    }
    wish(&mut play.app, play.hero, |intent| intent.walk = Vec2::ZERO);
    run(&mut play.app, 120);
    assert!(play.height() > HIGH - DEEP, "out of the water, not at {}", play.height());
    assert_eq!(play.app.world().get::<Vitals>(play.hero).unwrap().health, before.health);
}
