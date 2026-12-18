use bevy::asset::AssetEvent;
use bevy::ecs::prelude::*;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::texture::GpuImage;
use bevy::render::{
    render_asset::RenderAssets,
    render_resource::*,
    renderer::{RenderDevice, RenderQueue},
    view::ViewUniforms,
};

#[cfg(not(target_arch = "wasm32"))]
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use super::pipeline::TilemapPipeline;
use super::*;

const UV_EPSILON: f32 = 1e-3; // 0.001 texels inward from sprite borders

#[allow(clippy::too_many_arguments)]
pub fn prepare_tilemaps(
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    mut tilemap_meta: ResMut<TilemapMeta>,
    view_uniforms: Res<ViewUniforms>,
    tilemap_pipeline: Res<TilemapPipeline>,
    pipeline_cache: Res<PipelineCache>,
    mut image_bind_groups: ResMut<ImageBindGroups>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    mut tilemap_query: Query<(&mut ExtractedTilemap, &mut TilemapRenderData)>,
    events: Res<TilemapAssetEvents>,
) {
    // Invalidate modified or removed image bind groups
    for event in &events.images {
        match event {
            AssetEvent::Modified { id } | AssetEvent::Removed { id } => {
                image_bind_groups.values.remove(id);
            }
            _ => {}
        }
    }

    let mut has_visible_chunks = false;

    for (mut tilemap, mut render_data) in tilemap_query.iter_mut() {
        let Some(gpu_image) = gpu_images.get(tilemap.image_handle_id) else {
            continue;
        };

        let image_size = gpu_image.texture_descriptor.size;
        let texture_size = uvec2(image_size.width, image_size.height);
        let tile_size = tilemap.tile_size;

        image_bind_groups
            .values
            .entry(tilemap.image_handle_id)
            .or_insert_with(|| {
                render_device.create_bind_group(
                    Some("tilemap_material_bind_group"),
                    &pipeline_cache.get_bind_group_layout(&tilemap_pipeline.material_layout),
                    &BindGroupEntries::sequential((&gpu_image.texture_view, &gpu_image.sampler)),
                )
            });

        let chonks: Vec<(ExtractedChunk, Option<(IVec3, ChunkMeta)>)> = tilemap
            .chunks
            .drain(..)
            .map(|c| {
                let entry = render_data.chunks.remove_entry(&c.origin);
                (c, entry)
            })
            .collect();

        #[cfg(target_arch = "wasm32")]
        let chonk_iter = chonks.into_iter();
        #[cfg(not(target_arch = "wasm32"))]
        let chonk_iter = chonks.into_par_iter();

        let results: Vec<(IVec3, ChunkMeta)> = chonk_iter
            .map(|(chunk, chunk_meta)| {
                let (origin, mut chunk_meta) = chunk_meta.unwrap_or_else(|| (chunk.origin, ChunkMeta::default()));

                chunk_meta.tile_size = tile_size;
                chunk_meta.texture_size = texture_size;
                chunk_meta.instances.clear();

                chunk_meta.revision = chunk.revision;
                chunk_meta.dirty = true;

                let image_size_vec = texture_size.as_vec2();

                for tile in chunk.tiles.iter() {
                    let rect = tile.rect.as_rect();
                    let uv_min = (rect.min + Vec2::splat(UV_EPSILON)) / image_size_vec;
                    let uv_size = (rect.size() - Vec2::splat(UV_EPSILON * 2.0)) / image_size_vec;

                    chunk_meta.instances.push(TileInstance {
                        position: [tile.pos.x as f32, tile.pos.y as f32],
                        uv_rect: [uv_min.x, uv_min.y, uv_size.x, uv_size.y],
                        color: tile.color.to_f32_array(),
                        flags: tile.flags.bits(),
                    });
                }

                (origin, chunk_meta)
            })
            .collect();

        for (origin, chunk_meta) in results {
            render_data.chunks.insert(origin, chunk_meta);
        }

        // Evict chunks no longer visible for this tilemap
        let visible_set: HashSet<IVec3> = tilemap.visible_chunks.drain(..).collect();
        render_data.chunks.retain(|origin, _| visible_set.contains(origin));

        if !render_data.chunks.is_empty() {
            has_visible_chunks = true;
        }

        let transform_matrix = tilemap.transform.to_matrix();

        // Upload GPU data for visible chunks
        for (origin, chunk_meta) in render_data.chunks.iter_mut() {
            chunk_meta.tilemap_gpu_data.clear();
            chunk_meta.tilemap_gpu_data.push(&TilemapGpuData {
                transform: transform_matrix,
                tile_size: chunk_meta.tile_size.as_vec2(),
                texture_size: chunk_meta.texture_size.as_vec2(),
                z: origin.z as f32,
            });

            chunk_meta.tilemap_gpu_data.write_buffer(&render_device, &render_queue);

            if chunk_meta.dirty {
                chunk_meta.instances.write_buffer(&render_device, &render_queue);
                chunk_meta.dirty = false;
            }

            if chunk_meta.tilemap_gpu_data_bind_group.is_none() {
                chunk_meta.tilemap_gpu_data_bind_group = Some(render_device.create_bind_group(
                    Some("tilemap_gpu_data_bind_group"),
                    &pipeline_cache.get_bind_group_layout(&tilemap_pipeline.tilemap_gpu_data_layout),
                    &[BindGroupEntry {
                        binding: 0,
                        resource: chunk_meta.tilemap_gpu_data.binding().unwrap(),
                    }],
                ));
            }
        }
    }

    if !has_visible_chunks {
        return;
    }

    if let Some(view_binding) = view_uniforms.uniforms.binding() {
        tilemap_meta.view_bind_group = Some(render_device.create_bind_group(
            Some("tilemap_view_bind_group"),
            &pipeline_cache.get_bind_group_layout(&tilemap_pipeline.view_layout),
            &[BindGroupEntry {
                binding: 0,
                resource: view_binding,
            }],
        ));
    } else {
        tilemap_meta.view_bind_group = None;
    }
}
