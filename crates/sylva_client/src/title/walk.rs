//! `sylva --monkey title`: plays the title screen from the first key to the last without a window,
//! with real files, and stops at the first thing that is not as it should be. It writes and erases
//! heroes and worlds, so it only runs on a folder that was given to it.

use super::*;
use bevy::{app::ScheduleRunnerPlugin, input::{ButtonState, InputSystems}, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::{collections::{BTreeMap, VecDeque}, fs, path::{Path, PathBuf}, time::Duration};
use sylva_net::Line;
use sylva_sim::arms::{Arms, Seed};

/// Frames for one world to give way to another, and to see what goes on being written after.
const WAIT: u32 = 100;
const LONG: u32 = 400;

enum Step {
    Wait(u32),
    Tap(KeyCode),
    Hold(KeyCode, u32),
    Type(&'static str),
    /// Goes to a button with the arrows, and presses it.
    Choose(Act),
    Check(&'static str, fn(&mut World, &Before)),
}

/// What there was on disk at the start.
struct Before {
    root: PathBuf,
    /// The first hero and the first world, as the old save became them.
    hero: Fields,
    world: Fields,
    seed: i32,
    /// Every file of the game of old.
    old: Vec<(PathBuf, Vec<u8>)>,
}

#[derive(Resource)]
struct Walk {
    before: Before,
    steps: VecDeque<Step>,
    down: Vec<(KeyCode, u32)>,
    tries: u32,
}

/// Every field of a save by its name, without the time played, which goes on.
type Fields = BTreeMap<String, String>;

fn kept(file: &Path) -> Fields {
    let text = fs::read_to_string(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let (mut fields, mut name) = (Fields::new(), String::new());
    for line in text.lines().filter(|line| line.starts_with("    ")) {
        // Those of the save itself are four spaces in, and what they hold is deeper.
        if let Some((field, _)) = line[4..].split_once(':').filter(|(field, _)| field.starts_with(|c: char| c.is_ascii_lowercase())) {
            name = field.into();
        }
        fields.entry(name.clone()).or_default().push_str(line);
    }
    fields.remove("played");
    assert!(fields.len() > 5, "{} is hardly a save", file.display());
    fields
}

/// A newer game may add fields to an older save, but all there was has to be there.
fn same(now: &Fields, before: &Fields) {
    for (name, was) in before {
        // A newer game may also put a new kind of weapon at the end of the bag.
        if name == "bag" {
            let had = was.trim_end_matches("],").trim_end();
            assert!(now.get(name).is_some_and(|now| now.starts_with(had)), "{name} has lost something");
            continue;
        }
        assert_eq!(now.get(name), Some(was), "{name} has changed");
    }
}

fn at(world: &mut World, title: bool, hero: Option<usize>, land: Option<usize>, seed: i32) {
    assert_eq!(world.contains_resource::<AtTitle>(), title, "on the title screen");
    assert_eq!(*world.resource::<Open>(), Open { hero, world: land, seed });
    assert_eq!(world.resource::<Place>().0.terrain.seed, seed);
    assert!(world.resource::<Front>().going.is_none(), "still on the way");
    assert_eq!(world.query::<&Player>().iter(world).count(), 1, "heroes");
}

fn fresh(world: &mut World) {
    let arms = world.query_filtered::<&Arms, With<Player>>().single(world).unwrap();
    let new = Arms::hero();
    let has = |arms: &Arms| (arms.gear.power, arms.hearts, Seed::ALL.map(|seed| arms.found.has(seed)));
    assert_eq!(has(arms), has(&new), "a new hero has nothing");
}

fn first_is_whole(before: &Before) {
    same(&kept(&journey::hero_file(&before.root, 1)), &before.hero);
    same(&kept(&journey::world_file(&before.root, 1)), &before.world);
}

fn old_is_untouched(before: &Before) {
    for (file, bytes) in &before.old {
        assert!(fs::read(file).unwrap() == *bytes, "{} has changed", file.display());
    }
}

fn steps() -> VecDeque<Step> {
    use Step::*;
    const FIRST: Option<usize> = Some(1);
    const SECOND: Option<usize> = Some(2);
    // Down the pause menu to its ways out, of which leaving stands on the left.
    let leave = || {
        let mut steps = vec![Tap(KeyCode::Escape), Wait(20)];
        steps.extend((0..7).map(|_| Tap(KeyCode::ArrowDown)));
        steps.extend([Tap(KeyCode::Enter), Wait(WAIT)]);
        steps
    };
    let mut all = VecDeque::from([Wait(60), Check("the last world is behind the title", |world, before| at(world, true, FIRST, FIRST, before.seed)), Choose(Act::Continue), Wait(WAIT), Check("continue", |world, before| {
        at(world, false, FIRST, FIRST, before.seed);
        assert_eq!(world.resource::<Front>().glide, 1.0);
    })]);
    all.extend(leave());
    all.extend([
        Check("leave to the title", |world, before| {
            at(world, true, FIRST, FIRST, before.seed);
            first_is_whole(before);
        }),
        Choose(Act::Play),
        Choose(Act::NewHero(2)),
        Type("Ash"),
        Choose(Act::Create),
        Choose(Act::NewWorld(2)),
        Type("90001"),
        Choose(Act::Start),
        Wait(WAIT * 2),
        Check("a new hero in a new world", |world, before| {
            at(world, false, SECOND, SECOND, 90001);
            fresh(world);
            assert_eq!(save::hero_facts(&journey::hero_file(&before.root, 2)).name, "Ash");
            first_is_whole(before);
        }),
        Hold(KeyCode::KeyW, 200),
        Wait(10),
    ]);
    all.extend(leave());
    all.extend([
        Check("leave the new world", |world, before| {
            at(world, true, SECOND, SECOND, 90001);
            assert_eq!(journey::card(&before.root, Shelf::Worlds, 2).seed, 90001);
            assert!(journey::map_file(&before.root, 2).exists(), "what was seen is kept");
        }),
        // Friends are invited, and the door is closed again.
        Choose(Act::Continue),
        Wait(WAIT),
        Tap(KeyCode::Escape),
        Wait(20),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::Enter),
        Wait(40),
        Check("the world is open", |world, _| assert!(matches!(world.resource::<Line>(), Line::Open { .. }))),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::ArrowDown),
        Tap(KeyCode::Enter),
        Wait(40),
        Check("and closed again", |world, _| assert_eq!(*world.resource::<Line>(), Line::Shut)),
        Tap(KeyCode::Escape),
        Wait(20),
    ]);
    all.extend(leave());
    all.extend([
        Check("leave after inviting", |world, _| at(world, true, SECOND, SECOND, 90001)),
        // Nobody answers there, and one gives up.
        Choose(Act::Friend),
        Type("127.0.0.1:9"),
        Choose(Act::Connect),
        Wait(40),
        Check("on the way to a friend", |world, _| assert_eq!(world.resource::<Front>().page, Page::Reaching)),
        Choose(Act::Cancel),
        Wait(WAIT),
        Check("given up, and home", |world, before| {
            at(world, true, SECOND, SECOND, 90001);
            assert_eq!(*world.resource::<Line>(), Line::Shut);
            first_is_whole(before);
        }),
        Choose(Act::Play),
        Choose(Act::EraseHero(2)),
        Check("one press erases nothing", |_, before| assert!(journey::taken(&before.root, Shelf::Heroes, 2))),
        Choose(Act::EraseHero(2)),
        Wait(WAIT),
        Check("erase the other hero", |world, before| {
            at(world, true, FIRST, SECOND, 90001);
            assert!(!journey::taken(&before.root, Shelf::Heroes, 2) && before.root.join("erased-1/hero.ron").exists());
            first_is_whole(before);
        }),
        Choose(Act::Choose(1)),
        Choose(Act::EraseWorld(2)),
        Choose(Act::EraseWorld(2)),
        Wait(WAIT),
        Check("erase the world behind the title", |world, before| {
            at(world, true, FIRST, FIRST, before.seed);
            assert!(before.root.join("erased-2/world.ron").exists());
            first_is_whole(before);
        }),
        Choose(Act::EraseWorld(1)),
        Choose(Act::EraseWorld(1)),
        Wait(LONG),
        Check("erase the last world", |world, before| {
            at(world, true, FIRST, None, journey::FIRST_SEED);
            assert!(!journey::taken(&before.root, Shelf::Worlds, 1), "written again after it was erased");
            same(&kept(&before.root.join("erased-3/world.ron")), &before.world);
        }),
        Choose(Act::NewWorld(1)),
        Choose(Act::Start),
        Wait(WAIT * 2),
        Check("the first hero begins another world", |world, before| {
            let seed = journey::card(&before.root, Shelf::Worlds, 1).seed;
            at(world, false, FIRST, FIRST, seed);
            same(&kept(&journey::hero_file(&before.root, 1)), &before.hero);
            old_is_untouched(before);
        }),
    ]);
    all
}

/// The files of the game of old, which are only ever copied.
fn of_old(folder: &Path, top: bool, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if top && (["heroes", "worlds", "index.ron", "migrated.ron", "settings.ron"].contains(&name.as_str()) || name.starts_with("erased-")) {
            continue;
        }
        if path.is_dir() {
            of_old(&path, false, out);
        } else if let Ok(bytes) = fs::read(&path) {
            out.push((path, bytes));
        }
    }
}

pub fn install(app: &mut App, root: PathBuf) {
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None));
    let mut old = Vec::new();
    of_old(&root, true, &mut old);
    let (hero, world) = (kept(&journey::hero_file(&root, 1)), kept(&journey::world_file(&root, 1)));
    let seed = journey::card(&root, Shelf::Worlds, 1).seed;
    let before = Before { hero, world, seed, root, old };
    app.insert_resource(Walk { before, steps: steps(), down: Vec::new(), tries: 0 })
        .add_systems(PostStartup, move |mut commands: Commands, cameras: Query<Entity, With<Camera3d>>| {
            for camera in &cameras {
                commands.entity(camera).insert(bevy::camera::RenderTarget::from(target.clone()));
            }
        })
        .add_systems(PreUpdate, walk.before(InputSystems));
}

fn key(world: &mut World, code: KeyCode, logical: Key, state: ButtonState) {
    world.write_message(KeyboardInput { key_code: code, logical_key: logical, state, text: None, repeat: false, window: Entity::PLACEHOLDER });
}

/// The first arrow on the shortest way from one button to another.
fn towards(buttons: &[(Vec2, Vec2, Act)], from: usize, to: usize) -> KeyCode {
    let ways = [(KeyCode::ArrowUp, Vec2::Y), (KeyCode::ArrowDown, Vec2::NEG_Y), (KeyCode::ArrowLeft, Vec2::NEG_X), (KeyCode::ArrowRight, Vec2::X)];
    let (mut seen, mut next) = (vec![from], VecDeque::from([(from, None)]));
    while let Some((here, first)) = next.pop_front() {
        for (arrow, way) in ways {
            let (there, first) = (menu::next(buttons, here, way), first.unwrap_or(arrow));
            if there == to {
                return first;
            }
            if !seen.contains(&there) {
                seen.push(there);
                next.push_back((there, Some(first)));
            }
        }
    }
    panic!("no arrow leads to {:?}", buttons[to].2);
}

fn walk(world: &mut World) {
    world.resource_scope(|world, mut walk: Mut<Walk>| {
        let mut held = Vec::new();
        for (code, left) in std::mem::take(&mut walk.down) {
            if left == 0 { key(world, code, Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), ButtonState::Released) } else { held.push((code, left - 1)) }
        }
        walk.down = held;
        // One key after another.
        if !walk.down.is_empty() {
            return;
        }
        let press = |world: &mut World, walk: &mut Walk, code: KeyCode, logical: Key, frames: u32| {
            key(world, code, logical, ButtonState::Pressed);
            walk.down.push((code, frames));
        };
        let nothing = || Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
        match walk.steps.pop_front() {
            None => {
                println!("title: still standing");
                world.write_message(AppExit::Success);
            }
            Some(Step::Wait(frames)) => {
                if frames > 0 {
                    walk.steps.push_front(Step::Wait(frames - 1));
                }
            }
            Some(Step::Tap(code)) => press(world, &mut walk, code, nothing(), 1),
            Some(Step::Hold(code, frames)) => press(world, &mut walk, code, nothing(), frames),
            Some(Step::Type(text)) => {
                if let Some(first) = text.chars().next() {
                    press(world, &mut walk, KeyCode::F24, Key::Character(first.to_string().into()), 1);
                    walk.steps.push_front(Step::Type(&text[first.len_utf8()..]));
                }
            }
            Some(Step::Choose(act)) => {
                let front = world.resource::<Front>();
                let buttons = sheet(front, Some(*world.resource::<Open>())).buttons;
                let to = buttons.iter().position(|(.., other)| *other == act).unwrap_or_else(|| panic!("{act:?} is not on {:?}", front.page));
                let code = if front.focus == to { KeyCode::Enter } else { towards(&buttons, front.focus, to) };
                walk.tries += 1;
                assert!(walk.tries < 40, "cannot reach {act:?}");
                press(world, &mut walk, code, nothing(), 1);
                if code == KeyCode::Enter {
                    walk.tries = 0;
                    walk.steps.push_front(Step::Wait(3));
                } else {
                    walk.steps.push_front(Step::Choose(act));
                }
            }
            Some(Step::Check(what, check)) => {
                check(world, &walk.before);
                println!("title: {what}, as it should be");
            }
        }
    });
}
