use bevy::core_pipeline::core_2d::Transparent2d;
use bevy::ecs::prelude::*;
use bevy::extract::MainEntity;
use bevy::math::FloatOrd;
use bevy::prelude::*;
use bevy::render::render_phase::{DrawFunctions, PhaseItemExtraIndex, ViewSortedRenderPhases};
use bevy::render::render_resource::{PipelineCache, SpecializedRenderPipelines};
use bevy::render::view::ExtractedView;

use super::draw::DrawTilemap;
use super::pipeline::{TilemapPipeline, TilemapPipelineKey};
use super::*;

pub const LAYER_Z_EPSILON: f32 = 1e-4;

#[cfg(feature = "ui")]
type WorldTilemapFilter = Without<ExtractedUiTilemap>;
#[cfg(not(feature = "ui"))]
type WorldTilemapFilter = ();

#[allow(clippy::too_many_arguments)]
pub fn queue_tilemaps(
    mut commands: Commands,
    draw_functions: Res<DrawFunctions<Transparent2d>>,
    tilemap_pipeline: Res<TilemapPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<TilemapPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    tilemap_query: Query<(Entity, &MainEntity, &ExtractedTilemap), WorldTilemapFilter>,
    mut transparent_render_phases: ResMut<ViewSortedRenderPhases<Transparent2d>>,
    views: Query<(&ExtractedView, &Msaa, Option<&RenderLayers>), With<ExtractedView>>,
) {
    let draw_tilemap_function = draw_functions.read().get_id::<DrawTilemap>().unwrap();

    // Collect and sort all visible chunks across extracted tilemaps once
    let mut sorted_chunks: Vec<_> = tilemap_query
        .iter()
        .flat_map(|(entity, main_entity, tilemap)| {
            tilemap.visible_chunks.iter().map(move |&chunk_origin| {
                (
                    (entity, chunk_origin),
                    *main_entity,
                    tilemap.transform,
                    tilemap.image_handle_id,
                    tilemap.render_layers.clone(),
                )
            })
        })
        .collect();

    if sorted_chunks.is_empty() {
        return;
    }

    sorted_chunks.sort_unstable_by(|((a_ent, a), _, att, _, _), ((b_ent, b), _, btt, _, _)| {
        att.translation()
            .z
            .total_cmp(&btt.translation().z)
            .then_with(|| a.z.cmp(&b.z))
            .then_with(|| a_ent.cmp(b_ent))
    });

    // Queue visible chunks per view
    for (view, msaa, view_layers) in views.iter() {
        let Some(transparent_phase) = transparent_render_phases.get_mut(&view.retained_view_entity) else {
            continue;
        };

        let view_layers = view_layers.cloned().unwrap_or_default();
        let key = TilemapPipelineKey::from_msaa_samples(msaa.samples());
        let pipeline = pipelines.specialize(&pipeline_cache, &tilemap_pipeline, key);

        transparent_phase.items.reserve(sorted_chunks.len());

        for (key, main_entity, tilemap_transform, image_handle_id, tilemap_layers) in &sorted_chunks {
            if !view_layers.intersects(tilemap_layers) {
                continue;
            }

            let sort_key = FloatOrd(tilemap_transform.translation().z + (key.1.z as f32 * LAYER_Z_EPSILON));

            let batch_entity = commands
                .spawn(TilemapBatch {
                    tilemap_entity: key.0,
                    chunk_origin: key.1,
                    image_handle_id: *image_handle_id,
                })
                .id();

            transparent_phase.add_transient(Transparent2d {
                draw_function: draw_tilemap_function,
                pipeline,
                entity: (batch_entity, *main_entity),
                sort_key,
                batch_range: 0..1,
                extracted_index: usize::MAX,
                extra_index: PhaseItemExtraIndex::None,
                indexed: false,
            });
        }
    }
}
