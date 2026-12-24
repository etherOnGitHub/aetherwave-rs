// Output from the vertex stage.
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// Generate a fullscreen triangle without a vertex buffer.
@vertex
fn vs_main(
    @builtin(vertex_index) index: u32
) -> VertexOutput {
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 3.0, -1.0),
        vec2<f32>(-1.0,  3.0)
    );

    let position = positions[index];

    var output: VertexOutput;

    output.position = vec4<f32>(
        position,
        0.0,
        1.0
    );

    // Convert clip-space coordinates into UV coordinates.
    output.uv = position * 0.5 + 0.5;

    return output;
}

// Generate the spectral field for every visible pixel.
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;

    // Combine mathematical waves.
    let wave_a = sin(uv.x * 12.0 + uv.y * 4.0);
    let wave_b = cos(uv.x * 5.0 - uv.y * 9.0);

    // Deform a series of horizontal contours.
    let field = uv.y
        + wave_a * 0.12
        + wave_b * 0.08;

    // Generate repeating contour lines.
    let contour = abs(
        fract(field * 35.0) - 0.5
    );

    // Use screen-space derivatives to soften line edges.
    let aa = max(fwidth(field * 35.0), 0.001);

    let line = 1.0 - smoothstep(
        0.025,
        0.025 + aa,
        contour
    );

    // Aetherwave colour palette.
    let background = vec3<f32>(0.003, 0.003, 0.003);
    let blue = vec3<f32>(0.025, 0.14, 0.85);
    let ice = vec3<f32>(0.38, 0.74, 1.0);
    let red = vec3<f32>(0.79, 0.11, 0.065);

    // Calculate colour distribution across the field.
    let energy = 0.5 + 0.5 * wave_a * wave_b;

    let cool = mix(blue, ice, energy);

    let heat = smoothstep(
        0.82,
        0.98,
        energy
    );

    let colour = mix(cool, red, heat);

    return vec4<f32>(
        background + colour * line,
        1.0
    );
}