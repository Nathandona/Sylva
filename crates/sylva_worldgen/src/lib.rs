//! Seed in, world out. This crate knows nothing about Bevy, rendering or players,
//! so the client and a future co-op server can both build the exact same world.

pub mod clearing;
pub mod flora;
pub mod noise;
pub mod props;
pub mod terrain;
pub mod voxel;

pub use clearing::{Circle, Clearing, Dweller, Kind, Placement};
pub use terrain::Terrain;
pub use voxel::{Assembly, Mat, Part, VoxelModel};
