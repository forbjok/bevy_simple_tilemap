use bevy::ecs::prelude::*;
use bevy::extract::MainEntity;
use bevy::math::FloatOrd;
use bevy::prelude::*;
use bevy::render::render_phase::{DrawFunctions, PhaseItemExtraIndex, ViewSortedRenderPhases};
use bevy::render::render_resource::{PipelineCache, SpecializedRenderPipelines};
use bevy::render::view::ExtractedView;
use bevy::ui_render::TransparentUi;

use crate::render::queue::LAYER_Z_EPSILON;

use super::draw::DrawTilemap;
use super::pipeline::{TilemapPipeline, TilemapPipelineKey};
use super::*;

#[allow(clippy::too_many_arguments)]
pub fn queue_ui_tilemaps(
    mut commands: Commands,
    draw_functions: Res<DrawFunctions<TransparentUi>>,
    tilemap_pipeline: Res<TilemapPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<TilemapPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    ui_tilemap_query: Query<(Entity, &MainEntity, &ExtractedTilemap, &ExtractedUiTilemap)>,
    mut transparent_ui_phases: ResMut<ViewSortedRenderPhases<TransparentUi>>,
    views: Query<(&ExtractedView, &Msaa)>,
) {
    let draw_ui_function = draw_functions.read().get_id::<DrawTilemap>().unwrap();

    let mut sorted_ui_chunks: Vec<_> = ui_tilemap_query
        .iter()
        .flat_map(|(entity, main_entity, tilemap, ui_tilemap)| {
            tilemap.visible_chunks.iter().map(move |&chunk_origin| {
                (
                    (entity, chunk_origin),
                    *main_entity,
                    ui_tilemap.stack_index,
                    tilemap.image_handle_id,
                )
            })
        })
        .collect();

    if sorted_ui_chunks.is_empty() {
        return;
    }

    sorted_ui_chunks.sort_unstable_by(|((a_ent, a), _, a_stack, _), ((b_ent, b), _, b_stack, _)| {
        a_stack
            .cmp(b_stack)
            .then_with(|| a.z.cmp(&b.z))
            .then_with(|| a_ent.cmp(b_ent))
    });

    for (retained_view_entity, transparent_ui_phase) in transparent_ui_phases.iter_mut() {
        let msaa_samples = views
            .iter()
            .find(|(view, _)| view.retained_view_entity == *retained_view_entity)
            .map(|(_, msaa)| msaa.samples())
            .unwrap_or(1);

        let key = TilemapPipelineKey::from_msaa_samples(msaa_samples) | TilemapPipelineKey::UI;
        let pipeline = pipelines.specialize(&pipeline_cache, &tilemap_pipeline, key);

        transparent_ui_phase.items.reserve(sorted_ui_chunks.len());

        for (key, main_entity, stack_index, image_handle_id) in &sorted_ui_chunks {
            let sort_key = FloatOrd(*stack_index as f32 + (key.1.z as f32 * LAYER_Z_EPSILON));

            let batch_entity = commands
                .spawn(TilemapBatch {
                    tilemap_entity: key.0,
                    chunk_origin: key.1,
                    image_handle_id: *image_handle_id,
                })
                .id();

            transparent_ui_phase.add_transient(TransparentUi {
                draw_function: draw_ui_function,
                pipeline,
                entity: (batch_entity, *main_entity),
                sort_key,
                batch_range: 0..1,
                extra_index: PhaseItemExtraIndex::None,
                indexed: false,
            });
        }
    }
}
