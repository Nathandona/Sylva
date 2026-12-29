//! `sylva --monkey <seed>`: presses keys at random without a window, for one minute of
//! play, to find what makes the game stop. From 100 on, it plays in the sea of clouds,
//! and from 200 on in the red canyon. From 400 on it plays at the end of the game, in the arena
//! under the First Tree, and from 500 on down in the Roots, where the rooms are won for it often
//! enough to get deep.

use crate::{camera::Orbit, title};
use crate::{menu::{Menu, Page}, settings::{Do, Settings}};
use bevy::{app::ScheduleRunnerPlugin, input::InputSystems, prelude::*, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::time::Duration;
use sylva_sim::{Body, Intent, Place, Player, arms::{Arms, Own, Seed, Weapon}, fight::Vitals, finds::{BURNS, Lantern}, foe::Foe, hours::Clock, loot::{Chest, Luck}, region::Regions, roots::{Ask, Delve, Delver, Knot, Run, Stage, mouth_of}, spell::{Reacted, SAP_MOST}, wear::{Piece, Spot, Wear}};
use sylva_worldgen::{RegionId, noise::hash};

const TICKS: i32 = 60 * 60;
/// When it takes to the air or, when true, to a wall, and for how long: between the other
/// worlds, never on the title screen.
const CROSSES: [(i32, bool); 4] = [(100, false), (950, true), (1620, false), (3050, true)];
const CROSSING: i32 = 180;
/// Ticks between two rooms of the Roots won for the monkey.
const WON: i32 = 420;

#[derive(Resource)]
struct Monkey {
    seed: i32,
    tick: i32,
    fallen: i32,
    beaten: i32,
    down: Vec<Entity>,
    /// Ticks spent under the leaf and on a wall.
    crossed: (i32, i32),
}

pub fn install(app: &mut App, seed: i32) {
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None));
    app.add_plugins(title::TitlePlugin { root: None, opens: false }).insert_resource(title::Deaf);
    app.insert_resource(Monkey { seed, tick: 0, fallen: 0, beaten: 0, down: Vec::new(), crossed: (0, 0) })
        .insert_resource(Luck::new(seed as u32 * 7919))
        // Each at another hour, every other one in the rain.
        .insert_resource(Clock { held: (seed % 2 == 1).then_some(1.0), ..Clock::at(seed as f64 * 0.17) })
        .add_systems(PostStartup, move |mut commands: Commands, cameras: Query<Entity, With<Camera3d>>| {
            for camera in &cameras {
                commands.entity(camera).insert(bevy::camera::RenderTarget::from(target.clone()));
            }
        })
        // In place of the hands on the keyboard.
        // After what reads the real keyboard, which would wipe what was just pressed.
        .add_systems(PreUpdate, press.after(InputSystems));
}

#[allow(clippy::too_many_arguments)]
fn press(
    mut monkey: ResMut<Monkey>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    settings: Res<Settings>,
    menu: Res<Menu>,
    mut hero: Single<(&mut Body, &mut Vitals, &mut Arms, &mut Intent), With<Player>>,
    (place, mut regions): (Res<Place>, ResMut<Regions>),
    mut foes: Query<(Entity, &Body, &mut Vitals), (With<Foe>, Without<Player>)>,
    (chests, mut lanterns): (Query<&Chest>, Query<&mut Lantern>),
    (mut exit, mut reacted): (MessageWriter<AppExit>, MessageReader<Reacted>),
    (mut commands, drawn): (Commands, Query<(), With<Transform>>),
    (mut delve, mut knots, delvers): (ResMut<Delve>, Query<&mut Vitals, (With<Knot>, Without<Foe>, Without<Player>)>, Query<&Delver>),
    (mut orbit, mut wall): (ResMut<Orbit>, Local<Option<(Vec3, Vec2)>>),
) {
    monkey.tick += 1;
    let (seed, tick) = (monkey.seed, monkey.tick);
    let last = (400..500).contains(&seed);
    let below = seed >= 500;
    let dice = |salt: i32| hash(tick, salt, seed);
    keys.clear();
    mouse.clear();
    for (i, (what, ..)) in Do::ALL.into_iter().enumerate() {
        let (key, salt) = (settings.key(what), i as i32 * 2);
        let often = match what {
            Do::Bag => 0.004,
            Do::Reach => 0.05,
            Do::Light | Do::Heavy => 0.12,
            _ => 0.02,
        };
        if keys.pressed(key) && dice(salt) < 0.06 {
            keys.release(key);
        } else if dice(salt + 1) < often {
            keys.press(key);
        }
    }
    // Looks around while dead, as players do.
    if hero.1.is_down() {
        keys.press(settings.key(if monkey.fallen % 2 == 0 { Do::Left } else { Do::Right }));
    }
    let menus = [KeyCode::Escape, KeyCode::Enter, KeyCode::KeyX, KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowRight];
    for (i, key) in menus.into_iter().enumerate() {
        keys.release(key);
        // Anywhere but on the way out of the game.
        let safe = key != KeyCode::Enter || menu.page != Some(Page::Pause) || menu.focus < 2;
        if safe && dice(60 + i as i32) < if menu.is_open() { 0.1 } else { 0.002 } {
            keys.press(key);
        }
    }
    // An arrow of the same tick could still bring it there.
    let moves = [KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::ArrowLeft, KeyCode::ArrowRight, settings.key(Do::Ahead), settings.key(Do::Back), settings.key(Do::Left), settings.key(Do::Right)];
    if menu.page == Some(Page::Pause) && (menu.focus >= 2 || keys.any_just_pressed(moves)) {
        for key in [KeyCode::Space, KeyCode::Enter] {
            keys.release(key);
            keys.clear_just_pressed(key);
        }
    }
    let (body, vitals, arms, intent) = &mut *hero;
    monkey.crossed.0 += body.gliding as i32;
    monkey.crossed.1 += body.climbing.is_some() as i32;
    let land = place.0.terrain;
    if below && roots(tick, seed, &land, &place, &mut regions, &mut delve, body, vitals, arms, intent, &delvers, &mut keys) {
        return;
    }
    if below && tick % WON == WON - 1 {
        foes.iter_mut().for_each(|(_, _, mut vitals)| vitals.health = 0.0);
        knots.iter_mut().for_each(|mut vitals| vitals.health = 0.0);
    }
    let away = match seed {
        _ if below => RegionId::new(0, -1),
        300.. => land.first_hollow(),
        200.. => land.first_canyon(),
        _ => RegionId::new(0, -1),
    };
    if last && (tick == 2 || tick % 600 == 599) {
        if tick == 2 {
            crate::endtry::plant(&mut regions, &land, 5);
            crate::endtry::arm(arms, vitals);
        }
        let at = land.last().at(sylva_worldgen::first_tree::ARENA_AT + 6.0, 0.0);
        **body = Body::new(Vec3::new(at.x, land.surface(at.x, at.y) + 0.1, at.y));
        return;
    }
    // Once its keeper has fallen, the seed goes into the First Tree, and the end is shown.
    if last && arms.hearts > 0 && tick % 100 == 50 && !vitals.is_down() {
        let bed = place.0.around(body.at).heart_tree;
        **body = Body::new(bed + Vec3::Y * 0.1);
        intent.grow = Some(Seed::ALL[seed as usize % 5]);
        println!("monkey {seed}: plants {:?} in the First Tree", Seed::ALL[seed as usize % 5]);
        return;
    }
    if seed >= 100 && !last && !below && tick == 2 {
        let heart = land.heart(away) + Vec2::Y * 4.0;
        **body = Body::new(Vec3::new(heart.x, land.surface(heart.x, heart.y) + 0.3, heart.y));
        return;
    }
    // Random blows would fold the leaf at once: now and then it only moves, from high up or at
    // the foot of a cliff, with the jump pressed here and there.
    let window = CROSSES.into_iter().find(|(from, _)| (*from..*from + CROSSING).contains(&tick));
    if let Some((from, climbs)) = window.filter(|_| !last && !below && !vitals.is_down() && vitals.arriving == 0.0) {
        keys.clear();
        keys.release_all();
        mouse.release_all();
        mouse.clear();
        if tick == from {
            vitals.stamina = vitals.stamina_most;
            if climbs {
                let (at, way) = *wall.insert(sylva_sim::glide::cliff(&place.0));
                **body = Body::new(at);
                body.yaw = sylva_sim::movement::heading(way);
                orbit.yaw = body.yaw;
            } else {
                body.at.y += 40.0;
                (body.grounded, body.footing) = (false, 0.0);
            }
        }
        // The camera is held towards the wall: a locked enemy would turn it away.
        if let Some((_, way)) = wall.filter(|_| climbs) {
            orbit.yaw = sylva_sim::movement::heading(way);
        }
        keys.press(settings.key(Do::Ahead));
        if !climbs && dice(120) < 0.3 {
            keys.press(settings.key(if seed % 2 == 0 { Do::Left } else { Do::Right }));
        }
        if !climbs && tick == from + 30 || dice(121) < 0.008 {
            keys.press(settings.key(Do::Jump));
        }
        return;
    }
    // Casts whatever is in the weapon, now with one kind, now with the other, and other seeds.
    if tick % 500 == 250 {
        arms.gear.slots = 3;
        arms.gear.kind = Weapon::HELD[(Weapon::HELD.iter().position(|kind| *kind == arms.gear.kind).unwrap_or(0) + 1) % Weapon::HELD.len()];
        arms.seeds = default();
        for turn in 0..3 {
            let seed = Seed::ALL[(seed as usize + tick as usize / 500 + turn) % 5];
            if !arms.found.has(seed) {
                arms.found.toggle(seed);
            }
            arms.plant(seed);
        }
    }
    if dice(98) < 0.04 {
        intent.cast = Some((dice(99) * 3.0) as u8);
    }
    if dice(94) < 0.02 {
        vitals.sap = SAP_MOST;
    }
    for reacted in reacted.read() {
        println!("monkey {seed}: {:?}", reacted.kind);
    }
    // Another world every ten seconds or so: two new ones, then the first again as the title screen.
    if !last && !below && tick % (TICKS / 5) == 0 && tick < TICKS {
        let turn = tick / (TICKS / 5);
        let (next, to_title) = [(48213, false), (90001, false), (7, true), (7, false)][turn as usize - 1];
        println!("monkey {seed}: {} things, then world {next}", drawn.iter().count());
        commands.queue(move |world: &mut World| title::turn_over(world, next, to_title));
    }
    let root = place.0.around(body.at).heart_tree + Vec3::Z * 2.0;
    // Halfway through, it plants something. The heart-seed comes earlier, to find the board by itself.
    if !last && !below && tick == TICKS / 4 {
        arms.hearts = 1;
        Wear::ALL.into_iter().for_each(|wear| { arms.receive(Piece::plain(wear)); });
        Seed::ALL.into_iter().filter(|seed| !arms.found.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| arms.found.toggle(seed));
    }
    if arms.hearts > 0 && tick % 400 == 60 {
        **body = Body::new(root);
    }
    if arms.hearts > 0 && tick > TICKS / 2 && !vitals.is_down() && vitals.arriving == 0.0 {
        **body = Body::new(root);
        intent.grow = Some(Seed::ALL[seed as usize % 5]);
        println!("monkey {seed}: plants {:?}", Seed::ALL[seed as usize % 5]);
    }
    // Changes clothes all the time, and sometimes leaves something behind.
    if dice(95) < 0.01 {
        let which = (dice(96) * 14.0) as usize;
        let own = if which < 3 { Own::Worn(Spot::ALL[which]) } else if which < 6 { Own::Gear(which - 3) } else { Own::Folded(which - 6) };
        *if dice(97) < 0.2 { &mut intent.toss } else { &mut intent.hold } = Some(own);
    }
    // Goes back and forth between two heart-trees.
    if !last && !below && tick % 900 == 700 && !vitals.is_down() {
        let ends = [RegionId::new(0, 0), away];
        regions.reached.extend(ends);
        let here = place.0.terrain.region(Vec2::new(body.at.x, body.at.z));
        **body = Body::new(root);
        (vitals.calm, vitals.arriving) = (9.0, 0.0);
        intent.travel = ends.into_iter().find(|end| *end != here);
        println!("monkey {seed}: leaves {here} for {:?}", intent.travel);
    }
    // Nobody lights four of them by chance.
    if tick == TICKS / 3 {
        lanterns.iter_mut().for_each(|mut lantern| lantern.left = BURNS);
    }
    let mut news = 0;
    for (foe, _, mut vitals) in &mut foes {
        let known = monkey.down.contains(&foe);
        if vitals.is_down() && !known {
            monkey.down.push(foe);
            news += 1;
        } else if !vitals.is_down() && known {
            monkey.down.retain(|other| *other != foe);
        }
        // Nor do they often bring a guardian down to half, where it changes its ways.
        if vitals.health_most > 300.0 && vitals.health > vitals.health_most * 0.5 && dice(98) < 0.01 {
            vitals.health = vitals.health_most * 0.4;
        }
        // Random blows seldom beat anyone. Back sooner, too.
        if !vitals.is_down() && dice(80 + foe.index_u32() as i32 % 50) < 0.002 {
            vitals.health = 0.0;
        }
        if vitals.is_down() {
            vitals.down += 0.1;
        }
    }
    monkey.beaten += news;
    // Dying is where most happens on the screen: it does not wait for luck.
    if !vitals.is_down() && vitals.arriving == 0.0 && tick % if below { 1300 } else { 400 } == 200 {
        vitals.health = 0.0;
        monkey.fallen += 1;
    }
    // On to somebody else, or to a chest.
    if !last && !below && !vitals.is_down() && tick % 400 == 1 {
        let places: Vec<Vec3> = foes.iter().map(|(_, foe, _)| foe.at).chain(chests.iter().map(|chest| chest.at)).chain(place.0.sites().flat_map(|site| site.finds.iter().map(|find| find.at))).collect();
        if let Some(at) = places.get((dice(90) * places.len() as f32) as usize) {
            **body = Body::new(*at + Vec3::new(1.5, 0.3, 1.5));
        }
    }
    if tick % 600 == 0 {
        println!("monkey {seed}: {} seconds, {} beaten, fell {} times", tick / 60, monkey.beaten, monkey.fallen);
    }
    if tick == TICKS {
        let (glided, climbed) = monkey.crossed;
        println!("monkey {seed}: glided {glided} ticks, climbed {climbed}");
        println!("monkey {seed}: still standing");
        exit.write(AppExit::Success);
    }
}

/// The Roots: the way down is opened and gone into, again after each end, gifts are taken and
/// now and then one goes home. Says whether this tick was spent on that.
#[allow(clippy::too_many_arguments)]
fn roots(tick: i32, seed: i32, land: &sylva_worldgen::Terrain, place: &Place, regions: &mut Regions, delve: &mut Delve, body: &mut Body, vitals: &mut Vitals, arms: &mut Arms, intent: &mut Intent, delvers: &Query<&Delver>, keys: &mut ButtonInput<KeyCode>) -> bool {
    let dice = |salt: i32| hash(tick, salt, seed);
    let number = seed as u32 * 7 + tick as u32 / 600;
    if tick == 2 {
        crate::endtry::plant(regions, land, 5);
        crate::endtry::arm(arms, vitals);
        regions.tamed.insert(land.first_tree());
        // Each seed starts at another depth, so that all of them are gone through.
        delve.run = Some(Run::before(number, 1 + (seed as u32 % 4) * 4, vec![0]));
        return true;
    }
    for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().enumerate() {
        keys.release(key);
        if dice(130 + i as i32) < 0.01 {
            keys.press(key);
        }
    }
    let Some(run) = &delve.run else {
        if tick % 200 == 100 && !vitals.is_down() && vitals.arriving == 0.0 {
            *body = Body::new(mouth_of(land) + Vec3::Y * 0.1);
            intent.roots = Some(Ask::Enter(number));
            println!("monkey {seed}: goes down with number {number}");
            return true;
        }
        return false;
    };
    let offered = delvers.iter().any(|delver| delver.offer.is_some());
    if offered && dice(133) < 0.05 {
        intent.roots = Some(if run.may_leave() && dice(134) < 0.2 { Ask::Leave } else { Ask::Pick((dice(135) * 3.0) as u8) });
        return true;
    }
    if tick % 300 == 0 {
        println!("monkey {seed}: room {} {:?}", run.depth, run.task);
    }
    // What only the feet can do is done for it.
    if run.stage == Stage::Fight && tick % WON > WON - 120 && !vitals.is_down() && vitals.arriving == 0.0 {
        if let Some(room) = place.0.room() {
            let at = sylva_worldgen::roots::at(room.goal(), room.floor(room.goal()));
            if body.at.distance(at) > 2.0 {
                *body = Body::new(at + Vec3::Y * 0.1);
            }
        }
    }
    false
}
