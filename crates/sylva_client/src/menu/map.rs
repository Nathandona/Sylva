//! What was seen of the world, and the way to other heart-trees.

use super::{UNSAID, Act, Board, Drawing, Frame, Hands, Menu, Seen, action, frame};
use crate::board::{BETWEEN, CAPS, GAP, HEADER, LINE, MARGIN, PLAIN, Sheet, What};
use crate::settings::Do;
use crate::chart::{Chart, Known, Sign, WINDOW, ZOOMS, facing, places, trees};
use crate::{chart, letters, words};
use bevy::prelude::*;
use sylva_sim::Body;
use sylva_sim::arms::Seeds;
use sylva_sim::fight::Vitals;
use sylva_sim::region::Regions;
use sylva_sim::ending::progress;
use sylva_sim::wild;
use sylva_worldgen::{Mat, RegionId, World};

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    ready,
    closes: &[Do::Map],
    keys,
    act,
    ..UNSAID
};

const WIDE: f32 = WINDOW.x + 2.0 + 2.0 * MARGIN;
/// Buttons of the map before its heart-trees.
const TREES: usize = 3;

/// All that the map shows, in points from the middle of the board.
#[derive(Default, Clone)]
pub(super) struct Map {
    pub(super) picture: u32,
    pub(super) trees: Vec<(RegionId, Vec2, Known)>,
    /// Friends, the hero, and where they were beaten.
    pub(super) signs: Vec<(Sign, Vec2)>,
    /// The names of friends, by their signs.
    pub(super) tags: Vec<(String, Vec2)>,
    /// The region the hero is in, and whether they can leave for another one.
    pub(super) here: RegionId,
    pub(super) may: bool,
    /// Names of the regions, and metres to their heart-tree, in the order of `trees`.
    pub(super) names: Vec<(&'static str, f32)>,
    /// What is told of each, in the same order (`words::about`).
    pub(super) about: Vec<Vec<(bool, String)>>,
    pub(super) widest: bool,
    pub(super) closest: bool,
}

/// Where the map is on its board.
const MAP: Vec2 = Vec2::new(0.0, (MARGIN - HEADER) / 2.0);

/// Half the space a tree and a smaller sign need on the map.
const TREE_ROOM: f32 = 11.0;

const SIGN_ROOM: f32 = 8.0;

/// How far a crowded sign can move, in gaps between cells.
const STEPS_ASIDE: i32 = 6;

/// Keep the arrow on the hero. At a heart-tree the signs can be almost on top of one
/// another. Try the nearest free spot within one sign, never across the map.
fn pin(taken: &mut Vec<(Vec2, f32)>, at: Vec2, room: f32) -> Vec2 {
    let clear = |p: Vec2| {
        ((p - MAP).abs() + room).cmplt(WINDOW / 2.0).all()
            && taken.iter().all(|(other, size)| (p - *other).abs().max_element() >= room + size)
    };
    let mut spot = at.round();
    if !clear(spot) {
        let ways = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::ONE, -Vec2::ONE, Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0)];
        if let Some(free) = (1..=STEPS_ASIDE).flat_map(|i| ways.map(|way| spot + way * (i as f32 * GAP))).find(|p| clear(*p)) {
            spot = free;
        }
    }
    taken.push((spot, room));
    spot
}

fn read(chart: &Chart, place: &World, regions: &Regions, hero: (&Body, &Vitals), found: Seeds, friends: &[(Vec3, String)]) -> Map {
    let (body, vitals) = hero;
    let (at, scale) = (body.at.xz(), ZOOMS[chart.zoom]);
    // On the ground as it is drawn, the hero's being in the middle.
    let level = chart.lift(place.terrain, at);
    let to_board = |p: Vec2| MAP + chart::flat(p, at, scale) + Vec2::Y * (chart.lift(place.terrain, p) - level);
    let reach = WINDOW.length() * 0.75 * scale;
    let inside = |p: &Vec2| ((*p - MAP).abs() * 2.0 + 20.0).cmplt(WINDOW).all();
    let known: Vec<_> = trees(&place.terrain, regions, chart, at, reach).into_iter().filter(|(_, heart, _)| inside(&to_board(*heart))).collect();
    let mut signs: Vec<(Sign, Vec2)> = friends.iter().map(|(friend, _)| (Sign::Friend, friend.xz())).collect();
    signs.extend(chart.fell.map(|fell| (Sign::Fell, fell.xz())));
    signs.extend(places(&place.terrain, regions, chart, at, reach).into_iter().map(|spot| (spot.sign, spot.at.xz())));
    signs.push((facing(body.yaw), at));
    // Once the first planting has told where it lies, the First Tree is on the edge of any map.
    let first = place.terrain.first_tree();
    let tree = to_board(place.terrain.heart(first));
    let mut edge = None;
    if progress(regions, first).planted > 0 && !inside(&tree) {
        let way = tree - MAP;
        let share = ((WINDOW / 2.0 - 13.0) / way.abs().max(Vec2::splat(1.0))).min_element();
        edge = Some((Sign::Tree, MAP + way * share));
    }
    let mut taken = vec![(MAP, SIGN_ROOM)];
    let tags = friends.iter().map(|(friend, name)| (name.clone(), to_board(friend.xz()))).filter(|(_, p)| inside(p)).collect();
    Map {
        tags,
        picture: chart.count,
        names: known.iter().map(|(id, heart, _)| (words::land(place.terrain.character(*id)), heart.distance(at))).collect(),
        about: known.iter().map(|(id, ..)| words::about(&place.terrain, regions, found, *id)).collect(),
        trees: known.into_iter().map(|(id, heart, known)| (id, pin(&mut taken, to_board(heart), TREE_ROOM), known)).collect(),
        signs: signs.into_iter().map(|(sign, p)| (sign, if let Sign::Hero(_) = sign { MAP } else { to_board(p) })).chain(edge).filter(|(_, p)| inside(p)).map(|(sign, p)| {
            let at = match sign {
                Sign::Hero(_) => MAP,
                Sign::Tree => pin(&mut taken, p, TREE_ROOM),
                _ => pin(&mut taken, p, SIGN_ROOM),
            };
            (sign, at)
        }).collect(),
        here: place.around(body.at).id,
        may: wild::may_travel(place, regions, body, vitals),
        widest: chart.zoom + 1 == ZOOMS.len(),
        closest: chart.zoom == 0,
    }
}

fn lay(out: &mut Sheet<Act>, menu: &Menu, _: &Seen) {
    let Frame { width, high, right, .. } = frame(out, WIDE, HEADER + WINDOW.y + 2.0 + MARGIN);
    let map = &menu.map;
    out.header(width, high, "Map");
    let end = action(out, right, high, 50.0, "Close", Act::Close);
    let end = action(out, end, high, 24.0, "+", if map.closest { Act::Look } else { Act::Zoom(-1) });
    action(out, end, high, 24.0, "-", if map.widest { Act::Look } else { Act::Zoom(1) });
    out.add(MAP.x, MAP.y, 5.6, What::Slab(WINDOW + 2.0, Mat::LacquerLit));
    out.add(MAP.x, MAP.y, 5.72, What::Slab(WINDOW, Mat::Lacquer));
    out.add(MAP.x, MAP.y, 6.25, What::Map(map.picture));
    for (id, at, known) in &map.trees {
        out.add(at.x, at.y, 10.0, match known {
            Known::Afar => What::Sign(Sign::Afar, 1.6),
            Known::Reached => What::Sign(Sign::Tree, 1.6),
            Known::Planted(seed) => What::Kept(*seed, 21.0),
        });
        out.buttons.push((*at, Vec2::splat(24.0), Act::Travel(*id)));
    }
    for (i, (sign, at)) in map.signs.iter().enumerate() {
        out.add(at.x, at.y, 13.0 + i as f32 * 0.1, What::Sign(*sign, 1.4));
    }
    for (name, at) in &map.tags {
        let (wide, y) = (letters::width(name) as f32, at.y + SIGN_ROOM + 4.0);
        out.add(at.x, y, 14.0, What::Card(Vec2::new(wide + 2.0 * BETWEEN, CAPS + 2.0 * GAP), Mat::Lacquer, PLAIN));
        // Above its own card, where `centred` would hide it under.
        out.add((at.x - wide / 2.0).round(), (y - CAPS / 2.0).round(), 15.0, What::Text(name.clone(), 1.0, Mat::Silk));
    }
    let chosen = menu.focus.checked_sub(TREES).filter(|i| *i < map.trees.len());
    if let Some(((id, at, known), (name, far))) = chosen.and_then(|i| map.trees.get(i).zip(map.names.get(i))) {
        // A card beside the tree: its land, what it holds, and whether one can go.
        let mut lines = vec![(Mat::Silk, format!("{name}, {:.0} m", (far / 10.0).round() * 10.0))];
        lines.extend(chosen.and_then(|i| map.about.get(i)).into_iter().flatten().map(|(dim, says)| (if *dim { Mat::SilkDim } else { Mat::Silk }, says.clone())));
        match known {
            _ if *id == map.here => lines[0].1 = format!("{name}, you are here"),
            Known::Afar => {}
            _ if map.may => lines.push((Mat::Gold, "Click to travel there.".into())),
            _ => lines.push((Mat::SilkDim, "Rest at a heart-tree to travel.".into())),
        }
        let wide = lines.iter().map(|(_, says)| letters::width(says)).max().unwrap_or(0) as f32;
        let card = Vec2::new(wide + 2.0 * (BETWEEN + 2.0), CAPS + (lines.len() - 1) as f32 * LINE + 2.0 * (BETWEEN + 2.0));
        // Above the tree, or under it where the map ends.
        let room = (WINDOW - card) / 2.0 - GAP;
        let up = card.y / 2.0 + 16.0;
        let y = if at.y + up > MAP.y + room.y { at.y - up } else { at.y + up };
        let middle = (Vec2::new(at.x, y) - MAP).clamp(-room, room).round() + MAP;
        out.add(middle.x, middle.y, 18.0, What::Card(card, Mat::Lacquer, PLAIN));
        for (i, (mat, says)) in lines.into_iter().enumerate() {
            out.add((middle.x - wide / 2.0).round(), (middle.y + card.y / 2.0 - BETWEEN - 1.0 - CAPS).round() - i as f32 * LINE, 19.0, What::Text(says, 1.0, mat));
        }
    }
}

/// Draws the land, and reads what stands on it.
fn ready(menu: &mut Menu, seen: &Seen, drawing: &mut Drawing) {
    drawing.chart.draw(seen.place.0.terrain, seen.body.at.xz(), &mut drawing.carved, &mut drawing.meshes);
    let friends: Vec<(Vec3, String)> = seen.heroes.iter().filter(|hero| hero.player != seen.me).map(|hero| (hero.body.at, hero.who.map_or_else(String::new, |who| who.name.clone()))).collect();
    let map = read(&drawing.chart, &seen.place.0, seen.regions, (seen.body, seen.vitals), seen.arms.found, &friends);
    menu.leads = if map.may { map.trees.iter().filter(|(id, _, known)| *known != Known::Afar && *id != map.here).map(|(id, ..)| *id).collect() } else { Vec::new() };
    menu.map = map;
}

/// The wheel comes closer or goes further.
fn keys(_: &mut Menu, hands: &Hands, chosen: &mut Option<Act>) {
    if hands.wheel.delta.y != 0.0 {
        *chosen = Some(Act::Zoom(if hands.wheel.delta.y > 0.0 { -1 } else { 1 }));
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Zoom(way) => hands.chart.zoom = hands.chart.zoom.saturating_add_signed(way as isize).min(ZOOMS.len() - 1),
        Act::Travel(to) => {
            if menu.leads.contains(&to) {
                hands.wish(|intent, _| intent.travel = Some(to));
                menu.go(None);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use super::super::fixture::Fixture;
    use crate::board::assert_spaced;

    #[test]
    fn the_hero_and_nearby_places_leave_the_tree_visible() {
        let mut taken = vec![(MAP, SIGN_ROOM)];
        pin(&mut taken, MAP, TREE_ROOM);
        for _ in 0..4 {
            pin(&mut taken, MAP, SIGN_ROOM);
        }
        for (i, (at, room)) in taken.iter().enumerate() {
            for (other, size) in &taken[..i] {
                assert!((*at - *other).abs().max_element() >= room + size);
            }
        }
    }

    /// Every region of many worlds, known or not, has a sheet that fits under the map.
    #[test]
    fn what_is_told_of_every_region_fits() {
        let fixture = Fixture::new();
        let mut arms = Arms::hero();
        Seed::ALL.into_iter().for_each(|seed| arms.found.toggle(seed));
        let around = || (-3..=3).flat_map(|x| (-3..=3).map(move |y| RegionId::new(x, y))).chain((-4..=4).map(|y| RegionId::new(12, y)));
        for world in 0..30 {
            let terrain = sylva_worldgen::Terrain { seed: world };
            for told in [false, true] {
                let mut regions = Regions::default();
                if told {
                    around().for_each(|id| { regions.read.insert(id); });
                    around().filter(|id| id.x == 2).for_each(|id| { regions.hunted.insert(id); });
                    around().filter(|id| id.y == 2).for_each(|id| regions.plant(id, Seed::Gale));
                }
                for id in around().chain([terrain.first_tree()]) {
                    let name = (words::land(terrain.character(id)), 12340.0);
                    for (known, here, may) in [(Known::Afar, false, false), (Known::Planted(Seed::Bloom), true, true), (Known::Reached, false, true)] {
                        let map = Map { trees: vec![(id, Vec2::ZERO, known)], names: vec![name], about: vec![words::about(&terrain, &regions, arms.found, id)], here: if here { id } else { id + RegionId::X }, may, ..default() };
                        let menu = Menu { page: Some(Page::Map), focus: TREES, map: map.clone(), ..default() };
                        let sheet = sheet(&menu, Page::Map, &fixture.seen(&arms, false, false));
                        assert_spaced(&sheet, &format!("world {world}, {id}, {:?}", map.about));
                    }
                }
            }
        }
    }
}
