use super::*;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::*;
use bevy::render::render_phase::PhaseItem;
use bevy::render::render_phase::{RenderCommand, RenderCommandResult, SetItemPipeline};
use bevy::render::render_resource::IndexFormat;
use bevy::render::{render_phase::TrackedRenderPass, view::ViewUniformOffset};

pub type DrawTilemap = (
    SetItemPipeline,
    SetTilemapViewBindGroup<0>,
    SetTilemapTextureBindGroup<1>,
    SetTilemapTileGpuDataBindGroup<2>,
    SetVertexBuffer,
    DrawTilemapBatch,
);

pub struct SetTilemapViewBindGroup<const I: usize>;
impl<P: PhaseItem, const I: usize> RenderCommand<P> for SetTilemapViewBindGroup<I> {
    type Param = SRes<TilemapMeta>;
    type ViewQuery = Read<ViewUniformOffset>;
    type ItemQuery = ();

    fn render<'w>(
        _item: &P,
        view_uniform: &'_ ViewUniformOffset,
        _entity: Option<()>,
        tilemap_meta: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(view_bind_group) = tilemap_meta.into_inner().view_bind_group.as_ref() else {
            return RenderCommandResult::Skip;
        };

        pass.set_bind_group(I, view_bind_group, &[view_uniform.offset]);

        RenderCommandResult::Success
    }
}

pub struct SetTilemapTextureBindGroup<const I: usize>;
impl<P: PhaseItem, const I: usize> RenderCommand<P> for SetTilemapTextureBindGroup<I> {
    type Param = (SRes<ImageBindGroups>, SQuery<Read<TilemapBatch>>);
    type ViewQuery = ();
    type ItemQuery = Entity;

    fn render<'w>(
        _item: &P,
        _view: (),
        entity: Option<Entity>,
        (image_bind_groups, query_batch): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(entity) = entity else {
            return RenderCommandResult::Skip;
        };

        let batch = query_batch.get(entity).unwrap();
        let Some(image_bind_group) = image_bind_groups.into_inner().values.get(&batch.image_handle_id) else {
            return RenderCommandResult::Skip;
        };

        pass.set_bind_group(I, image_bind_group, &[]);

        RenderCommandResult::Success
    }
}

pub struct SetTilemapTileGpuDataBindGroup<const I: usize>;
impl<P: PhaseItem, const I: usize> RenderCommand<P> for SetTilemapTileGpuDataBindGroup<I> {
    type Param = (SQuery<Read<TilemapRenderData>>, SQuery<Read<TilemapBatch>>);
    type ViewQuery = ();
    type ItemQuery = Entity;

    fn render<'w>(
        _item: &P,
        _view: (),
        entity: Option<Entity>,
        (query_render_data, query_batch): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(entity) = entity else {
            return RenderCommandResult::Skip;
        };

        let batch = query_batch.get(entity).unwrap();

        let Ok(render_data) = query_render_data.get_inner(batch.tilemap_entity) else {
            return RenderCommandResult::Skip;
        };

        let Some(chunk_meta) = render_data.chunks.get(&batch.chunk_origin) else {
            return RenderCommandResult::Skip;
        };

        let Some(gpu_data_bind_group) = chunk_meta.tilemap_gpu_data_bind_group.as_ref() else {
            return RenderCommandResult::Skip;
        };

        pass.set_bind_group(I, gpu_data_bind_group, &[0]);

        RenderCommandResult::Success
    }
}

pub struct SetVertexBuffer;
impl<P: PhaseItem> RenderCommand<P> for SetVertexBuffer {
    type Param = (
        SRes<TilemapMeta>,
        SQuery<Read<TilemapRenderData>>,
        SQuery<Read<TilemapBatch>>,
    );
    type ViewQuery = ();
    type ItemQuery = Entity;

    fn render<'w>(
        _item: &P,
        _view: (),
        entity: Option<Entity>,
        (tilemap_meta, query_render_data, query_batch): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(entity) = entity else {
            return RenderCommandResult::Skip;
        };

        let batch = query_batch.get(entity).unwrap();
        let tilemap_meta = tilemap_meta.into_inner();

        let Ok(render_data) = query_render_data.get_inner(batch.tilemap_entity) else {
            return RenderCommandResult::Skip;
        };

        let Some(chunk_meta) = render_data.chunks.get(&batch.chunk_origin) else {
            return RenderCommandResult::Skip;
        };

        let Some(instance_buffer) = chunk_meta.instances.buffer() else {
            return RenderCommandResult::Skip;
        };

        pass.set_vertex_buffer(0, tilemap_meta.quad_vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, instance_buffer.slice(..));
        pass.set_index_buffer(tilemap_meta.quad_index_buffer.slice(..), IndexFormat::Uint16);

        RenderCommandResult::Success
    }
}

pub struct DrawTilemapBatch;
impl<P: PhaseItem> RenderCommand<P> for DrawTilemapBatch {
    type Param = (SQuery<Read<TilemapRenderData>>, SQuery<Read<TilemapBatch>>);
    type ViewQuery = ();
    type ItemQuery = Entity;

    fn render<'w>(
        _item: &P,
        _view: (),
        entity: Option<Entity>,
        (query_render_data, query_batch): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let Some(entity) = entity else {
            return RenderCommandResult::Skip;
        };

        let batch = query_batch.get(entity).unwrap();

        let Ok(render_data) = query_render_data.get_inner(batch.tilemap_entity) else {
            return RenderCommandResult::Skip;
        };

        let Some(chunk_meta) = render_data.chunks.get(&batch.chunk_origin) else {
            return RenderCommandResult::Skip;
        };

        let instance_count = chunk_meta.instances.len() as u32;
        if instance_count > 0 {
            pass.draw_indexed(0..6, 0, 0..instance_count);
        }

        RenderCommandResult::Success
    }
}
