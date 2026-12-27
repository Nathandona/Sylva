//! How one region passes into the next: a long, torn passage of tongues, then patches, then single
//! blocks, never a line. Everything that changes from region to region reads this one field: the
//! ground and its walls, what grows, who lives there, the sky, and the shader, which repeats it
//! (`mingled` in `ink.wesl`): change one and the other.

use crate::character::Character;
use crate::noise::smoothstep;
use crate::terrain::{RegionId, Terrain};
use glam::{Vec2, vec2};

/// Half the passage, counted in how much closer one heart-tree is than the other. That grows by
/// two for each metre walked across a border: this makes a passage of 140 m.
pub const MINGLE: f32 = 140.0;
/// How far the borders are bent, in metres, and over what length.
const BENT: f32 = 60.0;
const BENDS: f32 = 150.0;
/// Size of a tongue, of a patch and of a single block, in metres.
const TONGUE: f32 = 34.0;
const PATCH: f32 = 8.0;
const BLOCK: f32 = 0.5;

/// A number from 0 to 1 for a place on a grid. The same in the shader.
fn dice(cell: Vec2, salt: u32) -> f32 {
    let (x, y) = (cell.x as i32 as u32, cell.y as i32 as u32);
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xff_ffff) as f32 / 16_777_216.0
}

/// Smooth noise, 0 to 1. The same in the shader.
fn smooth(p: Vec2, salt: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let u = f * f * (vec2(3.0, 3.0) - 2.0 * f);
    let at = |x: f32, y: f32| dice(cell + vec2(x, y), salt);
    let near = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * u.x;
    let far = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * u.x;
    near + (far - near) * u.y
}

/// The share of the second of two regions where their hearts are this much closer to it.
pub fn share(closer: f32) -> f32 {
    smoothstep(-MINGLE, MINGLE, closer)
}

/// The two regions a point is between.
#[derive(Clone, Copy, Debug)]
pub struct Between {
    pub a: RegionId,
    pub b: RegionId,
    /// How much of `b` is here, 0 to 1.
    pub share: f32,
}

impl Terrain {
    /// What the noises of this world start from. The shader is given it.
    pub fn salt(&self) -> u32 {
        self.seed as u32 & 0xffff
    }

    /// Where a point counts as being, for who its neighbours are.
    pub fn bent(&self, p: Vec2) -> Vec2 {
        let q = p / BENDS;
        p + vec2(smooth(q, self.salt()) - 0.5, smooth(q, self.salt() + 1) - 0.5) * BENT
    }

    /// What a share is compared with: below it, a thing belongs to that side. Spread evenly from 0
    /// to 1 over the land, so that shares are kept.
    pub fn grain(&self, p: Vec2) -> f32 {
        let block = (p / BLOCK).floor();
        let middle = (block + 0.5) * BLOCK;
        let n = smooth(middle / TONGUE, self.salt() + 2) * 0.55 + smooth(middle / PATCH, self.salt() + 3) * 0.3 + dice(block, self.salt() + 4) * 0.15;
        smoothstep(0.24, 0.76, n)
    }

    /// The two regions closest to a point, in the order of their heart-trees so that both sides of
    /// a border agree, and how much of the second is there.
    pub fn between(&self, p: Vec2) -> Between {
        let bent = self.bent(p);
        let [(one, near), (two, next)] = self.two_closest(p, bent);
        let ((a, da), (b, db)) = if self.heart(one).to_array() < self.heart(two).to_array() { ((one, near), (two, next)) } else { ((two, next), (one, near)) };
        Between { a, b, share: share(da - db) }
    }

    /// Which of them a thing that stands here belongs to.
    pub fn region_at(&self, p: Vec2) -> RegionId {
        let between = self.between(p);
        if self.grain(p) < between.share { between.b } else { between.a }
    }

    /// The character of what stands here. The First Tree's ground is of the old wood.
    pub fn character_at(&self, p: Vec2) -> Character {
        self.character(self.region_at(p)).unwrap_or(Character::OldWood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_kept_on_the_land() {
        let land = Terrain { seed: 7 };
        for wanted in [0.1, 0.5, 0.9] {
            let all = 200 * 200;
            let taken = (0..all).filter(|i| land.grain(vec2((i % 200) as f32, (i / 200) as f32) * 3.7) < wanted).count();
            let got = taken as f32 / all as f32;
            assert!((got - wanted).abs() < 0.08, "{wanted} of the land asked, {got} taken");
        }
    }

    /// Walking from one heart-tree to the next, one region gives way to the other over a long way,
    /// back and forth, never at one line.
    #[test]
    fn a_border_is_a_long_passage() {
        let land = Terrain { seed: 7 };
        let (mut spread, mut changes) = (0.0, 0);
        let pairs = [(1, 0), (2, 0), (-2, 1), (-1, 1), (1, 2), (2, 2), (-2, -2), (-2, -1)];
        for pair in pairs.chunks(2) {
            let [from, to] = [pair[0], pair[1]].map(|(x, y)| land.heart(RegionId::new(x, y)));
            let length = from.distance(to);
            let (mut was, mut first, mut last) = (land.region_at(from), None, 0.0);
            for i in 0..length as i32 {
                let here = land.region_at(from.lerp(to, i as f32 / length));
                if here != was {
                    first.get_or_insert(i as f32);
                    (last, was, changes) = (i as f32, here, changes + 1);
                }
            }
            spread += last - first.unwrap_or(last);
        }
        assert!(changes > 20 && spread / 4.0 > 50.0, "{changes} changes, over {} m each", spread / 4.0);
    }
}
