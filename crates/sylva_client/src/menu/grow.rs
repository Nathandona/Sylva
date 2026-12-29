//! What the heart-seed becomes.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, bag, button, frame};
use crate::board::{BETWEEN, BUTTON, CAPS, GAP, GROUP, Sheet, What};
use crate::settings::Do;
use crate::words;
use bevy::prelude::*;
use sylva_sim::arms::{Rank, Seed};
use sylva_worldgen::Mat;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    closes: &[Do::Bag, Do::Reach],
    act,
    ..UNSAID
};

const WIDE: f32 = 440.0;

// Five cards, the longest that a seed has to say, and the way to plant it.
fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen) {
    let Frame { width, high, left, right, low, inner } = frame(out, WIDE, 212.0);
    let top = out.header(width, high, if menu.giving { words::GIVE } else if menu.last { "What will the world become?" } else { "What will this forest become?" });
    let end = action(out, right, high, 50.0, "Close", Act::Close);
    if menu.triable {
        action(out, end, high, 50.0, "Trials", Act::Go(Page::Trial));
    }
    let found = |seed: Seed| seen.arms.found.has(seed);
    // The one that was chosen, or else the one that is pointed at. The first button closes.
    let shown = menu.sure.or(menu.focus.checked_sub(1 + menu.triable as usize).and_then(|i| Seed::ALL.get(i).copied())).unwrap_or(Seed::ALL.into_iter().find(|seed| found(*seed)).unwrap_or(Seed::Frost));
    let card = Vec2::new((inner - 4.0 * GAP) / 5.0, 60.0);
    for (i, seed) in Seed::ALL.into_iter().enumerate() {
        let at = Vec2::new(left + card.x / 2.0 + i as f32 * (card.x + GAP), top - card.y / 2.0);
        let rank = if menu.sure == Some(seed) { Rank::Rare } else { Rank::Worn };
        bag::cell(out, at, card, rank, if found(seed) { Act::Choose(seed) } else { Act::Look });
        out.add(at.x, at.y + 8.0, 14.0, if found(seed) { What::Kept(seed, 30.0) } else { What::Shade(seed, 30.0) });
        out.centred(at.x, at.y - 23.0, 1.0, Mat::Silk, if found(seed) { words::seed(seed) } else { "Unknown" });
    }
    let mut y = top - card.y - GROUP - CAPS;
    let (beside, room) = (left + 100.0, inner - 100.0);
    if found(shown) && menu.giving {
        let y = out.wrapped(left, y, inner, Mat::Silk, words::OFFER) - BETWEEN;
        out.wrapped(left, y, inner, Mat::Silk, &words::deeper(shown, seen.arms.seeds.trees(shown) + 1));
    } else if found(shown) && menu.last {
        // One law for the whole world, on top of what it does to this ground.
        out.text(left, y, 1.0, Mat::SilkDim, "Everywhere");
        out.wrapped(beside, y, room, Mat::Silk, words::law(shown));
    } else if found(shown) {
        for (name, says) in words::region(shown, seen.arms.seeds.trees(shown) + 1) {
            out.text(left, y, 1.0, Mat::SilkDim, name);
            y = out.wrapped(beside, y, room, Mat::Silk, &says) - BETWEEN;
        }
    } else {
        out.wrapped(left, y, inner, Mat::SilkDim, words::clue(shown));
    }
    let row = low + BUTTON / 2.0;
    match menu.sure {
        Some(seed) => {
            out.text(left, row - CAPS / 2.0, 1.0, Mat::SilkDim, "This cannot be undone. You keep your seed.");
            button(out, Vec2::new(right - 74.0, row), Vec2::new(148.0, BUTTON), &words::confirm_grow(seed, menu.giving), Act::Grow(seed));
        }
        None => {}
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        // On to the button that plants it.
        Act::Choose(seed) => (menu.sure, menu.focus) = (Some(seed), 1 + menu.triable as usize + Seed::ALL.len()),
        Act::Grow(seed) => {
            hands.wish(|intent, _| intent.grow = Some(seed));
            menu.go(None);
        }
        _ => {}
    }
}
