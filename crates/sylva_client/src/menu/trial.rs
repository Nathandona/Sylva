//! The board of a trial, at a freed heart-tree: what makes it harder, the score that gives, the best
//! won here, and the button that calls the guardian.

use super::{Act, Menu, Seen, button, tab};
use crate::{
    board::{BETWEEN, BUTTON, CAPS, GAP, GROUP, HEADER, LINE, MARGIN, Sheet},
    letters, words,
};
use sylva_sim::trials::{Hardship, MOST, chosen, score};
use sylva_worldgen::Mat;

pub const WIDE: f32 = 320.0;
/// Four rows of hardships, what the pointed one means, the score, the reward, and the call.
pub const HIGH: f32 = HEADER + 4.0 * BUTTON + 3.0 * GAP + GROUP + CAPS + GROUP + CAPS + LINE + GROUP + BUTTON + MARGIN;
/// The buttons before the hardships: the one that closes.
const BEFORE: usize = 1;
/// The button that calls the guardian, where one starts.
pub const CALL: usize = BEFORE + 8;

/// What the board knows of the tree and of who stands there.
#[derive(Clone, Copy, Default)]
pub struct Here {
    /// The best score won at this tree.
    pub best: u8,
    /// Nobody near is in a fight, and no trial is being fought.
    pub quiet: bool,
    /// Another hero stands by: going without help means something.
    pub company: bool,
}

pub fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen, top: f32) {
    let here = seen.trial;
    let (left, right) = (MARGIN - WIDE / 2.0, WIDE / 2.0 - MARGIN);
    let half = (right - left - BETWEEN) / 2.0;
    let mask = chosen(menu.trial) & if here.company { u8::MAX } else { !Hardship::NoHelp.bit() };
    let open = |hardship| match hardship {
        Hardship::NoHelp => here.company,
        Hardship::OneFlask => mask & Hardship::Thirst.bit() == 0,
        _ => true,
    };
    for (i, hardship) in Hardship::ALL.into_iter().enumerate() {
        let at = bevy::math::Vec2::new(left + half / 2.0 + (i / 4) as f32 * (half + BETWEEN), top - BUTTON / 2.0 - (i % 4) as f32 * (BUTTON + GAP));
        let label = format!("{}  +{}", words::hardship(hardship)[0], hardship.points());
        let act = if open(hardship) { Act::Harden(hardship) } else { Act::Look };
        tab(out, at, bevy::math::Vec2::new(half, BUTTON), &label, mask & hardship.bit() != 0, act);
    }
    let mut y = top - 4.0 * BUTTON - 3.0 * GAP - GROUP - CAPS;
    if let Some(hardship) = menu.focus.checked_sub(BEFORE).and_then(|i| Hardship::ALL.get(i).copied()) {
        out.text(left, y, 1.0, Mat::SilkDim, words::hardship(hardship)[1]);
    }
    y -= GROUP + CAPS;
    let worth = score(mask);
    out.text(left, y, 1.0, Mat::Gold, format!("Score {worth} of {MOST}"));
    let best = if here.best == 0 { "Not yet won here".into() } else { format!("Best here: {}", here.best) };
    out.text(right - letters::width(&best) as f32, y, 1.0, Mat::SilkDim, best);
    y -= LINE;
    out.text(left, y, 1.0, Mat::Silk, words::trial_prize(worth, here.best));
    let row = MARGIN + BUTTON / 2.0 - HIGH / 2.0;
    let (label, act) = if here.quiet { ("Call the guardian", Act::Call) } else { ("Not while anyone is fighting", Act::Look) };
    button(out, bevy::math::Vec2::new(0.0, row), bevy::math::Vec2::new(right - left, BUTTON), label, act);
}
