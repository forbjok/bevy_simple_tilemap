mod common;

use bevy::{
    math::{ivec3, uvec2},
    prelude::*,
    window::WindowResolution,
};

use bevy_simple_tilemap::{TileFlags, prelude::*};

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

    let tiles = vec![
        (
            ivec3(-4, 0, 0),
            Some(Tile {
                sprite_index: 0,
                ..Default::default()
            }),
        ),
        (
            ivec3(-3, 0, 0),
            Some(Tile {
                sprite_index: 0,
                flags: TileFlags::FLIP_X,
                ..Default::default()
            }),
        ),
        (
            ivec3(-2, 0, 0),
            Some(Tile {
                sprite_index: 1,
                ..Default::default()
            }),
        ),
        (
            ivec3(-1, 0, 0),
            Some(Tile {
                sprite_index: 1,
                flags: TileFlags::FLIP_X,
                ..Default::default()
            }),
        ),
        (
            ivec3(0, 0, 0),
            Some(Tile {
                sprite_index: 2,
                ..Default::default()
            }),
        ),
        (
            ivec3(1, 0, 0),
            Some(Tile {
                sprite_index: 2,
                flags: TileFlags::FLIP_X,
                ..Default::default()
            }),
        ),
        (
            ivec3(2, 0, 0),
            Some(Tile {
                sprite_index: 3,
                ..Default::default()
            }),
        ),
        (
            ivec3(3, 0, 0),
            Some(Tile {
                sprite_index: 3,
                flags: TileFlags::FLIP_X,
                ..Default::default()
            }),
        ),
        // Y-flipped row
        (
            ivec3(-4, 1, 0),
            Some(Tile {
                sprite_index: 0,
                flags: TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(-3, 1, 0),
            Some(Tile {
                sprite_index: 0,
                flags: TileFlags::FLIP_X | TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(-2, 1, 0),
            Some(Tile {
                sprite_index: 1,
                flags: TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(-1, 1, 0),
            Some(Tile {
                sprite_index: 1,
                flags: TileFlags::FLIP_X | TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(0, 1, 0),
            Some(Tile {
                sprite_index: 2,
                flags: TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(1, 1, 0),
            Some(Tile {
                sprite_index: 2,
                flags: TileFlags::FLIP_X | TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(2, 1, 0),
            Some(Tile {
                sprite_index: 3,
                flags: TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
        (
            ivec3(3, 1, 0),
            Some(Tile {
                sprite_index: 3,
                flags: TileFlags::FLIP_X | TileFlags::FLIP_Y,
                ..Default::default()
            }),
        ),
    ];

    // Set up tilemap
    let mut tilemap = TileMap::new(image, atlas_handle);
    tilemap.set_tiles(tiles);

    // Spawn camera
    commands.spawn(Camera2d::default());

    // Spawn tilemap
    commands.spawn((
        tilemap,
        Transform {
            scale: Vec3::splat(3.0),
            translation: Vec3::new(0.0, 0.0, 0.0),
            ..Default::default()
        },
    ));
}
