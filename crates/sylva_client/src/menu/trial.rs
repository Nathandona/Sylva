//! The board of a trial, at a freed heart-tree: what makes it harder, the score that gives, the best
//! won here, and the button that calls the guardian.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Seen, action, button, frame, tab};
use crate::settings::Do;
use sylva_sim::group::NEAR;
use sylva_sim::trials::at_peace;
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

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    focus: CALL,
    closes: &[Do::Bag, Do::Reach],
    act,
    ..UNSAID
};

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

/// What the board knows, from who stands where.
fn here(seen: &Seen) -> Here {
    let site = seen.place.0.around(seen.body.at);
    let others = || seen.heroes.iter().map(|hero| (hero.body, hero.vitals));
    Here {
        best: seen.regions.best.get(&(site.id.x, site.id.y)).copied().unwrap_or(0),
        quiet: seen.trials.running.is_none() && at_peace(site.heart_tree, others(), []),
        company: others().filter(|(body, vitals)| !vitals.is_down() && body.at.distance(site.heart_tree) <= NEAR).count() > 1,
    }
}

fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen) {
    laid(out, menu, here(seen));
}

/// The whole board, for what is known of the tree.
fn laid(out: &mut Sheet<Act>, menu: &Menu, here: Here) {
    let Frame { width, high, right, .. } = frame(out, WIDE, HIGH);
    let top = out.header(width, high, "Trial");
    action(out, right, high, 50.0, "Close", Act::Close);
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

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Harden(hardship) => menu.trial = chosen(menu.trial ^ hardship.bit()),
        Act::Call => {
            let mask = menu.trial;
            hands.wish(|intent, _| intent.trial = Some(mask));
            menu.go(None);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::board::assert_spaced;

    #[test]
    fn the_board_of_a_trial_fits_whatever_is_chosen() {
        for (mask, company, quiet) in (0..=u8::MAX).flat_map(|mask| [(mask, false, true), (mask, true, false)]) {
            for focus in [0, 1, 6, 8, trial::CALL] {
                let menu = Menu { page: Some(Page::Trial), trial: mask, focus, ..default() };
                let here = trial::Here { best: mask % 21, quiet, company };
                let mut sheet = Sheet::default();
                laid(&mut sheet, &menu, here);
                assert_spaced(&sheet, &format!("trial {mask}, {focus}"));
            }
        }
    }
}
