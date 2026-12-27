//! `sylva --monkey <seed>`: presses keys at random without a window, for one minute of
//! play, to find what makes the game stop. From 100 on, it plays in the sea of clouds,
//! and from 200 on in the red canyon. From 400 on it plays at the end of the game, in the arena
//! under the First Tree.

use crate::title;
use crate::{menu::{Menu, Page}, settings::{Do, Settings}};
use bevy::{app::ScheduleRunnerPlugin, input::InputSystems, prelude::*, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::time::Duration;
use sylva_sim::{Body, Intent, Place, Player, arms::{Arms, Own, Seed, Weapon}, fight::Vitals, finds::{BURNS, Lantern}, foe::Foe, hours::Clock, loot::{Chest, Luck}, region::Regions, spell::{Reacted, SAP_MOST}, wear::{Piece, Spot, Wear}};
use sylva_worldgen::{RegionId, noise::hash};

const TICKS: i32 = 60 * 60;

#[derive(Resource)]
struct Monkey {
    seed: i32,
    tick: i32,
    fallen: i32,
    beaten: i32,
    down: Vec<Entity>,
}

pub fn install(app: &mut App, seed: i32) {
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None));
    app.add_plugins(title::TitlePlugin { root: None, opens: false }).insert_resource(title::Deaf);
    app.insert_resource(Monkey { seed, tick: 0, fallen: 0, beaten: 0, down: Vec::new() })
        .insert_resource(Luck::new(seed as u32 * 7919))
        // Each at another hour, every other one in the rain.
        .insert_resource(Clock { held: (seed % 2 == 1).then_some(1.0), ..Clock::at(seed as f64 * 0.17) })
        .add_systems(PostStartup, move |mut commands: Commands, cameras: Query<Entity, With<Camera3d>>| {
            for camera in &cameras {
                commands.entity(camera).insert(bevy::camera::RenderTarget::from(target.clone()));
            }
        })
        // In place of the hands on the keyboard.
        .add_systems(PreUpdate, press.in_set(InputSystems));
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
) {
    monkey.tick += 1;
    let (seed, tick) = (monkey.seed, monkey.tick);
    let last = seed >= 400;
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
    if menu.page == Some(Page::Pause) && menu.focus >= 2 {
        keys.release(KeyCode::Space);
        keys.clear_just_pressed(KeyCode::Space);
    }
    let (body, vitals, arms, intent) = &mut *hero;
    let land = place.0.terrain;
    let away = if seed >= 200 { land.first_canyon() } else { RegionId::new(0, -1) };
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
    if seed >= 100 && !last && tick == 2 {
        let heart = land.heart(away) + Vec2::Y * 4.0;
        **body = Body::new(Vec3::new(heart.x, land.surface(heart.x, heart.y) + 0.3, heart.y));
        return;
    }
    // Casts whatever is in the weapon, now with one kind, now with the other, and other seeds.
    if tick % 500 == 250 {
        arms.gear.slots = 3;
        arms.gear.kind = if arms.gear.kind == Weapon::Staff { Weapon::Daggers } else { Weapon::Staff };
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
    if !last && tick % (TICKS / 5) == 0 && tick < TICKS {
        let turn = tick / (TICKS / 5);
        let (next, to_title) = [(48213, false), (90001, false), (7, true), (7, false)][turn as usize - 1];
        println!("monkey {seed}: {} things, then world {next}", drawn.iter().count());
        commands.queue(move |world: &mut World| title::turn_over(world, next, to_title));
    }
    let root = place.0.around(body.at).heart_tree + Vec3::Z * 2.0;
    // Halfway through, it plants something. The heart-seed comes earlier, to find the board by itself.
    if !last && tick == TICKS / 4 {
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
    if !last && tick % 900 == 700 && !vitals.is_down() {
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
    if !vitals.is_down() && vitals.arriving == 0.0 && tick % 400 == 200 {
        vitals.health = 0.0;
        monkey.fallen += 1;
    }
    // On to somebody else, or to a chest.
    if !last && !vitals.is_down() && tick % 400 == 1 {
        let places: Vec<Vec3> = foes.iter().map(|(_, foe, _)| foe.at).chain(chests.iter().map(|chest| chest.at)).chain(place.0.sites().flat_map(|site| site.finds.iter().map(|find| find.at))).collect();
        if let Some(at) = places.get((dice(90) * places.len() as f32) as usize) {
            **body = Body::new(*at + Vec3::new(1.5, 0.3, 1.5));
        }
    }
    if tick % 600 == 0 {
        println!("monkey {seed}: {} seconds, {} beaten, fell {} times", tick / 60, monkey.beaten, monkey.fallen);
    }
    if tick == TICKS {
        println!("monkey {seed}: still standing");
        exit.write(AppExit::Success);
    }
}
