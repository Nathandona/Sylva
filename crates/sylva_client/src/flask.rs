//! The gourd a hero drinks from, and carries: in the hand, on the back and in the row at the foot
//! of the view (`row.rs`).

use bevy::prelude::*;
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel};

/// A gourd in voxels.
const SIZE: [i32; 3] = [9, 14, 5];

/// Two bulbs and a cork. Empty, it is only its skin.
pub fn gourd(full: bool, voxel: f32) -> Assembly {
    let [wide, high, deep] = SIZE;
    let model = VoxelModel::from_fn(IVec3::new(wide, high, deep), |p| {
        let at = Vec3::new((p.x - 4) as f32, p.y as f32, (p.z - 2) as f32 * 1.4);
        // The lower bulb and the upper one, as how far inside each the voxel is.
        let inside = |middle: f32, round: f32| round - Vec3::new(at.x, at.y - middle, at.z).length();
        let skin = inside(4.0, 4.5).max(inside(9.5, 2.9));
        match () {
            _ if p.y >= high - 2 && at.x.abs() <= 0.5 && at.z.abs() < 1.0 => Some(Mat::BarkDark),
            _ if skin < 0.0 => None,
            _ if p.y == 7 => Some(Mat::Cinnabar),
            _ if !full => Some(if skin < 1.3 { Mat::BarkDark } else { Mat::Ink }),
            _ if at.x < -1.0 && (p.y == 5 || p.y == 10) => Some(Mat::Flower),
            _ => Some(if p.y < 2 || at.x > 2.0 { Mat::Earth } else { Mat::Ochre }),
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(wide as f32 / 2.0, 0.0, deep as f32 / 2.0), Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}
