//! The shape that the character of a region gives to the land: ponds, a brook, flats, the walls of
//! a deep gorge. Roads stay walkable through all of them.

use crate::noise::{fbm, lerp, smoothstep, value};

use crate::terrain::{Terrain, VOXEL};
use crate::voxel::Mat;
use glam::Vec2;

/// How much of each character that moves the land is at a point, 0 to 1.
#[derive(Clone, Copy, Default)]
pub(crate) struct Lie {
    pub bamboo: f32,
    pub lakes: f32,
    pub marsh: f32,
    pub salt: f32,
    pub gorge: f32,
    pub oasis: f32,
    pub white: f32,
    pub pillars: f32,
    /// How far the clouds have raised the land here, in metres.
    pub lift: f32,
}

/// The beds of shallow water and the land just out of it, in metres. Water stands at -0.3, and
/// nobody has to jump from a bed to a bank.
const BED: f32 = -0.5;
const SHORE: f32 = 0.0;
const BANK: f32 = VOXEL;
/// How high the walls of a deep gorge stand over its road, and how close to it.
const WALLS: f32 = 15.0;
const NARROW: f32 = 7.0;

impl Terrain {
    /// The height of the ground once the characters around have had their say.
    pub(crate) fn mould(&self, lie: &Lie, p: Vec2, mut height: f32, road: f32, from_heart: f32) -> f32 {
        let noise = |scale: f32, salt: i32| value(p.x / scale, p.y / scale, self.seed + salt);
        // Glades around heart-trees and roads stay out of the water.
        let dry = road < 3.6 || from_heart < 27.0;
        let into = |height: f32, weight: f32, target: f32| if weight > 0.0 { lerp(height, target, smoothstep(0.12, 0.88, weight)) } else { height };
        if lie.lakes > 0.0 {
            let pond = noise(26.0, 100) * 0.7 + noise(9.0, 101) * 0.3;
            let target = match () {
                _ if dry || pond < 0.43 => BANK + if road > 9.0 && noise(8.0, 102) > 0.68 { VOXEL } else { 0.0 },
                _ if pond < 0.48 => SHORE,
                _ => BED,
            };
            height = into(height, lie.lakes, target);
        }
        if lie.marsh > 0.0 {
            let pool = noise(11.0, 103) * 0.65 + noise(4.0, 104) * 0.35;
            let target = match () {
                _ if dry || pool < 0.45 => BANK,
                _ if pool < 0.5 => SHORE,
                _ => BED,
            };
            height = into(height, lie.marsh, target);
        }
        if lie.bamboo > 0.0 {
            // A valley: flat along the road, rising away from it, with a brook that winds through.
            let sides = smoothstep(14.0, 70.0, road) * (noise(40.0, 105) * 9.0 + 1.0) + (noise(7.0, 106) - 0.4) * 0.6;
            let brook = (fbm(p.x * 0.011, p.y * 0.011, self.seed + 107) - 0.5).abs();
            let target = match () {
                _ if dry => BANK,
                _ if brook < 0.011 => BED,
                _ if brook < 0.018 => SHORE,
                _ => BANK + sides.max(0.0) * smoothstep(0.018, 0.09, brook),
            };
            height = into(height, lie.bamboo, target);
        }
        if lie.salt > 0.0 {
            height = into(height, lie.salt, 6.0);
        }
        if lie.white > 0.0 {
            // Open ground that rolls a little, level with its roads.
            let rolls = smoothstep(5.0, 30.0, road) * (noise(34.0, 117) - 0.45) * 5.0;
            height = into(height, lie.white, self.swell(p) + lie.lift + 1.2 + rolls);
        }
        if lie.pillars > 0.0 {
            // A level floor for the pillars to stand on.
            height = into(height, lie.pillars, self.swell(p) + 0.8 + (noise(9.0, 118) - 0.5) * 0.8);
        }
        if lie.oasis > 0.0 {
            let pool = noise(17.0, 108) * 0.75 + noise(6.0, 109) * 0.25;
            let dunes = smoothstep(9.0, 40.0, road) * noise(30.0, 110) * 5.0;
            let target = match () {
                _ if dry => BANK,
                _ if pool > 0.66 => BED,
                _ if pool > 0.6 => SHORE,
                _ => BANK + dunes * smoothstep(0.58, 0.4, pool),
            };
            height = into(height, lie.oasis, target);
        }
        if lie.gorge > 0.0 {
            // Passes through the walls, so that the land behind them is reached.
            let pass = self.pass(p);
            let ragged = (noise(6.0, 112) - 0.5) * 3.0;
            let band = smoothstep(NARROW, NARROW + 2.0, road + ragged) * smoothstep(46.0, 30.0, road + ragged * 3.0) * smoothstep(30.0, 50.0, from_heart);
            let steps = (band * (WALLS + noise(22.0, 113) * 7.0) / 3.0).round() * 3.0;
            height += steps * (1.0 - pass) * smoothstep(0.2, 0.8, lie.gorge);
        }
        height
    }

    /// Where the walls of a deep gorge open, 0 to 1.
    pub(crate) fn pass(&self, p: Vec2) -> f32 {
        smoothstep(0.62, 0.68, value(p.x / 38.0, p.y / 38.0, self.seed + 111))
    }

    /// The ground of the salt flats: white plates with dark joints between them.
    pub(crate) fn salt_crust(&self, p: Vec2) -> Mat {
        let joint = |scale: f32, salt: i32| (value(p.x * scale, p.y * scale, self.seed + salt) - 0.5).abs();
        let wide = 0.012 + value(p.x * 0.03, p.y * 0.03, self.seed + 116) * 0.014;
        if joint(0.34, 114) < wide || joint(0.34, 115) < wide * 0.7 { Mat::MossDark } else { Mat::Moss }
    }
}
