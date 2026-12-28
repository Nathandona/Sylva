//! What this window does as host or as guest: opening its world to friends, setting out for a
//! friend's and coming home, all without closing the game. A guest writes their own hero and never
//! a world.

pub mod check;

use crate::{
    Me,
    chart::Chart,
    journey::{self, AtTitle, Open},
    menu::{self, Menu},
    notice::{Notice, Notices, Tag},
    save, title, words,
};
use bevy::prelude::*;
use sylva_net::{Guest, Identity, Line, Loss, Visiting, Where};
use std::net::{IpAddr, SocketAddr};
use sylva_sim::{Place, Player, wild::Quiet};

/// Seconds a guest goes on trying after the line was lost, and between two tries.
const PATIENCE: f32 = 30.0;
const TRY_AGAIN: f32 = 2.0;

/// Where a friend's world is, from what was typed: an address, with or without a port, or a code.
pub fn way(typed: &str) -> Option<Where> {
    let typed = typed.trim();
    if let Ok(address) = typed.parse::<SocketAddr>() {
        return Some(Where::Direct(address));
    }
    if let Ok(ip) = typed.parse::<IpAddr>() {
        return Some(Where::Direct((ip, sylva_net::PORT).into()));
    }
    (!typed.is_empty()).then(|| Where::Code(typed.into()))
}

/// What a board asked for, done between two frames with the whole world at hand.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Set out for a friend's world with the hero in this slot.
    Join { hero: Option<usize>, to: Where },
    /// Give up, or leave a friend's world.
    GoHome,
    /// Open this world to friends, and close it again.
    Invite,
    Shut,
}

/// A visit that is under way.
#[derive(Clone, Debug)]
struct Visit {
    to: Where,
    hero: Option<usize>,
    /// Was let in, at some time.
    arrived: bool,
    /// Seconds left of trying again, and until the next try.
    again: Option<(f32, f32)>,
}

#[derive(Resource, Default)]
pub struct Session {
    pub ask: Option<Ask>,
    visit: Option<Visit>,
    /// The others who are here, to tell when one comes or goes.
    friends: Vec<(u64, String)>,
}

impl Session {
    /// A window that was started to join.
    pub fn asking(ask: Ask) -> Session {
        Session { ask: Some(ask), ..default() }
    }

    /// Whether this window is on its way to a friend's world or in one.
    pub fn away(&self) -> bool {
        self.visit.is_some()
    }
}

pub struct CoopPlugin;

impl Plugin for CoopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Session>()
            .add_systems(PreUpdate, rest.after(menu::MenuSystems))
            .add_systems(Last, (tend, friends, quit.run_if(on_message::<AppExit>)).chain());
    }
}

/// The last held direction must not keep a hero walking through an open bag.
fn rest(menu: Res<Menu>, me: Res<Me>, mut heroes: Query<(&Player, &mut sylva_sim::Intent)>) {
    if !menu.is_open() {
        return;
    }
    if let Some((_, mut key)) = heroes.iter_mut().find(|(player, _)| **player == me.0) {
        key.walk = Vec2::ZERO;
        key.run = false;
        key.heavy_held = false;
        key.jump_held = false;
        key.face = None;
    }
}

/// Leaves this window's own world behind, and asks to be let into another.
fn set_out(world: &mut World, hero: Option<usize>, to: Where) {
    let seed = world.resource::<Place>().0.terrain.seed;
    let file = journey::root().zip(hero).map(|(root, slot)| journey::hero_file(&root, slot));
    journey::clear(world, seed);
    let brings = file.as_deref().map(save::visitor).unwrap_or_default();
    save::visit(world, file);
    if let Some((root, slot)) = journey::root().zip(hero)
        && let Err(error) = journey::visit(&root, Some(slot), None)
    {
        warn!("could not note who is played: {error}");
    }
    world.insert_resource(brings);
    world.insert_resource(Me(Player(u8::MAX)));
    world.insert_resource(Open { hero, world: None, seed });
    if let Err(error) = sylva_net::join(world, to) {
        warn!("could not set out: {error}");
        world.insert_resource(Line::Lost(Loss::NoAnswer));
    }
}

/// The friend's world is known: its land is laid under those who are already there.
fn arrive(world: &mut World) {
    let seed = world.resource::<Place>().0.terrain.seed;
    world.resource_mut::<Open>().seed = seed;
    journey::land(world, seed);
    journey::built(world);
    world.resource_mut::<Chart>().open(None);
    world.resource_mut::<Menu>().forget();
    if world.contains_resource::<AtTitle>() {
        title::enter(world);
    }
}

/// Back to one's own title screen, with what was won.
fn go_home(world: &mut World, said: Option<&'static str>) {
    save::keep_now(world);
    sylva_net::close(world);
    let hero = world.resource_mut::<Session>().visit.take().and_then(|visit| visit.hero);
    world.resource_mut::<Session>().friends.clear();
    let root = journey::root();
    let (last, land) = root.as_deref().map_or((None, None), journey::last);
    let seed = root.as_deref().zip(land).map_or(journey::FIRST_SEED, |(root, slot)| journey::card(root, journey::Shelf::Worlds, slot).seed);
    world.insert_resource(AtTitle);
    world.insert_resource(Quiet);
    journey::reset(world, Open { hero: hero.or(last), world: land, seed });
    title::back(world, said);
}

fn tend(world: &mut World) {
    let ask = world.resource_mut::<Session>().ask.take();
    match ask {
        Some(Ask::Join { hero, to }) => {
            // What one did at home is written before anything goes.
            if !world.contains_resource::<AtTitle>() {
                save::keep_now(world);
            }
            sylva_net::close(world);
            world.resource_mut::<Session>().visit = Some(Visit { to: to.clone(), hero, arrived: false, again: None });
            set_out(world, hero, to);
        }
        Some(Ask::GoHome) => go_home(world, None),
        Some(Ask::Invite) => {
            if matches!(world.resource::<Line>(), Line::Shut | Line::Lost(_))
                && let Err(error) = sylva_net::host(world, None)
            {
                warn!("could not open the world: {error}");
                world.resource_mut::<Menu>().door.failed = true;
            }
        }
        Some(Ask::Shut) => {
            sylva_net::close(world);
            save::keep_now(world);
        }
        None => {}
    }
    follow(world);
    door(world);
}

/// What the line says of a visit.
fn follow(world: &mut World) {
    let Some(mut visit) = world.resource::<Session>().visit.clone() else { return };
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.1);
    let line = world.resource::<Line>().clone();
    let mut set_out_again = false;
    if let Some((left, wait)) = &mut visit.again {
        *left -= dt;
        *wait -= dt;
    }
    match line {
        Line::Joined if world.contains_resource::<Visiting>() && (!visit.arrived || visit.again.is_some()) => {
            visit.arrived = true;
            visit.again = None;
            world.resource_mut::<Session>().visit = Some(visit);
            arrive(world);
            return;
        }
        Line::Lost(loss) => {
            if visit.again.is_none() && visit.arrived && loss == Loss::Cut {
                save::keep_now(world);
                visit.again = Some((PATIENCE, TRY_AGAIN));
                world.resource_mut::<Menu>().go(Some(menu::Page::Lost));
            }
            match visit.again {
                Some((left, _)) if left <= 0.0 => return go_home(world, Some(words::lost(Loss::Cut))),
                Some((_, wait)) => set_out_again = wait <= 0.0,
                None => return go_home(world, Some(words::lost(loss))),
            }
        }
        // Still asking when the patience ran out.
        _ if visit.again.is_some_and(|(left, _)| left <= 0.0) => return go_home(world, Some(words::lost(Loss::Cut))),
        _ => {}
    }
    if set_out_again {
        visit.again = visit.again.map(|(left, _)| (left, TRY_AGAIN));
        set_out(world, visit.hero, visit.to.clone());
        world.resource_mut::<Menu>().go(Some(menu::Page::Lost));
    }
    world.resource_mut::<Session>().visit = Some(visit);
}

/// What the board that invites friends shows.
fn door(world: &mut World) {
    let line = world.resource::<Line>().clone();
    let guest = world.contains_resource::<Guest>() || world.resource::<Session>().away();
    let friends: Vec<String> = world.resource::<Session>().friends.iter().map(|(_, name)| name.clone()).collect();
    let mut menu = world.resource_mut::<Menu>();
    let mut door = menu.door.clone();
    (door.guest, door.friends) = (guest, friends);
    match line {
        Line::Open { code, port } => {
            if !door.open {
                door.address = sylva_net::at_home().map(|at| if port == sylva_net::PORT { at.to_string() } else { format!("{at}:{port}") });
            }
            (door.open, door.code, door.failed) = (true, code, false);
        }
        _ => (door.open, door.code, door.address) = (false, None, None),
    }
    if menu.door != door {
        menu.door = door;
    }
}

/// A word when a friend comes, and when one goes.
fn friends(me: Res<Me>, title: Option<Res<AtTitle>>, heroes: Query<(&Player, &Identity)>, mut session: ResMut<Session>, mut notices: ResMut<Notices>) {
    if title.is_some() || me.0.0 == u8::MAX {
        return;
    }
    let mut here: Vec<(u64, String)> = heroes.iter().filter(|(player, _)| **player != me.0).map(|(_, who)| (who.id, who.name.clone())).collect();
    here.sort_unstable();
    if here == session.friends {
        return;
    }
    for (id, name) in &here {
        if session.friends.iter().all(|(other, _)| other != id) {
            notices.waiting.push_back(Notice::Friend(Tag::new(name), true));
        }
    }
    for (id, name) in &session.friends {
        if here.iter().all(|(other, _)| other != id) {
            notices.waiting.push_back(Notice::Friend(Tag::new(name), false));
        }
    }
    session.friends = here;
}

/// Whoever closes the game says goodbye, so that nobody waits for them, and writes what is theirs.
/// A guest writes before the line is closed, a host after: its guests' part is noted then.
fn quit(world: &mut World) {
    let kept = !world.contains_resource::<AtTitle>();
    let guest = world.contains_resource::<Guest>();
    if kept && guest {
        save::keep_now(world);
    }
    sylva_net::close(world);
    if kept && !guest {
        save::keep_now(world);
        world.resource_mut::<Chart>().flush();
    }
}

/// A real guest view, including the first exchange of the seed and the conversion from server
/// entities to the ones that own the drawn limbs.
pub fn picture(app: &mut App) {
    use bevy::{render::view::screenshot::{Screenshot, save_to_disk}, time::TimeUpdateStrategy};
    use sylva_sim::Body;
    let (server, port) = sylva_net::check::server();
    app.insert_non_send(server)
        .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(PostStartup, move |mut session: ResMut<Session>| {
            session.ask = Some(Ask::Join { hero: None, to: Where::Direct(([127, 0, 0, 1], port).into()) });
        })
        .add_systems(First, |mut server: NonSendMut<App>| {
            server.update();
            let world = server.world_mut();
            let mut heroes = world.query::<(&Player, &mut Body)>();
            if heroes.iter(world).count() == 2 {
                let at = world.resource::<Place>().0.home().steps[0].at;
                for (player, mut body) in heroes.iter_mut(world) {
                    let side = if player.0 == 0 { 1.5 } else { 0.0 };
                    body.at = at + Vec3::new(side, 0.0, 2.0 - side * 0.5);
                    body.before = body.at;
                }
            }
        })
        .add_systems(Update, |mut commands: Commands, capture: Res<crate::capture::Capture>,
            heroes: Query<(), With<crate::hero::Hero>>, mut frame: Local<u32>, mut exit: MessageWriter<AppExit>| {
            if heroes.iter().count() != 2 { return }
            *frame += 1;
            let file = capture.folder.join("coop.png");
            if *frame == 1 { let _ = std::fs::remove_file(&file); }
            if *frame == 100 {
                commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(file.clone()));
            }
            // It is written from another thread: not before it is there.
            if *frame > 125 && (file.exists() || *frame > 1000) { exit.write(AppExit::Success); }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_or_a_code() {
        assert_eq!(way(" 192.168.1.20 "), Some(Where::Direct("192.168.1.20:47631".parse().unwrap())));
        assert_eq!(way("10.0.0.3:5000"), Some(Where::Direct("10.0.0.3:5000".parse().unwrap())));
        assert_eq!(way("KMPT-7QXA"), Some(Where::Code("KMPT-7QXA".into())));
        assert_eq!(way("  "), None);
    }
}
