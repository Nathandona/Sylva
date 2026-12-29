//! The book of combinations, opened from the page of the tree: every name is there to be read,
//! and what was done only once it was, with who was there.

use bevy::prelude::*;
use sylva_sim::book::Combo;
use sylva_worldgen::Mat;

use super::{Act, Page, Seen, action};
use crate::{
    board::{BETWEEN, CAPS, GAP, LINE, MARGIN, Sheet, What},
    letters, words,
};

pub const WIDE: f32 = super::tree::WIDE;
pub const HIGH: f32 = super::tree::HIGH;
/// How far the words stand from the edges of their card.
const INSIDE: f32 = 8.0;
/// A card holds a name and two lines under it.
const CARD: f32 = 2.0 * INSIDE + CAPS + 2.0 * LINE;

/// Lays out the whole page. The only button is the way back.
pub(super) fn lay(out: &mut Sheet<Act>, seen: &Seen) {
    out.add(0.0, 0.0, 0.0, What::Wood(Vec2::new(WIDE, HIGH)));
    let top = out.header(WIDE, HIGH, "Combinations");
    action(out, WIDE / 2.0 - MARGIN, HIGH, 50.0, "Back", Act::Go(Page::Skills));
    let wide = (WIDE - 2.0 * MARGIN - BETWEEN) / 2.0;
    let rows = Combo::ALL.len().div_ceil(2);
    for (i, combo) in Combo::ALL.into_iter().enumerate() {
        let left = MARGIN - WIDE / 2.0 + (i / rows) as f32 * (wide + BETWEEN);
        let high = top - (i % rows) as f32 * (CARD + GAP);
        let names = seen.found.iter().find(|(found, _)| *found == combo).map(|(_, names)| names);
        let (lacquer, shade) = if names.is_some() { (Mat::LacquerLit, 1.0) } else { (Mat::LacquerLit, 0.7) };
        out.add(left + wide / 2.0, high - CARD / 2.0, 3.0, What::Card(Vec2::new(wide, CARD), lacquer, shade));
        let line = high - INSIDE - CAPS;
        let name = if names.is_some() { Mat::Silk } else { Mat::SilkDim };
        out.text(left + INSIDE, line, 1.0, name, words::combo(combo));
        if let Some(names) = names {
            out.text(left + INSIDE, line - LINE, 1.0, Mat::SilkDim, words::done(combo));
            out.text(left + INSIDE, line - 2.0 * LINE, 1.0, Mat::Gold, who(names, wide - 2.0 * INSIDE));
        }
    }
}

/// The line of who was there, cut to the card: long names give way to how many more there were.
fn who(names: &[String], wide: f32) -> String {
    let mut told = names.to_vec();
    let mut line = words::with(&told);
    while letters::width(&line) as f32 > wide && told.len() > 1 {
        told.pop();
        line = words::with(&told);
        let more = names.len() - told.len();
        line = format!("{}, and {more} more", line.replace(" and ", ", "));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::super::{Menu, sheet};
    use super::*;
    use crate::{
        board::assert_spaced,
        settings::{Labels, Settings},
    };
    use sylva_sim::{arms::Arms, book::NAMES_MOST};

    #[test]
    fn the_book_fits_empty_and_full() {
        let arms = Arms::hero();
        let (settings, labels) = (Settings::default(), Labels::default());
        let names = vec!["Wwwwwwwwwwwwww".to_string(); NAMES_MOST];
        let full: Vec<_> = Combo::ALL.into_iter().map(|combo| (combo, names.clone())).collect();
        for found in [&[][..], &full] {
            let seen = Seen { roots: Default::default(), trial: Default::default(), arms: &arms, at_root: true, may_take: false, settings: &settings, labels: &labels, map: None, hero: (100.0, 100.0), mastery: None, skills: Default::default(), points: [0; 5], found };
            let menu = Menu { page: Some(Page::Book), ..default() };
            let sheet = sheet(&menu, Page::Book, &seen);
            assert_spaced(&sheet, "the book");
            assert_eq!(sheet.buttons.len(), 1);
        }
        // Neither line runs over the edge of its card.
        let wide = (WIDE - 2.0 * MARGIN - BETWEEN) / 2.0 - 2.0 * INSIDE;
        for combo in Combo::ALL {
            assert!(letters::width(words::done(combo)) as f32 <= wide, "{}", words::done(combo));
        }
        assert!(letters::width(&who(&names, wide)) as f32 <= wide);
        assert_eq!(who(&["Wren".into(), "Moss".into()], wide), "With Wren and Moss");
    }
}
