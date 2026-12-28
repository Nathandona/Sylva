//! An alphabet drawn for the game, cut in voxels: seven high, with two more below the line.

use bevy::prelude::*;
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel};

/// Rows from the top, `#` for wood taken by ink. Every row of a letter is as wide as the first.
/// Letters with a tail have nine rows.
#[rustfmt::skip]
const LETTERS: &[(char, &str)] = &[
    ('↑', "..#.. .###. #.#.# ..#.. ..#.. ..#.. ..#.."), ('↓', "..#.. ..#.. ..#.. ..#.. #.#.# .###. ..#.."),
    ('A', ".###. #...# #...# ##### #...# #...# #...#"), ('B', "####. #...# #...# ####. #...# #...# ####."),
    ('C', ".###. #...# #.... #.... #.... #...# .###."), ('D', "####. #...# #...# #...# #...# #...# ####."),
    ('E', "#### #... #... ###. #... #... ####"), ('F', "#### #... #... ###. #... #... #..."),
    ('G', ".###. #...# #.... #.### #...# #...# .###."), ('H', "#...# #...# #...# ##### #...# #...# #...#"),
    ('I', "### .#. .#. .#. .#. .#. ###"), ('J', "..## ...# ...# ...# ...# #..# .##."),
    ('K', "#...# #..#. #.#.. ##... #.#.. #..#. #...#"), ('L', "#... #... #... #... #... #... ####"),
    ('M', "#...# ##.## #.#.# #.#.# #...# #...# #...#"), ('N', "#...# ##..# #.#.# #.#.# #..## #...# #...#"),
    ('O', ".###. #...# #...# #...# #...# #...# .###."), ('P', "####. #...# #...# ####. #.... #.... #...."),
    ('Q', ".###. #...# #...# #...# #.#.# #..#. .##.#"), ('R', "####. #...# #...# ####. #.#.. #..#. #...#"),
    ('S', ".###. #...# #.... .###. ....# #...# .###."), ('T', "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#.."),
    ('U', "#...# #...# #...# #...# #...# #...# .###."), ('V', "#...# #...# #...# #...# .#.#. .#.#. ..#.."),
    ('W', "#...# #...# #...# #.#.# #.#.# #.#.# .#.#."), ('X', "#...# #...# .#.#. ..#.. .#.#. #...# #...#"),
    ('Y', "#...# #...# .#.#. ..#.. ..#.. ..#.. ..#.."), ('Z', "#### ...# ..#. .#.. #... #... ####"),
    ('a', ".... .... .##. ...# .### #..# .###"), ('b', "#... #... ###. #..# #..# #..# ###."),
    ('c', "... ... .## #.. #.. #.. .##"), ('d', "...# ...# .### #..# #..# #..# .###"),
    ('e', ".... .... .##. #..# #### #... .###"), ('f', ".## #.. ### #.. #.. #.. #.."),
    ('g', ".... .... .### #..# #..# #..# .### ...# .##."), ('h', "#... #... ###. #..# #..# #..# #..#"),
    ('i', "# . # # # # #"), ('j', ".# .. .# .# .# .# .# .# #."),
    ('k', "#... #... #..# #.#. ##.. #.#. #..#"), ('l', "#. #. #. #. #. #. .#"),
    ('m', "..... ..... ####. #.#.# #.#.# #.#.# #.#.#"), ('n', ".... .... ###. #..# #..# #..# #..#"),
    ('o', ".... .... .##. #..# #..# #..# .##."), ('p', ".... .... ###. #..# #..# #..# ###. #... #..."),
    ('q', ".... .... .### #..# #..# #..# .### ...# ...#"), ('r', "... ... #.# ##. #.. #.. #.."),
    ('s', ".... .... .### #... .##. ...# ###."), ('t', "#.. #.. ### #.. #.. #.. .##"),
    ('u', ".... .... #..# #..# #..# #..# .###"), ('v', "..... ..... #...# #...# .#.#. .#.#. ..#.."),
    ('w', "..... ..... #...# #.#.# #.#.# #.#.# .#.#."), ('x', "..... ..... #...# .#.#. ..#.. .#.#. #...#"),
    ('y', ".... .... #..# #..# #..# #..# .### ...# .##."), ('z', "... ... ### ..# .#. #.. ###"),
    ('0', ".##. #..# #..# #..# #..# #..# .##."), ('1', ".#. ##. .#. .#. .#. .#. ###"),
    ('2', ".##. #..# ...# ..#. .#.. #... ####"), ('3', "###. ...# ...# .##. ...# ...# ###."),
    ('4', "..#. .##. #.#. #.#. #### ..#. ..#."), ('5', "#### #... ###. ...# ...# #..# .##."),
    ('6', ".##. #... #... ###. #..# #..# .##."), ('7', "#### ...# ...# ..#. ..#. .#.. .#.."),
    ('8', ".##. #..# #..# .##. #..# #..# .##."), ('9', ".##. #..# #..# .### ...# ...# .##."),
    ('.', ". . . . . . #"), (',', ".. .. .. .. .. .# .# #."), (':', ". . # . . # ."), ('\'', "# # . . . . ."),
    ('!', "# # # # # . #"), ('?', ".##. #..# ...# ..#. .#.. .... .#.."), ('-', "... ... ... ### ... ... ..."),
    ('+', "... ... .#. ### .#. ... ..."), ('/', "..# ..# .#. .#. .#. #.. #.."), ('%', "##..# ##..# ...#. ..#.. .#... #..## #..##"),
    ('(', ".# #. #. #. #. #. .#"), (')', "#. .# .# .# .# .# #."),
    ('<', "...# ..#. .#.. #... .#.. ..#. ...#"), ('>', "#... .#.. ..#. ...# ..#. .#.. #..."),
    ('[', "## #. #. #. #. #. ##"), (']', "## .# .# .# .# .# ##"), (';', ".. .. .# .. .. .# .# #."),
    ('=', "... ... ### ... ### ... ..."), ('"', "#.# #.# ... ... ... ... ..."), ('_', "... ... ... ... ... ... ###"),
];

const SPACE: i32 = 3;
/// Rows of a line, tails included.
pub const TALL: i32 = 9;

pub fn known(c: char) -> bool {
    c == ' ' || LETTERS.iter().any(|(letter, _)| *letter == c)
}

fn letter(c: char) -> Option<&'static str> {
    let find = |c: char| LETTERS.iter().find(|(letter, _)| *letter == c).map(|(_, rows)| *rows);
    (c != ' ').then(|| find(c).or_else(|| find('?'))).flatten()
}

fn wide(c: char) -> i32 {
    letter(c).map_or(SPACE, |rows| rows.split(' ').next().map_or(0, str::len) as i32)
}

/// Width of a line, in voxels.
pub fn width(text: &str) -> i32 {
    (text.chars().map(|c| wide(c) + 1).sum::<i32>() - 1).max(0)
}

/// Cuts a text into lines of at most `most` voxels.
pub fn wrap(text: &str, most: i32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().unwrap();
        if line.is_empty() {
            line.push_str(word);
        } else if width(line) + SPACE + 2 + width(word) <= most {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.into());
        }
    }
    lines
}

/// One line. Its origin is on the left, where letters stand. One voxel is one unit.
pub fn line(text: &str, mat: Mat) -> Assembly {
    let mut model = VoxelModel::new(width(text).max(1), TALL, 1);
    let mut x = 0;
    for c in text.chars() {
        for (row, dots) in letter(c).into_iter().flat_map(|rows| rows.split(' ').enumerate()) {
            for (i, _) in dots.bytes().enumerate().filter(|(_, dot)| *dot == b'#') {
                model.set(IVec3::new(x + i as i32, TALL - 1 - row as i32, 0), mat);
            }
        }
        x += wide(c) + 1;
    }
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(0.0, 2.0, 0.0), Vec3::ZERO, Quat::IDENTITY, 1.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_well_cut() {
        for (c, rows) in LETTERS {
            let rows: Vec<_> = rows.split(' ').collect();
            assert!((7..=9).contains(&rows.len()), "{c}: {} rows", rows.len());
            assert!(rows.iter().all(|row| row.len() == rows[0].len()), "{c} is not straight");
        }
        assert!(('a'..='z').chain('A'..='Z').chain('0'..='9').all(known));
    }

    #[test]
    fn long_texts_are_cut_between_words() {
        let lines = wrap("Bolts and roots split in three, each one weaker.", 90);
        assert!(lines.len() > 1 && lines.iter().all(|line| width(line) <= 90), "{lines:?}");
        assert_eq!(lines.join(" "), "Bolts and roots split in three, each one weaker.");
    }
}
