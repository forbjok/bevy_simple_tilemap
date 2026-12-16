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
use rayon::iter::{IndexedParallelIterator, IntoParallelRefIterator, ParallelIterator};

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

#[allow(clippy::type_complexity)]
pub fn extract_tilemaps(
    mut commands: Commands,
    images: Extract<Res<Assets<Image>>>,
    texture_atlases: Extract<Res<Assets<TextureAtlasLayout>>>,
    tilemap_query: Extract<Query<(RenderEntity, &ViewVisibility, &TileMap, &GlobalTransform)>>,
    camera_query: Extract<Query<(&Camera, &GlobalTransform), With<Camera2d>>>,
    render_data_query: Query<&TilemapRenderData>,
) {
    enum Anchor {
        BottomLeft,
        Center,
    }

    struct Rect {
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

    let camera_rects: Vec<_> = camera_query
        .iter()
        .filter_map(|(camera, camera_tf)| {
            if !camera.is_active {
                return None;
            }

            let viewport_size = camera.logical_viewport_size()?;
            if viewport_size.min_element() == 0.0 {
                return None;
            }

            let (camera_scale, _, camera_translation) = camera_tf.to_scale_rotation_translation();
            let camera_size = viewport_size * camera_scale.truncate();

            Some(Rect {
                anchor: Anchor::Center,
                position: camera_translation.truncate(),
                size: camera_size,
            })
        })
        .collect();

    for (render_entity, view_visibility, tilemap, transform) in tilemap_query.iter() {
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

        let (scale, _, _) = transform.to_scale_rotation_translation();

        // Determine tile size in pixels from first sprite in TextureAtlas.
        // It is assumed and mandated that all sprites in the sprite sheet are the same size.
        let tile0_tex = texture_atlas.textures.first().unwrap();
        let tile_size = uvec2(tile0_tex.width(), tile0_tex.height());

        let chunk_pixel_size = uvec2(CHUNK_WIDTH, CHUNK_HEIGHT) * tile_size;
        let chunk_pixel_size = chunk_pixel_size * scale.truncate().as_uvec2();

        let chunk_iter = tilemap.chunks.iter();

        // Exclude chunks that are not visible
        let chunks: Vec<_> = chunk_iter
            .filter_map(|(_, chunk)| {
                let chunk_translation =
                    (chunk.origin.truncate().as_vec2() * tile_size.as_vec2()).extend(chunk.origin.z as f32);
                let chunk_translation = transform.mul(chunk_translation);

                let chunk_rect = Rect {
                    anchor: Anchor::BottomLeft,
                    position: chunk_translation.truncate(),
                    size: chunk_pixel_size.as_vec2(),
                };

                if camera_rects.iter().all(|cr| !cr.is_intersecting(&chunk_rect)) {
                    // Chunk is outside the camera, skip it.
                    return None;
                }

                Some(chunk)
            })
            .collect();

        let visible_chunks: Vec<IVec3> = chunks.iter().map(|c| c.origin).collect();

        // Look up this tilemap's existing render cache (if it has been prepared before)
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

        // Extract chunks
        let chunks: Vec<ExtractedChunk> = chunk_iter
            .filter_map(|chunk| {
                #[cfg(target_arch = "wasm32")]
                let tile_iter = chunk.tiles.iter();
                #[cfg(not(target_arch = "wasm32"))]
                let tile_iter = chunk.tiles.par_iter();

                let tiles: Vec<ExtractedTile> = tile_iter
                    .enumerate()
                    .filter_map(|(i, tile)| {
                        if let Some(tile) = tile {
                            let rect = texture_atlas.textures[tile.sprite_index as usize];

                            Some(ExtractedTile {
                                pos: chunk.origin.truncate() + row_major_pos(i),
                                rect,
                                color: tile.color.into(),
                                flags: tile.flags,
                            })
                        } else {
                            None
                        }
                    })
                    .collect();

                Some(ExtractedChunk {
                    origin: chunk.origin,
                    tiles,
                    revision: chunk.revision,
                })
            })
            .collect();

        commands
            .entity(render_entity)
            .insert(ExtractedTilemap {
                transform: *transform,
                image_handle_id: tilemap.image.id(),
                tile_size,
                chunks,
                visible_chunks,
            })
            .insert_if_new(TilemapRenderData::default());
    }
}
