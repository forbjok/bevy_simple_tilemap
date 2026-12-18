use bevy::prelude::*;

use bevy_simple_tilemap::TileMap;

#[derive(Default)]
pub struct ExampleToggleVisibilityPlugin;

impl Plugin for ExampleToggleVisibilityPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, toggle_visibility);
    }
}

fn toggle_visibility(
    mut tilemap_visible_query: Query<&mut Visibility, With<TileMap>>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyV) {
        // Toggle visibility
        let mut visibility = tilemap_visible_query.iter_mut().next().unwrap();

        if *visibility == Visibility::Hidden {
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
