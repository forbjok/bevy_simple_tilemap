struct View {
    view_proj: mat4x4<f32>,
    world_position: vec3<f32>,
}

@group(0) @binding(0)
var<uniform> view: View;

struct VertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) tile_uv: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

struct TilemapGpuData {
    transform: mat4x4<f32>,
    tile_size: vec2<f32>,
    texture_size: vec2<f32>,
}

@group(2) @binding(0)
var<uniform> tilemap: TilemapGpuData;

const FLIP_X: u32 = 1u;
const FLIP_Y: u32 = 2u;

@vertex
fn vertex(
    // Per-vertex (slot 0)
    @location(0) quad_pos: vec2<f32>,
    @location(1) quad_uv: vec2<f32>,
    // Per-instance (slot 1)
    @location(2) instance_pos: vec3<f32>,
    @location(3) instance_uv_rect: vec4<f32>,
    @location(4) instance_color: vec4<f32>,
    @location(5) instance_flags: u32,
) -> VertexOutput {
    var out: VertexOutput;

    var tile_uv = quad_uv;
    if (instance_flags & FLIP_X) != 0u {
        tile_uv.x = 1.0 - tile_uv.x;
    }
    if (instance_flags & FLIP_Y) != 0u {
        tile_uv.y = 1.0 - tile_uv.y;
    }

    // instance_uv_rect = (min.x, min.y, size.x, size.y) in normalized [0..1] atlas coordinates
    out.uv = instance_uv_rect.xy + tile_uv * instance_uv_rect.zw;
    out.tile_uv = tile_uv;

    // Derive quad pixel size from normalized UV size * texture_size
    let quad_size = instance_uv_rect.zw * tilemap.texture_size;
    let local_xy = (instance_pos.xy + quad_pos) * quad_size;

    out.position = view.view_proj * tilemap.transform * vec4<f32>(local_xy, instance_pos.z, 1.0);
    out.color = instance_color;

    return out;
}

@group(1) @binding(0)
var sprite_texture: texture_2d<f32>;
@group(1) @binding(1)
var sprite_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let half_texture_pixel_size_u = 0.5 / tilemap.texture_size.x;
    let half_texture_pixel_size_v = 0.5 / tilemap.texture_size.y;
    let half_tile_pixel_size_u = 0.5 / tilemap.tile_size.x;
    let half_tile_pixel_size_v = 0.5 / tilemap.tile_size.y;

    // Offset the UV 1/2 pixel from the sides of the tile, so that the sampler doesn't bleed onto
    // adjacent tiles at the edges.
    var uv_offset = vec2<f32>(0.0, 0.0);

    if in.tile_uv.x < half_tile_pixel_size_u {
        uv_offset.x = half_texture_pixel_size_u;
    } else if in.tile_uv.x > (1.0 - half_tile_pixel_size_u) {
        uv_offset.x = -half_texture_pixel_size_u;
    }

    if in.tile_uv.y < half_tile_pixel_size_v {
        uv_offset.y = half_texture_pixel_size_v;
    } else if in.tile_uv.y > (1.0 - half_tile_pixel_size_v) {
        uv_offset.y = -half_texture_pixel_size_v;
    }

    var color = in.color * textureSample(sprite_texture, sprite_sampler, in.uv + uv_offset);

    return color;
}
