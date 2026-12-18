use std::ops::Mul;

use bevy::asset::{AssetEvent, Assets};
use bevy::ecs::prelude::*;
use bevy::image::Image;
use bevy::math::uvec2;
use bevy::prelude::*;
use bevy::render::Extract;
use bevy::render::sync_world::RenderEntity;
use bevy::transform::components::GlobalTransform;

#[cfg(not(target_arch = "wasm32"))]
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

use crate::TileMap;
use crate::tilemap::{CHUNK_HEIGHT, CHUNK_WIDTH, row_major_pos};

use super::*;

pub fn extract_tilemap_events(
    mut events: ResMut<TilemapAssetEvents>,
    mut image_events: Extract<MessageReader<AssetEvent<Image>>>,
) {
    let TilemapAssetEvents { ref mut images } = *events;
    images.clear();

    for event in image_events.read() {
        images.push(*event);
    }
}

#[cfg(feature = "ui")]
type WorldTilemapFilter = Without<Node>;
#[cfg(not(feature = "ui"))]
type WorldTilemapFilter = ();

#[allow(clippy::type_complexity)]
pub fn extract_tilemaps(
    mut commands: Commands,
    images: Extract<Res<Assets<Image>>>,
    texture_atlases: Extract<Res<Assets<TextureAtlasLayout>>>,
    tilemap_query: Extract<
        Query<
            (
                RenderEntity,
                &ViewVisibility,
                &TileMap,
                &GlobalTransform,
                Option<&RenderLayers>,
            ),
            WorldTilemapFilter,
        >,
    >,
    camera_query: Extract<Query<(&Camera, &GlobalTransform, Option<&RenderLayers>), With<Camera2d>>>,
    render_data_query: Query<&TilemapRenderData>,
) {
    let camera_rects: Vec<_> = camera_query
        .iter()
        .filter_map(|(camera, camera_tf, render_layers)| {
            if !camera.is_active {
                return None;
            }

            let viewport_size = camera.logical_viewport_size()?;
            if viewport_size.min_element() == 0.0 {
                return None;
            }

            let (camera_scale, _, camera_translation) = camera_tf.to_scale_rotation_translation();
            let camera_size = viewport_size * camera_scale.truncate();

            Some((
                render_layers.cloned().unwrap_or_default(),
                Rect {
                    anchor: Anchor::Center,
                    position: camera_translation.truncate(),
                    size: camera_size,
                },
            ))
        })
        .collect();

    for (render_entity, view_visibility, tilemap, transform, render_layers) in tilemap_query.iter() {
        if !view_visibility.get() {
            commands.entity(render_entity).remove::<ExtractedTilemap>();
            continue;
        }

        let (Some(texture_atlas), true) = (
            texture_atlases.get(&tilemap.texture_atlas_layout),
            images.contains(&tilemap.image),
        ) else {
            commands.entity(render_entity).remove::<ExtractedTilemap>();
            continue;
        };

        let render_layers = render_layers.cloned().unwrap_or_default();
        let matching_camera_rects: Vec<Rect> = camera_rects
            .iter()
            .filter(|(cam_layers, _)| cam_layers.intersects(&render_layers))
            .map(|(_, rect)| *rect)
            .collect();

        // Determine tile size in pixels from first sprite in TextureAtlas.
        // It is assumed and mandated that all sprites in the sprite sheet are the same size.
        let tile0_tex = texture_atlas.textures.first().unwrap();
        let tile_size = uvec2(tile0_tex.width(), tile0_tex.height());

        let (chunks, visible_chunks) = extract_tilemap_chunks(
            render_entity,
            tilemap,
            texture_atlas,
            tile_size,
            transform,
            Some(&matching_camera_rects),
            &render_data_query,
            false,
        );

        commands
            .entity(render_entity)
            .insert(ExtractedTilemap {
                transform: *transform,
                image_handle_id: tilemap.image.id(),
                tile_size,
                chunks,
                visible_chunks,
                render_layers,
            })
            .insert_if_new(TilemapRenderData::default());
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn extract_tilemap_chunks(
    render_entity: Entity,
    tilemap: &TileMap,
    texture_atlas: &TextureAtlasLayout,
    tile_size: UVec2,
    transform: &GlobalTransform,
    cull_rects: Option<&[Rect]>,
    render_data_query: &Query<&TilemapRenderData>,
    is_ui: bool,
) -> (Vec<ExtractedChunk>, Vec<IVec3>) {
    let (scale, _, _) = transform.to_scale_rotation_translation();
    let chunk_pixel_size = (uvec2(CHUNK_WIDTH, CHUNK_HEIGHT) * tile_size).as_vec2() * scale.truncate().abs();

    // Filter visible chunks (if cull_rects are provided)
    let chunks: Vec<_> = tilemap
        .chunks
        .iter()
        .filter_map(|(_, chunk)| {
            if let Some(rects) = cull_rects {
                let chunk_translation =
                    (chunk.origin.truncate().as_vec2() * tile_size.as_vec2()).extend(chunk.origin.z as f32);
                let chunk_translation = transform.mul(chunk_translation);

                let chunk_rect = Rect {
                    anchor: Anchor::BottomLeft,
                    position: chunk_translation.truncate(),
                    size: chunk_pixel_size,
                };

                if rects.iter().all(|cr| !cr.is_intersecting(&chunk_rect)) {
                    return None;
                }
            }

            Some(chunk)
        })
        .collect();

    let visible_chunks: Vec<IVec3> = chunks.iter().map(|c| c.origin).collect();

    // Filter down to dirty or uncached chunks
    let cached_chunks = render_data_query.get(render_entity).ok().map(|rd| &rd.chunks);

    let dirty_chunks: Vec<_> = chunks
        .into_iter()
        .filter(|chunk| match cached_chunks.and_then(|c| c.get(&chunk.origin)) {
            Some(chunk_meta) => chunk.revision != chunk_meta.revision,
            None => true,
        })
        .collect();

    #[cfg(target_arch = "wasm32")]
    let chunk_iter = dirty_chunks.iter();
    #[cfg(not(target_arch = "wasm32"))]
    let chunk_iter = dirty_chunks.par_iter();

    // Extract tiles for dirty chunks
    let extracted_chunks: Vec<ExtractedChunk> = chunk_iter
        .map(|chunk| {
            let tiles: Vec<ExtractedTile> = chunk
                .tiles
                .iter()
                .enumerate()
                .filter_map(|(i, tile)| {
                    let tile = tile.as_ref()?;
                    let rect = texture_atlas.textures[tile.sprite_index as usize];

                    let mut pos = chunk.origin.truncate() + row_major_pos(i);
                    let mut flags = tile.flags;

                    if is_ui {
                        pos.y = -pos.y;
                        flags.toggle(TileFlags::FLIP_Y);
                    }

                    Some(ExtractedTile {
                        pos,
                        rect,
                        color: tile.color.into(),
                        flags,
                    })
                })
                .collect();

            ExtractedChunk {
                origin: chunk.origin,
                tiles,
                revision: chunk.revision,
            }
        })
        .collect();

    (extracted_chunks, visible_chunks)
}

#[derive(Clone, Copy)]
enum Anchor {
    BottomLeft,
    Center,
}

#[derive(Clone, Copy)]
pub struct Rect {
    anchor: Anchor,
    position: Vec2,
    size: Vec2,
}

impl Rect {
    #[inline]
    pub fn is_intersecting(&self, other: &Rect) -> bool {
        self.get_center_position().distance(other.get_center_position()) < (self.get_radius() + other.get_radius())
    }

    #[inline]
    pub fn get_center_position(&self) -> Vec2 {
        match self.anchor {
            Anchor::BottomLeft => self.position + (self.size / 2.0),
            Anchor::Center => self.position,
        }
    }

    #[inline]
    pub fn get_radius(&self) -> f32 {
        let half_size = self.size / Vec2::splat(2.0);
        (half_size.x.powf(2.0) + half_size.y.powf(2.0)).sqrt()
    }
}
