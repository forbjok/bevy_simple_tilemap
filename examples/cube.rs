use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    input::mouse::AccumulatedMouseMotion,
    math::{ivec3, uvec2},
    prelude::*,
    render::render_resource::{TextureFormat, TextureUsages},
    window::WindowResolution,
};

use bevy_simple_tilemap::prelude::*;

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
        .add_systems(Startup, setup)
        .add_systems(Update, (flycam_system, toggle_visibility_system))
        .run();
}

#[derive(Component)]
struct FlyCam {
    yaw: f32,
    pitch: f32,
}

fn flycam_system(
    mut camera_query: Query<(&mut Transform, &mut FlyCam), With<Camera3d>>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
) {
    const MOVE_SPEED: f32 = 5.0;
    const SPRINT_MULTIPLIER: f32 = 2.5;
    const LOOK_SENSITIVITY: f32 = 0.003;

    let Ok((mut tf, mut flycam)) = camera_query.single_mut() else {
        return;
    };

    // Hold right mouse button to look around
    if mouse_buttons.pressed(MouseButton::Right) {
        let delta = mouse_motion.delta;
        flycam.yaw -= delta.x * LOOK_SENSITIVITY;
        flycam.pitch = (flycam.pitch - delta.y * LOOK_SENSITIVITY)
            .clamp(-std::f32::consts::FRAC_PI_2 + 0.01, std::f32::consts::FRAC_PI_2 - 0.01);
        tf.rotation = Quat::from_euler(EulerRot::YXZ, flycam.yaw, flycam.pitch, 0.0);
    }

    let mut direction = Vec3::ZERO;
    let forward = tf.forward().as_vec3();
    let right = tf.right().as_vec3();

    if keyboard_input.pressed(KeyCode::KeyW) {
        direction += forward;
    }
    if keyboard_input.pressed(KeyCode::KeyS) {
        direction -= forward;
    }
    if keyboard_input.pressed(KeyCode::KeyD) {
        direction += right;
    }
    if keyboard_input.pressed(KeyCode::KeyA) {
        direction -= right;
    }
    if keyboard_input.pressed(KeyCode::Space) {
        direction += Vec3::Y;
    }
    if keyboard_input.pressed(KeyCode::ControlLeft) {
        direction -= Vec3::Y;
    }

    let speed = if keyboard_input.pressed(KeyCode::ShiftLeft) {
        MOVE_SPEED * SPRINT_MULTIPLIER
    } else {
        MOVE_SPEED
    };

    if direction != Vec3::ZERO {
        tf.translation += direction.normalize() * speed * time.delta_secs();
    }
}

fn toggle_visibility_system(
    mut tilemap_visible_query: Query<&mut Visibility, With<TileMap>>,
    keyboard_input: Res<ButtonInput<KeyCode>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyV) {
        if let Ok(mut visibility) = tilemap_visible_query.single_mut() {
            *visibility = if *visibility == Visibility::Hidden {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

fn setup(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut texture_atlases: ResMut<Assets<TextureAtlasLayout>>,
) {
    // Load tilesheet texture and make a texture atlas from it
    let image = asset_server.load("textures/tilesheet.png");
    let atlas = TextureAtlasLayout::from_grid(uvec2(16, 16), 4, 1, Some(uvec2(1, 1)), None);
    let atlas_handle = texture_atlases.add(atlas);

    let tiles = vec![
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
    ];

    let mut tilemap = TileMap::new(image, atlas_handle);
    tilemap.set_tiles(tiles);

    // Create an offscreen render target image (144x144 = 3x3 tiles * 16px * 3.0 scale)
    let mut render_target_image = Image::new_target_texture(144, 144, TextureFormat::Rgba8UnormSrgb, None);
    render_target_image.texture_descriptor.usage |= TextureUsages::TEXTURE_BINDING;
    let render_target_handle = images.add(render_target_image);

    // Isolate the 2D tilemap and its offscreen camera on RenderLayers::layer(1)
    // so the 3D camera (default layer 0) doesn't render the 2D tilemap directly.
    let tilemap_layer = RenderLayers::layer(1);

    // Spawn the offscreen Camera2d targeting the image
    commands.spawn((
        Camera2d,
        Camera {
            order: -1, // Render to texture before the main 3D pass
            clear_color: ClearColorConfig::Custom(Color::srgba(0.15, 0.15, 0.2, 1.0)),
            ..default()
        },
        RenderTarget::Image(render_target_handle.clone().into()),
        tilemap_layer.clone(),
    ));

    commands.spawn((tilemap, Transform::from_scale(Vec3::splat(3.0)), tilemap_layer));

    // Base cube body (solid color on all sides)
    commands
        .spawn((
            Mesh3d(meshes.add(Cuboid::new(2.0, 2.0, 2.0))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.25, 0.25, 0.3),
                unlit: true,
                ..default()
            })),
        ))
        .with_children(|parent| {
            // Front (+Z) face quad displaying the rendered tilemap texture
            parent.spawn((
                Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color_texture: Some(render_target_handle),
                    unlit: true,
                    ..default()
                })),
                Transform::from_xyz(0.0, 0.0, 1.001),
            ));
        });

    // Camera starts directly facing the front (+Z) face of the cube
    let cam_transform = Transform::from_xyz(0.0, 0.0, 4.5).looking_at(Vec3::ZERO, Vec3::Y);
    let (yaw, pitch, _) = cam_transform.rotation.to_euler(EulerRot::YXZ);

    commands.spawn((Camera3d::default(), cam_transform, FlyCam { yaw, pitch }));
}
