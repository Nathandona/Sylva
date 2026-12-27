use glam::{Affine3A, IVec3, Quat, Vec3};

/// What a voxel is made of. The colour of each material comes from the biome file,
/// in this order (see `Palette` in the client).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mat {
    Moss = 1,
    MossDark,
    Path,
    Earth,
    Bark,
    BarkDark,
    LeafLight,
    LeafMid,
    LeafDark,
    Ochre,
    Rock,
    RockDark,
    Water,
    Grass,
    Bamboo,
    Cinnabar,
    CinnabarDark,
    Glow,
    Skin,
    Ink,
    Cloth,
    Flower,
    Hair,
    ClothLight,
    /// Burns inside enemies. Shines like `Glow`.
    Ember,
    /// Living light, frozen light and blossom: the magic of seeds. They shine too.
    Sprout,
    Ice,
    Petal,
    /// The fire of ember seeds: amber, so that it is never taken for a threat.
    Flame,
    /// The wind of gale seeds, and the last one that shines.
    Gale,
    /// What the sea of clouds is made of.
    Cloud,
    /// The boards: ink lacquer, pale silk letters, thin malachite and old gold lines. Never in the world.
    Lacquer,
    LacquerLit,
    LacquerMarked,
    Silk,
    SilkDim,
    Malachite,
    Gold,
    Azure,
    /// A warning in letters, red, but light enough to be read on lacquer.
    Warn,
}

impl Mat {
    #[rustfmt::skip]
    pub const ALL: [Mat; 40] = [
        Mat::Moss, Mat::MossDark, Mat::Path, Mat::Earth, Mat::Bark, Mat::BarkDark, Mat::LeafLight, Mat::LeafMid,
        Mat::LeafDark, Mat::Ochre, Mat::Rock, Mat::RockDark, Mat::Water, Mat::Grass, Mat::Bamboo, Mat::Cinnabar,
        Mat::CinnabarDark, Mat::Glow, Mat::Skin, Mat::Ink, Mat::Cloth, Mat::Flower, Mat::Hair, Mat::ClothLight,
        Mat::Ember, Mat::Sprout, Mat::Ice, Mat::Petal, Mat::Flame,
        Mat::Gale, Mat::Cloud,
        Mat::Lacquer, Mat::LacquerLit, Mat::LacquerMarked, Mat::Silk, Mat::SilkDim, Mat::Malachite, Mat::Gold, Mat::Azure, Mat::Warn,
    ];
}

/// A dense block of voxels. 0 is empty, anything else is a `Mat`.
#[derive(Clone)]
pub struct VoxelModel {
    pub size: IVec3,
    data: Vec<u8>,
}

impl VoxelModel {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        let size = IVec3::new(x.max(1), y.max(1), z.max(1));
        Self {
            size,
            data: vec![0; (size.x * size.y * size.z) as usize],
        }
    }

    /// Builds a model by asking `f` for the material at each voxel.
    pub fn from_fn(size: IVec3, mut f: impl FnMut(IVec3) -> Option<Mat>) -> Self {
        let mut model = Self::new(size.x, size.y, size.z);
        for y in 0..model.size.y {
            for z in 0..model.size.z {
                for x in 0..model.size.x {
                    let p = IVec3::new(x, y, z);
                    if let Some(mat) = f(p) {
                        model.set(p, mat);
                    }
                }
            }
        }
        model
    }

    fn index(&self, p: IVec3) -> Option<usize> {
        let inside = p.cmpge(IVec3::ZERO).all() && p.cmplt(self.size).all();
        inside.then(|| (p.x + self.size.x * (p.z + self.size.z * p.y)) as usize)
    }

    pub fn get(&self, p: IVec3) -> u8 {
        self.index(p).map_or(0, |i| self.data[i])
    }

    pub fn set(&mut self, p: IVec3, mat: Mat) {
        if let Some(i) = self.index(p) {
            self.data[i] = mat as u8;
        }
    }

    /// Fills `min..max` (max excluded).
    pub fn fill(&mut self, min: [i32; 3], max: [i32; 3], mat: Mat) {
        for y in min[1]..max[1] {
            for z in min[2]..max[2] {
                for x in min[0]..max[0] {
                    self.set(IVec3::new(x, y, z), mat);
                }
            }
        }
    }
}

/// One voxel model placed freely, off any grid.
#[derive(Clone)]
pub struct Part {
    pub model: VoxelModel,
    pub transform: Affine3A,
    /// How far the wind moves it, in metres.
    pub sway: f32,
    /// Rooted parts bend from the base, the others move as one piece.
    pub rooted: bool,
}

impl Part {
    /// Places `model` so that `pivot` (in voxels) sits at `at`.
    pub fn new(model: VoxelModel, pivot: Vec3, at: Vec3, rotation: Quat, voxel: f32) -> Self {
        let transform = Affine3A::from_scale_rotation_translation(Vec3::splat(voxel), rotation, at)
            * Affine3A::from_translation(-pivot);
        Self {
            model,
            transform,
            sway: 0.0,
            rooted: false,
        }
    }

    pub fn swaying(mut self, sway: f32) -> Self {
        self.sway = sway;
        self
    }

    pub fn rooted(mut self, sway: f32) -> Self {
        self.sway = sway;
        self.rooted = true;
        self
    }
}

/// Several voxel models that together make a tree, a rock or a building.
#[derive(Clone, Default)]
pub struct Assembly {
    pub parts: Vec<Part>,
}

impl Assembly {
    pub fn push(&mut self, part: Part) {
        self.parts.push(part);
    }

    /// The same shape turned and moved, used to merge small plants into one mesh.
    pub fn transformed(&self, by: Affine3A) -> impl Iterator<Item = Part> + '_ {
        self.parts.iter().map(move |part| {
            let mut part = part.clone();
            part.transform = by * part.transform;
            part
        })
    }
}
