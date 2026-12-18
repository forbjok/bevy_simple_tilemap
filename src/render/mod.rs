use bevy::{
    asset::uuid_handle,
    camera::visibility::RenderLayers,
    color::LinearRgba,
    ecs::world::FromWorld,
    math::{IVec2, IVec3, Mat4, URect, UVec2, Vec2},
    platform::collections::HashMap,
    prelude::{AssetEvent, AssetId, Component, Entity, GlobalTransform, Handle, Image, Resource, Shader},
    render::{
        render_resource::{
            BindGroup, Buffer, BufferInitDescriptor, BufferUsages, DynamicUniformBuffer, RawBufferVec, ShaderType,
        },
        renderer::RenderDevice,
    },
};
use bytemuck::{Pod, Zeroable};

use crate::TileFlags;

pub mod draw;
pub mod extract;
pub mod pipeline;
pub mod prepare;
pub mod queue;

#[cfg(feature = "ui")]
pub mod extract_ui;

#[cfg(feature = "ui")]
pub mod queue_ui;

pub const TILEMAP_SHADER_HANDLE: Handle<Shader> = uuid_handle!("3f7c8913-f14a-40cb-b044-4916400481e2");

pub struct ExtractedTile {
    pub pos: IVec2,
    pub rect: URect,
    pub color: LinearRgba,
    pub flags: TileFlags,
}

pub struct ExtractedChunk {
    pub origin: IVec3,
    pub tiles: Vec<ExtractedTile>,
    pub revision: u16,
}

#[derive(Component)]
pub struct ExtractedTilemap {
    pub transform: GlobalTransform,
    pub image_handle_id: AssetId<Image>,
    pub tile_size: UVec2,
    pub chunks: Vec<ExtractedChunk>,
    pub visible_chunks: Vec<IVec3>,
    pub render_layers: RenderLayers,
}

#[cfg(feature = "ui")]
#[derive(Component)]
pub struct ExtractedUiTilemap {
    pub stack_index: usize,
}

#[derive(Default, Resource)]
pub struct TilemapAssetEvents {
    pub images: Vec<AssetEvent<Image>>,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct TileInstance {
    pub position: [f32; 2], // Tile grid/world position (x, y)
    pub uv_rect: [f32; 4],  // [uv_min.x, uv_min.y, uv_size.x, uv_size.y] in normalized atlas space
    pub color: [f32; 4],    // RGBA tint
    pub flags: u32,         // TileFlags bits (FLIP_X, FLIP_Y)
}

#[repr(C)]
#[derive(Copy, Clone, Default, ShaderType)]
pub struct TilemapGpuData {
    pub transform: Mat4,
    pub tile_size: Vec2,
    pub texture_size: Vec2,
    pub z: f32,
}

pub struct ChunkMeta {
    instances: RawBufferVec<TileInstance>,
    tilemap_gpu_data: DynamicUniformBuffer<TilemapGpuData>,
    tilemap_gpu_data_bind_group: Option<BindGroup>,
    texture_size: UVec2,
    tile_size: UVec2,
    revision: u16,
    dirty: bool,
}

impl Default for ChunkMeta {
    fn default() -> Self {
        Self {
            instances: RawBufferVec::new(BufferUsages::VERTEX),
            tilemap_gpu_data: DynamicUniformBuffer::default(),
            tilemap_gpu_data_bind_group: None,
            texture_size: UVec2::ZERO,
            tile_size: UVec2::ZERO,
            revision: 0,
            dirty: false,
        }
    }
}

#[derive(Component, Default)]
pub struct TilemapRenderData {
    pub chunks: HashMap<IVec3, ChunkMeta>,
}

#[derive(Resource)]
pub struct TilemapMeta {
    view_bind_group: Option<BindGroup>,
    quad_vertex_buffer: Buffer,
    quad_index_buffer: Buffer,
}

#[derive(Component, PartialEq, Clone, Eq)]
pub struct TilemapBatch {
    image_handle_id: AssetId<Image>,
    pub tilemap_entity: Entity,
    pub chunk_origin: IVec3,
}

#[derive(Default, Resource)]
pub struct ImageBindGroups {
    values: HashMap<AssetId<Image>, BindGroup>,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct QuadVertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
}

pub const QUAD_VERTICES: [QuadVertex; 4] = [
    QuadVertex {
        position: [-0.5, -0.5],
        uv: [0.0, 1.0],
    },
    QuadVertex {
        position: [0.5, -0.5],
        uv: [1.0, 1.0],
    },
    QuadVertex {
        position: [0.5, 0.5],
        uv: [1.0, 0.0],
    },
    QuadVertex {
        position: [-0.5, 0.5],
        uv: [0.0, 0.0],
    },
];

pub const QUAD_INDICES: [u16; 6] = [0, 2, 3, 0, 1, 2];

impl FromWorld for TilemapMeta {
    fn from_world(world: &mut bevy::ecs::world::World) -> Self {
        let render_device = world.resource::<RenderDevice>();

        let quad_vertex_buffer = render_device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("tilemap_quad_vertex_buffer"),
            contents: bytemuck::cast_slice(&QUAD_VERTICES),
            usage: BufferUsages::VERTEX,
        });

        let quad_index_buffer = render_device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("tilemap_quad_index_buffer"),
            contents: bytemuck::cast_slice(&QUAD_INDICES),
            usage: BufferUsages::INDEX,
        });

        Self {
            view_bind_group: None,
            quad_vertex_buffer,
            quad_index_buffer,
        }
    }
}
