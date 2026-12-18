mod common;

use bevy::{
    camera::{Viewport, visibility::RenderLayers},
    math::{ivec3, uvec2},
    prelude::*,
    window::WindowResolution,
};

use bevy_simple_tilemap::prelude::*;

use crate::common::{ExampleCameraPlugin, ExampleToggleVisibilityPlugin};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: WindowResolution::new(1280, 720).with_scale_factor_override(1.0),
                        ..Default::default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .add_plugins(SimpleTileMapPlugin)
        .add_plugins((ExampleCameraPlugin, ExampleToggleVisibilityPlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut texture_atlases: ResMut<Assets<TextureAtlasLayout>>,
) {
    // Load tilesheet texture and make a texture atlas from it
    let image = asset_server.load("textures/tilesheet.png");
    let atlas = TextureAtlasLayout::from_grid(uvec2(16, 16), 4, 1, Some(uvec2(1, 1)), None);
    let atlas_handle = texture_atlases.add(atlas);

    // Tilemap 1 (RenderLayers::layer(0) - rendered only on the left camera)
    let mut tilemap_left = TileMap::new(image.clone(), atlas_handle.clone());
    tilemap_left.set_tiles(vec![
        (
            ivec3(-1, 0, 0),
            Some(Tile {
                sprite_index: 0,
                ..default()
            }),
        ),
        (
            ivec3(1, 0, 0),
            Some(Tile {
                sprite_index: 1,
                ..default()
            }),
        ),
        (
            ivec3(0, -1, 0),
            Some(Tile {
                sprite_index: 2,
                ..default()
            }),
        ),
        (
            ivec3(0, 1, 0),
            Some(Tile {
                sprite_index: 3,
                ..default()
            }),
        ),
    ]);

    // Tilemap 2 (RenderLayers::layer(1) - rendered only on the right camera, positioned at the exact same origin)
    let mut tilemap_right = TileMap::new(image, atlas_handle);
    tilemap_right.set_tiles(vec![
        (
            ivec3(-1, 0, 0),
            Some(Tile {
                sprite_index: 1,
                ..default()
            }),
        ),
        (
            ivec3(1, 0, 0),
            Some(Tile {
                sprite_index: 0,
                ..default()
            }),
        ),
        (
            ivec3(0, -1, 0),
            Some(Tile {
                sprite_index: 2,
                ..default()
            }),
        ),
        (
            ivec3(0, 1, 0),
            Some(Tile {
                sprite_index: 3,
                ..default()
            }),
        ),
    ]);

    // Left camera (renders RenderLayers::layer(0) only)
    commands.spawn((
        Camera2d,
        Camera {
            viewport: Some(Viewport {
                physical_position: UVec2::new(0, 0),
                physical_size: UVec2::new(640, 720),
                ..default()
            }),
            ..default()
        },
        RenderLayers::layer(0),
    ));

    // Right camera (renders RenderLayers::layer(1) only)
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            viewport: Some(Viewport {
                physical_position: UVec2::new(640, 0),
                physical_size: UVec2::new(640, 720),
                ..default()
            }),
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderLayers::layer(1),
    ));

    // Both tilemaps sit at (0, 0, 0) in world space, but each camera only renders its matching layer
    commands.spawn((
        tilemap_left,
        Transform::from_scale(Vec3::splat(3.0)),
        RenderLayers::layer(0),
    ));

    commands.spawn((
        tilemap_right,
        Transform::from_scale(Vec3::splat(3.0)),
        RenderLayers::layer(1),
    ));
}
