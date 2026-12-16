use std::cmp::Ordering;

use bevy::asset::AssetEvent;
use bevy::core_pipeline::core_2d::Transparent2d;
use bevy::ecs::prelude::*;
use bevy::extract::MainEntity;
use bevy::math::{FloatOrd, Vec2};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::render::render_phase::{PhaseItemExtraIndex, ViewSortedRenderPhases};
use bevy::render::texture::GpuImage;
use bevy::render::view::ExtractedView;
use bevy::render::{
    render_asset::RenderAssets,
    render_phase::DrawFunctions,
    render_resource::*,
    renderer::{RenderDevice, RenderQueue},
    view::ViewUniforms,
};

#[cfg(not(target_arch = "wasm32"))]
use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::TileFlags;

use super::draw::DrawTilemap;
use super::pipeline::{TilemapPipeline, TilemapPipelineKey};
use super::*;

const QUAD_INDICES: [usize; 6] = [0, 2, 3, 0, 1, 2];

const QUAD_VERTEX_POSITIONS: [Vec2; 4] = [
    Vec2::from_array([-0.5, -0.5]),
    Vec2::from_array([0.5, -0.5]),
    Vec2::from_array([0.5, 0.5]),
    Vec2::from_array([-0.5, 0.5]),
];

const QUAD_UVS: [Vec2; 4] = [
    Vec2::from_array([0., 1.]),
    Vec2::from_array([1., 1.]),
    Vec2::from_array([1., 0.]),
    Vec2::from_array([0., 0.]),
];

#[allow(clippy::too_many_arguments)]
pub fn queue_tilemaps(
    mut commands: Commands,
    draw_functions: Res<DrawFunctions<Transparent2d>>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    mut tilemap_meta: ResMut<TilemapMeta>,
    view_uniforms: Res<ViewUniforms>,
    tilemap_pipeline: Res<TilemapPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<TilemapPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    mut image_bind_groups: ResMut<ImageBindGroups>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    mut tilemap_query: Query<(Entity, &MainEntity, &mut ExtractedTilemap)>,
    mut transparent_render_phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
    views: Query<(&ExtractedView, &Msaa), With<ExtractedView>>,
    events: Res<TilemapAssetEvents>,
) {
    // If an image has changed, the GpuImage has (probably) changed
    for event in &events.images {
        match event {
            AssetEvent::Modified { id } | AssetEvent::Removed { id } => {
                image_bind_groups.values.remove(id);
            }
            _ => {}
        };
    }

    let tilemap_meta = &mut tilemap_meta;
    let image_bind_groups = &mut *image_bind_groups;

    let mut visible_chunks: HashSet<ChunkKey> = default();

    for (entity, _main_entity, mut tilemap) in tilemap_query.iter_mut() {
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

        // Yank each chunk's GPU metadata (if one exists) out of the HashMap
        // so that we can pass it into the parallel iterator later.
        // Maybe there is a cleaner way of doing this, but I can't think of one
        // so this will have to do for now.
        let chonks: Vec<(ExtractedChunk, Option<(ChunkKey, ChunkMeta)>)> = tilemap
            .chunks
            .drain(..)
            .map(|c| {
                let entry = tilemap_meta.chunks.remove_entry(&(entity, c.origin));
                (c, entry)
            })
            .collect();

        #[cfg(target_arch = "wasm32")]
        let chonk_iter = chonks.into_iter();
        #[cfg(not(target_arch = "wasm32"))]
        let chonk_iter = chonks.into_par_iter();

        // Process extracted chunks in parallel, updating their metadata
        let results: Vec<(ChunkKey, ChunkMeta)> = chonk_iter
            .map(|(chunk, chunk_meta)| {
                let (key, mut chunk_meta) =
                    chunk_meta.unwrap_or_else(|| ((entity, chunk.origin), ChunkMeta::default()));

                chunk_meta.tile_size = tile_size;
                chunk_meta.texture_size = texture_size;
                chunk_meta.vertices.clear();

                let image_size = texture_size.as_vec2();
                let z = chunk.origin.z as f32;

                for tile in chunk.tiles.iter() {
                    // Calculate vertex data for this item

                    let mut uvs = QUAD_UVS;

                    if tile.flags.contains(TileFlags::FLIP_X) {
                        uvs = [uvs[1], uvs[0], uvs[3], uvs[2]];
                    }

                    if tile.flags.contains(TileFlags::FLIP_Y) {
                        uvs = [uvs[3], uvs[2], uvs[1], uvs[0]];
                    }

                    let tile_uvs = uvs;

                    // If a rect is specified, adjust UVs and the size of the quad
                    let rect = tile.rect.as_rect();
                    let quad_size = rect.size();

                    for uv in &mut uvs {
                        *uv = (rect.min + *uv * quad_size) / image_size;
                    }

                    let tile_pos = tile.pos.as_vec2() * quad_size;

                    // Apply size and global transform
                    let positions =
                        QUAD_VERTEX_POSITIONS.map(|quad_pos| (tile_pos + (quad_pos * quad_size)).extend(z).into());

                    // Store the vertex data and add the item to the render phase
                    let color = tile.color.to_f32_array();

                    for &i in QUAD_INDICES.iter() {
                        chunk_meta.vertices.push(TilemapVertex {
                            position: positions[i],
                            uv: uvs[i].into(),
                            tile_uv: tile_uvs[i].into(),
                            color,
                        });
                    }
                }

                (key, chunk_meta)
            })
            .collect();

        // (Re-)Insert chunk metadata into the HashMap
        for (key, chunk_meta) in results {
            tilemap_meta.chunks.insert(key, chunk_meta);
        }

        visible_chunks.extend(tilemap.visible_chunks.drain(..).map(|pos| (entity, pos)));
    }

    // Clean out cached data for chunks that are not visible anymore
    tilemap_meta.chunks.retain(|k, _| visible_chunks.contains(k));

    // If there are no visible chunks, return immediately
    if tilemap_meta.chunks.is_empty() {
        return;
    }

    let Some(view_binding) = view_uniforms.uniforms.binding() else {
        return;
    };

    tilemap_meta.view_bind_group = Some(render_device.create_bind_group(
        Some("tilemap_view_bind_group"),
        &pipeline_cache.get_bind_group_layout(&tilemap_pipeline.view_layout),
        &[BindGroupEntry {
            binding: 0,
            resource: view_binding,
        }],
    ));

    let draw_tilemap_function = draw_functions.read().get_id::<DrawTilemap>().unwrap();

    // Sort and queue visible chunks per view
    for (view, msaa) in views.iter() {
        let Some(transparent_phase) = transparent_render_phases.get_mut(&view.retained_view_entity) else {
            continue;
        };

        let key = TilemapPipelineKey::from_msaa_samples(msaa.samples());
        let pipeline = pipelines.specialize(&pipeline_cache, &tilemap_pipeline, key);

        // Look up transform, image_handle_id, and MainEntity directly from the query
        let mut sorted_chunks: Vec<_> = tilemap_meta
            .chunks
            .iter_mut()
            .filter_map(|(key, chunk_meta)| {
                let (_, main_entity, tilemap) = tilemap_query.get(key.0).ok()?;

                Some((
                    key,
                    *main_entity,
                    tilemap.transform,
                    tilemap.image_handle_id,
                    chunk_meta,
                ))
            })
            .collect();

        sorted_chunks.sort_unstable_by(|((_, a), _, att, _, _), ((_, b), _, btt, _, _)| {
            match att.translation().z.partial_cmp(&btt.translation().z) {
                Some(Ordering::Equal) | None => a.z.cmp(&b.z),
                Some(other) => other,
            }
        });

        transparent_phase.items.reserve(sorted_chunks.len());

        for (key, main_entity, tilemap_transform, image_handle_id, chunk_meta) in sorted_chunks {
            chunk_meta.tilemap_gpu_data.clear();
            chunk_meta.tilemap_gpu_data.push(&TilemapGpuData {
                transform: tilemap_transform.to_matrix(),
                tile_size: chunk_meta.tile_size.as_vec2(),
                texture_size: chunk_meta.texture_size.as_vec2(),
            });

            chunk_meta.tilemap_gpu_data.write_buffer(&render_device, &render_queue);
            chunk_meta.vertices.write_buffer(&render_device, &render_queue);

            chunk_meta.tilemap_gpu_data_bind_group = Some(render_device.create_bind_group(
                Some("tilemap_gpu_data_bind_group"),
                &pipeline_cache.get_bind_group_layout(&tilemap_pipeline.tilemap_gpu_data_layout),
                &[BindGroupEntry {
                    binding: 0,
                    resource: chunk_meta.tilemap_gpu_data.binding().unwrap(),
                }],
            ));

            // These items will be sorted by depth with other phase items
            let sort_key = FloatOrd(tilemap_transform.translation().z);
            let vertex_count = chunk_meta.vertices.len() as u32;

            let batch_entity = commands
                .spawn(TilemapBatch {
                    chunk_key: *key,
                    image_handle_id,
                    range: 0..vertex_count,
                })
                .id();

            transparent_phase.add_transient(Transparent2d {
                draw_function: draw_tilemap_function,
                pipeline,
                entity: (batch_entity, main_entity),
                sort_key,
                batch_range: 0..1,
                extracted_index: usize::MAX,
                extra_index: PhaseItemExtraIndex::None,
                indexed: false,
            });
        }
    }
}
