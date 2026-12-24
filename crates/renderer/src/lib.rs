//! The deferred graphics boundary.
//! Deliberately no GPU initialisation on the critical HTML response path.

/// Source for the planned procedural full-screen shader.
pub const SPECTRUM_SHADER: &str = include_str!("../../../shaders/spectrum.wgsl");

#[test]
fn shader_source_exists() {
    assert!(SPECTRUM_SHADER.contains("@fragment"));
}
