use bevy::asset::Assets;
use bevy::ecs::prelude::*;
use bevy::image::Image;
use bevy::math::{Affine2, Affine3A, uvec2};
use bevy::prelude::*;
use bevy::render::Extract;
use bevy::render::sync_world::RenderEntity;
use bevy::transform::components::GlobalTransform;

use bevy::ui::UiStack;

use crate::TileMap;
use crate::render::extract::extract_tilemap_chunks;

use super::*;

#[allow(clippy::type_complexity)]
pub fn extract_ui_tilemaps(
    mut commands: Commands,
    images: Extract<Res<Assets<Image>>>,
    texture_atlases: Extract<Res<Assets<TextureAtlasLayout>>>,
    ui_stack: Extract<Res<UiStack>>,
    ui_tilemap_query: Extract<
        Query<
            (
                Entity,
                RenderEntity,
                &ComputedNode,
                &UiGlobalTransform,
                &InheritedVisibility,
                &TileMap,
            ),
            With<Node>,
        >,
    >,
    render_data_query: Query<&TilemapRenderData>,
) {
    for (main_entity, render_entity, computed_node, ui_transform, inherited_visibility, tilemap) in
        ui_tilemap_query.iter()
    {
        if !inherited_visibility.get() || computed_node.is_empty() {
            commands.entity(render_entity).remove::<ExtractedTilemap>();
            continue;
        }

        let Some(stack_index) = ui_stack.uinodes.iter().position(|&e| e == main_entity) else {
            commands.entity(render_entity).remove::<ExtractedTilemap>();
            continue;
        };

        let (Some(texture_atlas), true) = (
            texture_atlases.get(&tilemap.texture_atlas_layout),
            images.contains(&tilemap.image),
        ) else {
            commands.entity(render_entity).remove::<ExtractedTilemap>();
            continue;
        };

        // Determine tile size in pixels from first sprite in TextureAtlas.
        // It is assumed and mandated that all sprites in the sprite sheet are the same size.
        let tile0_tex = texture_atlas.textures.first().unwrap();
        let tile_size = uvec2(tile0_tex.width(), tile0_tex.height());

        let node_size = computed_node.size();
        let ui_affine = Affine2::from(*ui_transform);
        let total_scale = 1.0 / computed_node.inverse_scale_factor();

        let bottom_left_ui = ui_affine.transform_point2(Vec2::new(-node_size.x * 0.5, node_size.y * 0.5))
            + (Vec2::new(0.5, -0.5) * tile_size.as_vec2() * total_scale);

        let transform = GlobalTransform::from(Affine3A::from_scale_rotation_translation(
            Vec3::new(total_scale, total_scale, 1.0),
            Quat::IDENTITY,
            bottom_left_ui.extend(0.0),
        ));

        let (chunks, visible_chunks) = extract_tilemap_chunks(
            render_entity,
            tilemap,
            texture_atlas,
            tile_size,
            &transform,
            None,
            &render_data_query,
            true,
        );

        commands
            .entity(render_entity)
            .insert((
                ExtractedTilemap {
                    transform,
                    image_handle_id: tilemap.image.id(),
                    tile_size,
                    chunks,
                    visible_chunks,
                    render_layers: RenderLayers::default(),
                },
                ExtractedUiTilemap { stack_index },
            ))
            .insert_if_new(TilemapRenderData::default());
    }
}
