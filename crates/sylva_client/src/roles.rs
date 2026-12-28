//! What sets some enemies apart, worn on them: the shield of a bearer, the gourd staff of a mender,
//! the horn of a caller, and the mark of each elite's rule. Also the slow casts, the clang of a
//! blow that was stopped, and what is said the first time a spell meets an answer.

use crate::{
    effects::{Chips, ring, spark},
    hollow::{moved, one, piece},
    look::Ink,
    meshing::mesh_of,
    notice::{Notice, Notices},
};
use bevy::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{PI, TAU},
};
use sylva_sim::{
    Body, SimSystems,
    answers::Answer,
    elites::{Elite, Rule},
    reasons::Quarry,
    fight::{Fighter, Vitals},
    foe::Foe,
    packs::{Cast, Role},
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct RolesPlugin;

impl Plugin for RolesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, show, casts, clangs, lessons).chain().after(SimSystems));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Worn {
    Role(Role),
    Elite(Rule),
    /// The crown of the one who is wanted.
    Quarry,
}

/// A thing on someone, and where it sits.
#[derive(Component)]
struct Attribute {
    what: Worn,
    at: Vec3,
    /// Blows stopped so far.
    blocks: u32,
    /// Its shield is gone.
    broken: bool,
}

#[derive(Resource)]
struct Shapes(HashMap<Worn, Handle<Mesh>>);

fn shield() -> Assembly {
    // A round of old wood, rimmed with stone, with a knot of light in the middle.
    one(piece([21, 21, 3], [10.5, 10.5, 1.5], Quat::IDENTITY, |p| {
        let q = Vec2::new(p.x as f32 - 10.0, p.y as f32 - 10.0);
        let r = q.length();
        match () {
            _ if r > 10.4 => None,
            _ if r > 8.2 => Some(if hash(p.x / 2, p.y / 2, 5) > 0.6 { Mat::RockDark } else { Mat::Rock }),
            _ if r < 2.6 => Some(Mat::Glow),
            _ if p.z == 1 => Some(if (p.x / 3) % 2 == 0 { Mat::Ochre } else { Mat::Path }),
            _ => None,
        }
    }))
}

fn staff() -> Assembly {
    let mut out = one(piece([3, 24, 3], [1.5, 0.0, 1.5], Quat::IDENTITY, |p| {
        ((p.x == 1 && p.z == 1) || p.y % 7 == 0).then_some(Mat::Bamboo)
    }));
    // A gourd of light at the top, waisted.
    let gourd = piece([9, 13, 9], [4.5, 0.0, 4.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 4.0, p.y as f32, p.z as f32 - 4.0);
        let wide = if y < 7.0 { 4.2 - (y - 3.0).abs() * 0.5 } else { 2.8 - (y - 9.5).abs() * 0.6 };
        (x.hypot(z) < wide).then_some(if y > 10.0 { Mat::LeafMid } else { Mat::Sprout })
    });
    out.push(moved(gourd, 0.0, 1.15, 0.0));
    out
}

fn horn() -> Assembly {
    // Curls up from its back and opens wide.
    one(piece([9, 17, 19], [4.5, 0.0, 9.5], Quat::IDENTITY, |p| {
        let q = Vec3::new(p.x as f32 - 4.0, p.y as f32, p.z as f32 - 9.0);
        (0..28).any(|i| {
            let t = i as f32 / 27.0;
            let angle = t * PI * 1.1;
            let at = Vec3::new(0.0, 1.0 + angle.sin() * 9.0 + t * 4.0, 7.0 - (1.0 - angle.cos()) * 6.0);
            let thick = 0.9 + t * t * 3.2;
            (q - at).length() < thick && ((q - at).length() > thick - 1.6 || t < 0.8)
        })
        .then_some(if q.y > 12.0 { Mat::Flower } else if (p.y + p.z) % 4 == 0 { Mat::Earth } else { Mat::Ochre })
    }))
}

/// Balls of `mat` at these places, in voxels.
fn balls(places: &[(Vec3, f32)], mat: Mat, core: Mat) -> Assembly {
    let mut out = Assembly::default();
    for (at, radius) in places {
        let side = (radius * 2.0) as i32 + 2;
        let r = *radius;
        let ball = piece([side; 3], [side as f32 / 2.0; 3], Quat::IDENTITY, |p| {
            let q = p.as_vec3() - (side as f32 - 1.0) / 2.0;
            (q.length() < r).then_some(if q.length() < r * 0.6 || q.y > r * 0.5 { core } else { mat })
        });
        out.push(moved(ball, at.x * 0.05, at.y * 0.05, at.z * 0.05));
    }
    out
}

/// Spikes that stand in a row or a ring.
fn spikes(places: &[(Vec3, Vec3, i32)], mat: Mat, tip: Mat) -> Assembly {
    let mut out = Assembly::default();
    for (at, way, long) in places {
        let spike = piece([3, *long, 3], [1.5, 0.0, 1.5], Quat::from_rotation_arc(Vec3::Y, way.normalize()), |p| {
            let thick = p.y < long / 2 || (p.x == 1 && p.z == 1);
            (thick && (p.x == 1 || p.z == 1)).then_some(if p.y >= long - 3 { tip } else { mat })
        });
        out.push(moved(spike, at.x * 0.05, at.y * 0.05, at.z * 0.05));
    }
    out
}

fn mark(rule: Rule) -> Assembly {
    let row = |count: i32, step: f32, long: i32, lean: f32| (0..count).map(|i| (Vec3::new(0.0, 0.0, (i - count / 2) as f32 * step), Vec3::new(0.0, 1.0, lean), long)).collect::<Vec<_>>();
    match rule {
        // Fat pods about to burst.
        Rule::Bursts => balls(&[(Vec3::new(-7.0, 2.0, 3.0), 4.2), (Vec3::new(7.0, 1.0, 4.0), 3.8), (Vec3::new(0.0, 6.0, 5.0), 5.0)], Mat::Flame, Mat::Ember),
        // A ring of stone plates standing out around its front.
        Rule::Plated => {
            let mut out = Assembly::default();
            for i in -2..=2 {
                let turn = i as f32 * 0.5;
                let plate = piece([7, 11, 3], [3.5, 5.5, 1.5], Quat::from_rotation_y(-turn), |p| {
                    ((p.x > 0 && p.x < 6) || (p.y > 1 && p.y < 9)).then_some(if p.y == 10 || p.x == 3 { Mat::Flower } else if hash(p.x, p.y, 3) > 0.6 { Mat::RockDark } else { Mat::Rock })
                });
                out.push(moved(plate, turn.sin() * 0.72, -0.1, -turn.cos() * 0.72));
            }
            out
        }
        // A golden crest.
        Rule::Twins => spikes(&[(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.2), 14), (Vec3::new(-2.0, 0.0, 0.0), Vec3::new(-0.6, 1.0, 0.2), 11), (Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.6, 1.0, 0.2), 11)], Mat::Ochre, Mat::Glow),
        // A second pair of horns, very long.
        Rule::Again => spikes(&[(Vec3::new(-6.0, 0.0, -6.0), Vec3::new(-0.9, 0.55, -0.5), 17), (Vec3::new(6.0, 0.0, -6.0), Vec3::new(0.9, 0.55, -0.5), 17)], Mat::Ochre, Mat::Flower),
        // A blue stone that drinks.
        Rule::Thief => balls(&[(Vec3::new(0.0, 8.0, 0.0), 4.6), (Vec3::new(-7.0, 4.0, 0.0), 2.0), (Vec3::new(7.0, 4.0, 0.0), 2.0)], Mat::Ice, Mat::Flower),
        // Green barbs down its back.
        Rule::Venom => spikes(&row(5, 6.0, 12, 0.7), Mat::LeafDark, Mat::Sprout),
        // A ridge that smoulders.
        Rule::Scorch => spikes(&row(6, 5.0, 8, 0.3), Mat::Ember, Mat::Flame),
        // A ring of wind.
        Rule::Gusty => {
            let places: Vec<(Vec3, f32)> = (0..16).filter(|i| i % 4 != 3).map(|i| {
                let turn = i as f32 * TAU / 16.0;
                (Vec3::new(turn.cos() * 18.0, (turn * 3.0).sin() * 1.5, turn.sin() * 18.0), 1.8)
            }).collect();
            balls(&places, Mat::Gale, Mat::Flower)
        }
        // Motes that have already left it.
        Rule::Drifts => balls(&[(Vec3::new(-13.0, 4.0, 2.0), 2.2), (Vec3::new(12.0, 9.0, -3.0), 2.6), (Vec3::new(3.0, 12.0, 9.0), 1.8), (Vec3::new(-6.0, 14.0, -8.0), 1.5)], Mat::Flame, Mat::Ember),
        // A row of thorns along the lip.
        Rule::Spites => spikes(&row(5, 6.0, 9, -0.9), Mat::Ember, Mat::Flame),
        // A second, smaller handful of lights.
        Rule::Echoes => balls(&[(Vec3::new(-10.0, 4.0, 4.0), 2.4), (Vec3::new(10.0, 2.0, 4.0), 2.4), (Vec3::new(0.0, 10.0, 6.0), 3.0)], Mat::Flame, Mat::Ember),
        // Never asked: `dress` leaves it out.
        Rule::Plain => Assembly::default(),
    }
}

/// A crown of old gold with three red points, which turns above the head of the wanted.
fn crown() -> Assembly {
    one(piece([13, 8, 13], [6.5, 0.0, 6.5], Quat::IDENTITY, |p| {
        let q = Vec2::new(p.x as f32 - 6.0, p.z as f32 - 6.0);
        let ring = q.length() > 4.2 && q.length() < 6.2;
        // Where the points stand, five of them about the ring.
        let turn = (q.y.atan2(q.x) / TAU * 5.0).rem_euclid(1.0);
        let tall = 3 + ((0.5 - (turn - 0.5).abs()) * 8.0) as i32;
        (ring && p.y < tall).then_some(if p.y >= 5 { Mat::Cinnabar } else if p.y == 1 { Mat::Glow } else { Mat::Gold })
    }))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let roles = [(Worn::Role(Role::Shield), shield()), (Worn::Role(Role::Mender), staff()), (Worn::Role(Role::Caller), horn())];
    let rules = [Rule::Bursts, Rule::Plated, Rule::Twins, Rule::Again, Rule::Thief, Rule::Venom, Rule::Scorch, Rule::Gusty, Rule::Drifts, Rule::Spites, Rule::Echoes];
    let shapes = roles.into_iter().chain(rules.map(|rule| (Worn::Elite(rule), mark(rule)))).chain([(Worn::Quarry, crown())]);
    commands.insert_resource(Shapes(shapes.map(|(worn, shape)| (worn, meshes.add(mesh_of(&shape)))).collect()));
}

/// How high the back of each kind is, how far its front, and how far back one hangs things.
fn build(kind: Dweller) -> (f32, f32, f32) {
    match kind {
        Dweller::Hollow => (1.5, 0.75, 0.4),
        Dweller::Thistle => (1.0, 0.65, 0.3),
        Dweller::Boulder => (1.05, 0.9, 0.4),
        Dweller::Crane => (1.75, 0.8, 0.3),
        Dweller::Ram => (1.3, 1.05, 0.35),
        Dweller::Bell => (1.75, 0.75, 0.3),
        Dweller::Scorpion => (0.95, 1.15, 0.45),
        Dweller::Lizard => (0.8, 1.05, 0.35),
        Dweller::Whirl => (1.9, 0.75, 0.35),
        Dweller::Puffball => (1.1, 0.7, 0.4),
        Dweller::Shellcap => (1.7, 0.85, 0.45),
        Dweller::Glimmer => (1.7, 0.6, 0.3),
        _ => (1.6, 0.8, 0.4),
    }
}

/// Where a thing sits on an enemy of this kind, before the size of an elite.
fn sits(worn: Worn, kind: Dweller) -> Vec3 {
    let (high, front, back) = build(kind);
    match worn {
        Worn::Role(Role::Shield) => Vec3::new(0.0, high * 0.55, -front),
        Worn::Role(Role::Mender) => Vec3::new(0.3, high * 0.45, back),
        Worn::Role(Role::Caller) => Vec3::new(0.0, high * 0.8, back),
        Worn::Elite(Rule::Plated) => Vec3::new(0.0, high * 0.45, -0.1),
        Worn::Elite(Rule::Again) => Vec3::new(0.0, high * 0.95, -front * 0.55),
        Worn::Elite(Rule::Twins) => Vec3::new(0.0, high * 1.02, -front * 0.45),
        Worn::Elite(Rule::Gusty) => Vec3::new(0.0, high * 0.65, 0.0),
        Worn::Elite(Rule::Bursts | Rule::Thief) => Vec3::new(0.0, high * 0.95, back * 0.3),
        Worn::Elite(_) => Vec3::new(0.0, high * 0.95, back * 0.5),
        // Over the head, clear of all else.
        Worn::Quarry => Vec3::new(0.0, high + 0.55, -front * 0.3),
    }
}

#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    new: Query<(Entity, &Foe, Option<&Role>, Option<&Elite>, Has<Quarry>), (With<Transform>, Or<(Added<Role>, Added<Elite>, Added<Transform>)>)>,
    worn: Query<(&Attribute, &ChildOf)>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
) {
    for (foe, Foe(kind), role, elite, wanted) in &new {
        let things = [role.map(|role| Worn::Role(*role)), elite.filter(|elite| elite.rule != Rule::Plain).map(|elite| Worn::Elite(elite.rule)), wanted.then_some(Worn::Quarry)];
        for what in things.into_iter().flatten() {
            if worn.iter().any(|(thing, parent)| parent.parent() == foe && thing.what == what) {
                continue;
            }
            let at = sits(what, *kind);
            commands.spawn((Attribute { what, at, blocks: 0, broken: false }, Mesh3d(shapes.0[&what].clone()), MeshMaterial3d(ink.0.clone()), Transform::from_translation(at), ChildOf(foe)));
        }
    }
}

/// Moves what is worn, and breaks the shields.
fn show(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    owners: Query<(&Body, &Fighter, &Vitals, Option<&Cast>)>,
    mut things: Query<(&mut Attribute, &ChildOf, &mut Transform, &mut Visibility)>,
    mut count: Local<i32>,
) {
    let t = time.elapsed_secs();
    for (mut thing, parent, mut drawn, mut shown) in &mut things {
        let Ok((body, fighter, vitals, cast)) = owners.get(parent.parent()) else { continue };
        let share = cast.map_or(0.0, |cast| 1.0 - cast.left / cast.of);
        let mut place = Transform::from_translation(thing.at);
        match thing.what {
            Worn::Role(Role::Shield) => {
                let gone = !fighter.guard.shield && !vitals.is_down();
                if gone && !thing.broken {
                    let at = body.at + Vec3::Y * thing.at.y + Vec3::new(body.forward().x, 0.0, body.forward().y) * -thing.at.z;
                    for i in 0..22 {
                        *count = (*count + 1) % 100_000;
                        let dice = |salt: i32| hash(*count, salt, 17) - 0.5;
                        let mat = [Mat::Ochre, Mat::Path, Mat::Rock, Mat::Glow][i % 4];
                        spark(&mut commands, &chips, &ink, mat, at + Vec3::new(dice(1), dice(2), dice(3)) * 0.6, Vec3::new(dice(4) * 5.0, 2.0 + dice(5) * 3.0, dice(6) * 5.0), 11.0, 0.9, 0.1);
                    }
                }
                thing.broken = gone;
                *shown = if gone { Visibility::Hidden } else { Visibility::Inherited };
                // Shaken by what it stops.
                if fighter.guard.blocks != thing.blocks {
                    thing.blocks = fighter.guard.blocks;
                }
            }
            Worn::Role(Role::Mender) => {
                place.rotation = Quat::from_rotation_z(-0.2 + share * 0.2) * Quat::from_rotation_x(-share * 0.3);
                place.scale = Vec3::splat(1.0 + share * 0.35 + (t * 30.0).sin() * 0.04 * share);
            }
            Worn::Role(Role::Caller) => {
                // Raised to be blown.
                place.rotation = Quat::from_rotation_x(-share * 0.9);
                place.scale = Vec3::splat(1.0 + share * 0.45 + (t * 38.0).sin() * 0.05 * share);
            }
            Worn::Quarry => {
                place.translation.y += (t * 1.6).sin() * 0.06;
                place.rotation = Quat::from_rotation_y(t * 0.7);
            }
            Worn::Elite(Rule::Gusty) => place.rotation = Quat::from_rotation_y(t * 4.0),
            Worn::Elite(Rule::Bursts) => place.scale = Vec3::splat(1.0 + (t * 3.0).sin() * 0.08),
            Worn::Elite(Rule::Thief) => {
                place.translation.y += (t * 2.0).sin() * 0.08;
                place.rotation = Quat::from_rotation_y(t);
            }
            _ => {}
        }
        *drawn = place;
    }
}

/// A mender draws a thread to its ally, a caller sends rings from its horn.
fn casts(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    casting: Query<(&Body, &Cast, &Foe)>,
    bodies: Query<&Body>,
    mut wait: Local<f32>,
    mut count: Local<i32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.06;
    for (body, cast, foe) in &casting {
        let share = 1.0 - cast.left / cast.of;
        let top = body.at + Vec3::Y * (build(foe.0).0 + 0.7);
        match (cast.role, cast.on.and_then(|on| bodies.get(on).ok())) {
            (Role::Mender, Some(ally)) => {
                let end = ally.at + Vec3::Y;
                for i in 0..4 {
                    *count = (*count + 1) % 100_000;
                    let along = (i as f32 + hash(*count, 1, 3)) / 4.0 * share.max(0.25);
                    let at = top.lerp(end, along) + Vec3::Y * (along * PI).sin() * 0.7;
                    spark(&mut commands, &chips, &ink, Mat::Sprout, at, Vec3::Y * 0.5, 0.0, 0.3, 0.05 + share * 0.08);
                }
            }
            (Role::Caller, _) => {
                *count = (*count + 1) % 100_000;
                if *count % 4 == 0 {
                    ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Ochre], top + Vec3::Y * 0.4, Vec3::Y, 16, 2.0 + share * 4.0, 0.15 + share * 0.2, 0.4);
                }
            }
            _ => {}
        }
    }
}

/// A spray of light where a blow was stopped.
fn clangs(mut commands: Commands, chips: Res<Chips>, ink: Res<Ink>, foes: Query<(Entity, &Body, &Fighter, &Foe)>, mut seen: Local<HashMap<Entity, u32>>) {
    for (foe, body, fighter, kind) in &foes {
        let before = seen.insert(foe, fighter.guard.blocks).unwrap_or(0);
        if fighter.guard.blocks > before {
            let (high, front, _) = build(kind.0);
            let ahead = Vec3::new(body.forward().x, 0.0, body.forward().y);
            let at = body.at + Vec3::Y * high * 0.6 + ahead * front;
            ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Rock, Mat::Glow], at, ahead, 14, 6.0, 0.25, 0.22);
        }
    }
}

/// Said once for each kind of answer, the first time it is met.
fn lesson(answer: Answer) -> Option<(&'static str, &'static str)> {
    Some(match answer {
        Answer::None => return None,
        Answer::Tinder => ("Dry as tinder", "Fire catches this one quickly, and burns it harder."),
        Answer::Briar => ("Its own kind", "Brambles do not catch a thistle."),
        Answer::Heavy => ("Too heavy", "No whirlwind moves a boulder."),
        Answer::Hothead => ("Hot blood", "A ram breaks out of ice in half the time."),
        Answer::Cold => ("Cold blood", "Ice holds this one much longer."),
        Answer::Fed => ("Fed by fire", "Fire does not hurt a whirl, it feeds its brazier."),
        Answer::Bell => ("Rung apart", "The ringing of a bell blows whirlwinds away."),
    })
}

fn lessons(foes: Query<(Entity, &Fighter), With<Foe>>, mut notices: ResMut<Notices>, mut seen: Local<HashMap<Entity, u32>>, mut told: Local<HashSet<&'static str>>) {
    for (foe, fighter) in &foes {
        let before = seen.insert(foe, fighter.answered).unwrap_or(0);
        if fighter.answered > before
            && let Some((title, text)) = lesson(fighter.answers)
            && told.insert(title)
        {
            notices.waiting.push_back(Notice::Lesson(title, text));
        }
    }
}
