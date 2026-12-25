struct SceneUniforms {
    time: f32,
    aspect_ratio: f32,
    density: f32,
    amplitude: f32,
}

@group(0) @binding(0)
var<uniform> scene: SceneUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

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
    output.position = vec4<f32>(position, 0.0, 1.0);
    output.uv = position * 0.5 + 0.5;

    return output;
}

fn oscillator(
    x: f32,
    time: f32,
    frequency: f32,
    speed: f32,
    amplitude: f32
) -> f32 {
    return sin(x * frequency + time * speed) * amplitude;
}

fn master_oscillator(
    x: f32,
    time: f32
) -> f32 {
    let amplitude = 0.15;
    let frequency = 1.5;
    let speed = 0.4;

    let primary = oscillator(
        x, time, frequency, speed, 0.7
    );

    let secondary = oscillator(
        x, time, frequency / 3.0, -speed * 0.375, 0.3
    );

    return (primary + secondary) * amplitude;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let t = scene.time * 0.125;

    let x = (uv.x - 0.5) * scene.aspect_ratio;

    let master_wave = master_oscillator(x, scene.time);

    let perspective = 2.0;
    let line_count = 100.0;
    let line_thickness = 0.001;
    let horizon = 0.75;
    let band_height = 0.60;
    let edge_fade = 0.2;

    let dynamic_horizon = horizon + master_wave;

    let screen_depth =
        (dynamic_horizon - uv.y) / band_height;

    let safe_depth = clamp(screen_depth, 0.0001, 1.0);
    let depth = pow(safe_depth, 1.0 / perspective);

    let band_mask =
        smoothstep(0.0, edge_fade, screen_depth)
        * (1.0 - smoothstep(
            1.0 - edge_fade,
            1.0,
            screen_depth
        ));

    let wave_a = oscillator(
        x, t, 3.0, 1.0, 0.6
    );

    let wave_b = oscillator(
        x, t, 5.0, -0.7, 0.2
    );

    let internal_a = oscillator(
        x + depth * 4.0 / 3.0,
        t, 3.0, 1.0, 0.6
    );

    let internal_b = oscillator(
        x - depth * 2.0 / 5.0,
        t, 5.0, -0.7, 0.2
    );

    let displacement =
        (internal_a + internal_b)
        * scene.amplitude
        * depth;

    let field = (depth + displacement) * line_count;
    let contour = abs(fract(field + 0.5) - 0.5);

    let aa = max(fwidth(field), 0.001);

    let core = 1.0 - smoothstep(
        line_thickness,
        line_thickness + aa,
        contour
    );

    let glow = exp(-contour * contour * 35.0);

    let distance_fade = smoothstep(0.0, 0.25, depth);
    let resolution_fade =
        1.0 - smoothstep(0.25, 0.75, aa);

    let blue = vec3<f32>(0.025, 0.14, 0.85);
    let ice = vec3<f32>(0.38, 0.74, 1.0);
    let red = vec3<f32>(0.79, 0.11, 0.065);

    let cool = mix(
        blue,
        ice,
        smoothstep(0.1, 0.75, uv.x)
    );

    let colour = mix(
        cool,
        red,
        smoothstep(0.75, 1.0, uv.x)
    );

    let intensity =
        (core * 0.8 + glow * 0.12)
        * distance_fade
        * resolution_fade
        * band_mask;

    let alpha = clamp(intensity, 0.0, 1.0);

    return vec4<f32>(colour * alpha, alpha);
}