use aetherwave_waves::{PARTIAL_COUNT, SpectralProfile};
use bytemuck::{Pod, Zeroable};
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SceneUniforms {
    pub time: f32,
    pub aspect_ratio: f32,
    pub density: f32,
    pub amplitude: f32,
    pub waves: [[f32; 4]; 4],
}

pub const DEFAULT_WAVES: [[f32; 4]; 4] = [
    [1.5, 0.4, 0.7, 0.0],
    [0.5, -0.15, 0.3, 0.0],
    [3.0, 1.0, 0.6, 0.0],
    [5.0, -0.7, 0.2, 0.0],
];

impl SceneUniforms {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            time: 0.0,
            aspect_ratio: width as f32 / height.max(1) as f32,
            density: 1.5,
            amplitude: 0.40,
            waves: DEFAULT_WAVES,
        }
    }

    pub fn blend_waves(&mut self, target: &[[f32; 4]; PARTIAL_COUNT], blend: f32) {
        let blend = blend.clamp(0.0, 1.0);

        self.waves = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let start = DEFAULT_WAVES[i][j];
                let end = target[i][j];

                start + (end - start) * blend
            })
        });
    }
}

const _: () = {
    assert!(std::mem::size_of::<SceneUniforms>() == 80);

    assert!(std::mem::offset_of!(SceneUniforms, waves) == 16);
};

pub fn spectral_waves(profile: &SpectralProfile) -> [[f32; 4]; PARTIAL_COUNT] {
    std::array::from_fn(|index| {
        let partial = profile.partials[index];

        let time_scale = if index < 2 { 1.0 } else { 0.125 };

        let gain = if index < 2 { 16.0 } else { 4.0 };

        [
            f32::from(partial.harmonic) * 0.5,
            partial.drift as f32 / time_scale,
            partial.amplitude * gain,
            partial.phase * TAU,
        ]
    })
}
