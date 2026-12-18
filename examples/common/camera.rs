use bevy::prelude::*;

#[derive(Default)]
pub struct ExampleCameraPlugin;

impl Plugin for ExampleCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, example_camera_movement);
    }
}

fn example_camera_movement(
    mut camera_transform_query: Query<&mut Transform, With<Camera2d>>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    const MOVE_SPEED: f32 = 1000.0;
    const ZOOM_SPEED: f32 = 1.0;

    if let Some(mut tf) = camera_transform_query.iter_mut().next() {
        if keyboard_input.pressed(KeyCode::KeyX) {
            tf.scale = (tf.scale.xy() - Vec2::splat(ZOOM_SPEED) * time.delta_secs())
                .clamp(Vec2::splat(0.2), Vec2::splat(30.0))
                .extend(1.0);
        } else if keyboard_input.pressed(KeyCode::KeyZ) {
            tf.scale = (tf.scale.xy() + Vec2::splat(ZOOM_SPEED) * time.delta_secs())
                .clamp(Vec2::splat(0.2), Vec2::splat(10.0))
                .extend(1.0);
        }

        if keyboard_input.pressed(KeyCode::KeyA) {
            tf.translation.x -= tf.scale.x * MOVE_SPEED * time.delta_secs();
        } else if keyboard_input.pressed(KeyCode::KeyD) {
            tf.translation.x += tf.scale.x * MOVE_SPEED * time.delta_secs();
        }

        if keyboard_input.pressed(KeyCode::KeyS) {
            tf.translation.y -= tf.scale.y * MOVE_SPEED * time.delta_secs();
        } else if keyboard_input.pressed(KeyCode::KeyW) {
            tf.translation.y += tf.scale.y * MOVE_SPEED * time.delta_secs();
        }
    }
}
