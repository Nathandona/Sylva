//! `sylva --monkey title`: plays the title screen from the first key to the last without a window,
//! with real files, and stops at the first thing that is not as it should be. It writes and erases
//! journeys, so it only runs on a folder that was given to it.

use super::*;
use bevy::{app::ScheduleRunnerPlugin, input::{ButtonState, InputSystems}, render::render_resource::TextureFormat, time::TimeUpdateStrategy};
use std::{collections::{BTreeMap, VecDeque}, fs, path::{Path, PathBuf}, time::Duration};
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
    save: Fields,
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

fn at(world: &mut World, title: bool, slot: Option<usize>, seed: i32) {
    assert_eq!(world.contains_resource::<AtTitle>(), title, "on the title screen");
    assert_eq!(*world.resource::<Open>(), Open { slot, seed });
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
    same(&kept(&journey::save_file(&before.root, 1)), &before.save);
}

fn steps() -> VecDeque<Step> {
    use Step::*;
    let leave = || [Tap(KeyCode::Escape), Wait(20), Tap(KeyCode::ArrowDown), Tap(KeyCode::ArrowDown), Tap(KeyCode::ArrowDown), Tap(KeyCode::ArrowDown), Tap(KeyCode::ArrowDown), Tap(KeyCode::Enter), Wait(WAIT)];
    let mut all = VecDeque::from([Wait(60), Check("the last journey is behind the title", |world, _| at(world, true, Some(1), 7)), Choose(Act::Continue), Wait(WAIT), Check("continue", |world, _| {
        at(world, false, Some(1), 7);
        assert_eq!(world.resource::<Front>().glide, 1.0);
    })]);
    all.extend(leave());
    all.extend([
        Check("leave to the title", |world, before| {
            at(world, true, Some(1), 7);
            first_is_whole(before);
        }),
        Choose(Act::New),
        Type("90001"),
        Choose(Act::Start),
        Wait(WAIT * 2),
        Check("a new journey", |world, before| {
            at(world, false, Some(2), 90001);
            fresh(world);
            first_is_whole(before);
        }),
        Hold(KeyCode::KeyW, 200),
        Wait(10),
    ]);
    all.extend(leave());
    all.extend([
        Check("leave the new journey", |world, before| {
            at(world, true, Some(2), 90001);
            assert_eq!(journey::seed(&before.root, 2), 90001);
            assert!(journey::map_file(&before.root, 2).exists(), "what was seen is kept");
        }),
        Choose(Act::Journeys),
        Choose(Act::Play(1)),
        Wait(WAIT),
        Check("back into the first journey", |world, before| {
            at(world, false, Some(1), 7);
            first_is_whole(before);
        }),
    ]);
    all.extend(leave());
    all.extend([
        Check("leave it again", |world, before| {
            at(world, true, Some(1), 7);
            first_is_whole(before);
        }),
        Choose(Act::Journeys),
        Choose(Act::Erase(2)),
        Check("one press erases nothing", |_, before| assert!(journey::taken(&before.root, 2))),
        Choose(Act::Erase(2)),
        Wait(WAIT),
        Check("erase the other journey", |world, before| {
            at(world, true, Some(1), 7);
            assert!(!journey::taken(&before.root, 2) && before.root.join("erased-1/journey.ron").exists());
            first_is_whole(before);
        }),
        Choose(Act::Erase(1)),
        Choose(Act::Erase(1)),
        Wait(LONG),
        Check("erase the journey behind the title", |world, before| {
            at(world, true, None, 7);
            assert!(!before.root.join("journey-1").exists(), "written again after it was erased");
            same(&kept(&before.root.join("erased-2/save.ron")), &before.save);
        }),
        Tap(KeyCode::Escape),
        Choose(Act::New),
        Choose(Act::Start),
        Wait(WAIT * 2),
        Check("begin again from nothing", |world, before| {
            let seed = journey::seed(&before.root, 1);
            at(world, false, Some(1), seed);
            fresh(world);
            for (file, bytes) in &before.old {
                assert!(fs::read(file).unwrap() == *bytes, "{} has changed", file.display());
            }
        }),
    ]);
    all
}

pub fn install(app: &mut App, root: PathBuf) {
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(64, 64, TextureFormat::Rgba8UnormSrgb, None));
    let old = ["save.ron", "map.ron"].map(|name| root.join(name)).into_iter().filter_map(|file| Some((file.clone(), fs::read(&file).ok()?))).collect();
    let before = Before { save: kept(&journey::save_file(&root, 1)), root, old };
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
                let buttons = sheet(front, world.resource::<Open>().slot).buttons;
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
