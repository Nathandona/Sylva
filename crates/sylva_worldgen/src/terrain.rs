use crate::noise::{fbm, lerp, smoothstep, value};
use crate::voxel::Mat;

/// Size of a ground voxel in metres.
pub const VOXEL: f32 = 0.25;
pub const WATER_LEVEL: f32 = -0.3;

/// The ground is a pure function of position: nothing to store, nothing to save.
#[derive(Clone, Copy)]
pub struct Terrain {
    pub seed: i32,
}

impl Terrain {
    /// Where the path runs, as x for a given z.
    pub fn path_x(&self, z: f32) -> f32 {
        (z * 0.105).sin() * 2.6 * smoothstep(4.0, -8.0, z)
    }

    /// Middle of the stream, as z for a given x.
    pub fn stream_z(&self, x: f32) -> f32 {
        -15.0 + (x * 0.11).sin() * 3.0 + (x * 0.05).cos() - 1.0
    }

    /// Smooth ground height in metres.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let hills = fbm(x * 0.024 + 40.0, z * 0.024, self.seed) * 7.0 - 2.0;
        let bumps = value(x * 0.16, z * 0.16, self.seed + 9) * 0.7;
        // The clearing and the heart-tree's glade are two calm places in rough ground.
        let calm = smoothstep(15.0, 34.0, x.hypot(z + 9.0)).min(smoothstep(10.0, 24.0, x.hypot(z + 46.0)));
        let valley = smoothstep(30.0, 90.0, x.hypot((z + 24.0) * 0.8)) * 11.0;
        let path = smoothstep(2.6, 0.9, (x - self.path_x(z)).abs()) * smoothstep(-62.0, -50.0, z);
        let ground = lerp(0.7 + bumps * 0.5, hills + bumps + 1.0, calm) + valley - path * 0.2;
        let bank = 4.2 + (x.abs() - 22.0).max(0.0) * 0.5;
        lerp(-0.7, ground, smoothstep(1.3, bank, (z - self.stream_z(x)).abs()))
    }

    /// Top of the ground voxel under a point, which is what the player stands on.
    pub fn surface(&self, x: f32, z: f32) -> f32 {
        let centre = |v: f32| ((v / VOXEL).floor() + 0.5) * VOXEL;
        self.quantised(centre(x), centre(z), VOXEL)
    }

    pub fn quantised(&self, x: f32, z: f32, step: f32) -> f32 {
        (self.height(x, z) / step).round() * step
    }

    pub fn material(&self, x: f32, z: f32) -> Mat {
        let ragged = value(x * 1.4, z * 1.4, self.seed + 20) * 1.3 - 0.65;
        if (z - self.stream_z(x)).abs() < 2.3 + ragged {
            return Mat::Path;
        }
        let on_path = (x - self.path_x(z)).abs() + ragged < 1.25;
        if on_path && (-60.0..12.0).contains(&z) {
            Mat::Path
        } else if fbm(x * 0.12, z * 0.12, self.seed + 30) > 0.52 {
            Mat::MossDark
        } else {
            Mat::Moss
        }
    }
}
