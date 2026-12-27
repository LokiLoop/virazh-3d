//! Asset formats: shared vertex layout, VCAR car models, VPRP prop packs.

pub mod vcar;
pub mod vprop;

/// Vertex shared by every pipeline.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    /// uv.x == 1 marks "paintable" body panels; uv is otherwise free (road uses [x, s]).
    pub uv: [f32; 2],
    /// >= 0: lit with emissive blend. -1: road paint shader. -2: sea shader.
    pub kind: f32,
}

impl Vertex {
    pub const STRIDE: u64 = std::mem::size_of::<Vertex>() as u64;
}
