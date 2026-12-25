use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SceneUniforms {
    pub time: f32,
    pub aspect_ratio: f32,
    pub density: f32,
    pub amplitude: f32,
}

impl SceneUniforms {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            time: 0.0,
            aspect_ratio: width as f32 / height.max(1) as f32,
            density: 1.5,
            amplitude: 0.40,
        }
    }
}
