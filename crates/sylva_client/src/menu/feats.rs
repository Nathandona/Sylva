//! Mastery: what was done with each weapon, and the changes to choose from.

use super::{UNSAID, Act, Board, Frame, Hands, Menu, Page, Seen, action, frame, tab};
use crate::board::{BETWEEN, BUTTON, CAPS, GAP, GROUP, HEADER, MARGIN, Sheet};
use crate::{letters, words};
use bevy::prelude::*;
use sylva_sim::arms::Weapon;
use sylva_sim::mastery::{Feat, Mastery, Perk};
use sylva_worldgen::Mat;

pub(super) const BOARD: Board = Board {
    wide: WIDE,
    lay,
    act,
    ..UNSAID
};

const WIDE: f32 = 440.0;
/// The header, the three weapons, four feats of two lines each, and a line of help.
const FEATS_HIGH: f32 = HEADER + BUTTON + GROUP + 4.0 * (CAPS + BETWEEN + BUTTON) + 3.0 * GROUP + GROUP + CAPS + MARGIN;

fn lay(out: &mut Sheet<Act>, menu: &Menu, seen: &Seen) {
    let Frame { width, high, left, right, low, inner } = frame(out, WIDE, FEATS_HIGH);
    let top = out.header(width, high, "Feats");
    action(out, right, high, 50.0, "Back", Act::Go(Page::Pause));
    let third = (inner - 2.0 * GAP) / 3.0;
    let shown = Weapon::HELD[menu.tab.min(2)];
    for (i, weapon) in Weapon::HELD.into_iter().enumerate() {
        let at = Vec2::new(left + third / 2.0 + i as f32 * (third + GAP), top - BUTTON / 2.0);
        let name = ["Staff", "Daggers", "Sword and shield"][i];
        tab(out, at, Vec2::new(third, BUTTON), name, weapon == shown, Act::Tab(i));
    }
    let mut y = top - BUTTON - GROUP;
    let half = (inner - BETWEEN) / 2.0;
    let none = Mastery::default();
    let mastery = seen.mastery.unwrap_or(&none);
    for feat in Feat::of(shown) {
        out.text(left, y - CAPS, 1.0, Mat::Silk, words::feat(feat));
        let (far, asks) = mastery.progress(feat);
        let progress = if mastery.has_done(feat) {
            "done".to_string()
        } else if asks == 1 {
            "not yet".to_string()
        } else {
            format!("{far} of {asks}")
        };
        out.text(right - letters::width(&progress) as f32, y - CAPS, 1.0, Mat::SilkDim, progress);
        for (i, perk) in Perk::of(feat).into_iter().enumerate() {
            let at = Vec2::new(left + half / 2.0 + i as f32 * (half + BETWEEN), y - CAPS - BETWEEN - BUTTON / 2.0);
            let pick = i as u8 + 1;
            let taken = mastery.pick(feat) == pick;
            let act = if mastery.has_done(feat) { Act::Pick(feat as u8, if taken { 0 } else { pick }) } else { Act::Look };
            tab(out, at, Vec2::new(half, BUTTON), words::perk(perk), taken, act);
        }
        y -= CAPS + BETWEEN + BUTTON + GROUP;
    }
    if !seen.at_root {
        out.centred(0.0, low, 1.0, Mat::SilkDim, "A choice is only changed at a heart-tree.");
    }
}

fn act(act: Act, _: f32, menu: &mut Menu, hands: &mut Hands) {
    match act {
        Act::Tab(tab) => menu.tab = tab,
        Act::Pick(feat, pick) => hands.wish(|intent, _| intent.choose = Some((feat, pick))),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use super::super::fixture::Fixture;
    use crate::board::assert_spaced;
    use sylva_sim::arms::Arms;
    use sylva_sim::mastery::Mastery;

    #[test]
    fn every_weapon_has_a_page_of_feats_that_fits() {
        let fixture = Fixture::new();
        let arms = Arms::hero();
        let mut mastery = Mastery::default();
        mastery.done = 0b1010_1010_1010;
        mastery.picks = [1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2];
        for tab in 0..Weapon::HELD.len() {
            for mastery in [None, Some(&mastery)] {
                let menu = Menu { page: Some(Page::Feats), tab, ..default() };
                let sheet = sheet(&menu, Page::Feats, &Seen { mastery, ..fixture.seen(&arms, true, false) });
                assert_spaced(&sheet, &format!("feats of {tab}"));
                assert_eq!(sheet.buttons.len(), 1 + 3 + 8);
                // The words of a change stay on its button.
                for (i, perk) in Feat::of(Weapon::HELD[tab]).flat_map(Perk::of).enumerate() {
                    let wide = sheet.buttons[4 + i].1.x;
                    assert!(letters::width(words::perk(perk)) as f32 + 2.0 * GAP <= wide, "{} on {wide}", words::perk(perk));
                }
            }
        }
    }
}
