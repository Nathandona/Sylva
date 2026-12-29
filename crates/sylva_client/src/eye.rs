//! Boards hang in front of the eye, and the eye may be far from the middle of the world: the Roots
//! are 16 km away, where a place is only known to 2 mm. That is four pixels of a board, and its
//! letters fell apart. So what hangs from the camera is told to the graphics card from the eye
//! itself, with small numbers, and `hud.wesl` knows it by its tag.

use crate::look::HudMaterial;
use bevy::{camera::visibility::NoFrustumCulling, mesh::MeshTag, prelude::*};

/// The tag of what is placed from the eye. The same number is in `hud.wesl`.
const FROM_EYE: u32 = 1;

pub struct EyePlugin;

impl Plugin for EyePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (mark, place).chain().after(TransformSystems::Propagate));
    }
}

/// Placed from the eye.
#[derive(Component)]
struct FromEye;

type New = (Added<MeshMaterial3d<HudMaterial>>, Without<FromEye>, Without<Children>);

fn mark(mut commands: Commands, new: Query<Entity, New>, parents: Query<&ChildOf>, camera: Query<Entity, With<Camera3d>>) {
    for entity in &new {
        if parents.iter_ancestors(entity).any(|above| camera.contains(above)) {
            // Its place is no place in the world any more, so it cannot be asked whether it is in sight.
            commands.entity(entity).insert((FromEye, MeshTag::new(FROM_EYE), NoFrustumCulling));
        }
    }
}

/// Runs after the places in the world were worked out, and takes them back.
fn place(mut hung: Query<(Entity, &mut GlobalTransform), With<FromEye>>, parents: Query<&ChildOf>, camera: Query<Entity, With<Camera3d>>, locals: Query<&Transform>) {
    for (entity, mut drawn) in &mut hung {
        let Ok(own) = locals.get(entity) else { continue };
        let above = parents.iter_ancestors(entity).take_while(|above| !camera.contains(*above));
        let at = above.filter_map(|above| locals.get(above).ok()).fold(GlobalTransform::from(*own), |at, above| *above * at);
        drawn.set_if_neq(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_placed_as_finely_far_away_as_at_home() {
        let mut app = App::new();
        app.add_plugins((TransformPlugin, EyePlugin));
        let far = Transform::from_xyz(-16384.0, 64.0, 16384.0).with_rotation(Quat::from_rotation_y(1.0));
        let camera = app.world_mut().spawn((Camera3d::default(), far)).id();
        let root = Transform::from_xyz(0.1, 0.2, -0.42).with_scale(Vec3::splat(0.001));
        let board = app.world_mut().spawn((root, ChildOf(camera))).id();
        let ink = MeshMaterial3d(Handle::<HudMaterial>::default());
        let letter = app.world_mut().spawn((Transform::from_xyz(7.0, 3.0, 1.0), ink.clone(), ChildOf(board))).id();
        let bar = app.world_mut().spawn((Transform::from_xyz(5.0, 0.0, 0.0), ink)).id();
        for _ in 0..3 {
            app.update();
            let at = app.world().get::<GlobalTransform>(letter).unwrap().translation();
            assert!(at.distance(Vec3::new(0.107, 0.203, -0.419)) < 1e-6, "{at}");
        }
        // What hangs over a foe stays in the world.
        assert!(app.world().get::<MeshTag>(bar).is_none());
        assert_eq!(app.world().get::<GlobalTransform>(bar).unwrap().translation().x, 5.0);
    }
}
