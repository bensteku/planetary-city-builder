import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct DopplerShiftSettings {
    // x: signed relativistic beta in [-0.85, 0.85] (>0 zooming in = blueshift, <0 zooming out = redshift)
    // y: viewport aspect ratio
    // z: radial chromatic aberration strength
    // w: overall effect gain
    params: vec4<f32>,
}

@group(0) @binding(0)
var source_texture: texture_2d<f32>;
@group(0) @binding(1)
var source_sampler: sampler;
@group(0) @binding(2)
var<uniform> settings: DopplerShiftSettings;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let beta = clamp(settings.params.x, -0.85, 0.85);
    let abs_beta = abs(beta);
    if (abs_beta < 0.002) {
        return textureSampleLevel(source_texture, source_sampler, in.uv, 0.0);
    }

    let aspect = max(settings.params.y, 0.001);
    let chroma_strength = settings.params.z;
    let gain = settings.params.w;

    // Centered ray offset for special-relativistic angle-dependent Doppler shift
    let centered = in.uv - vec2<f32>(0.5, 0.5);
    let aspect_centered = vec2<f32>(centered.x * aspect, centered.y);
    let radius = length(aspect_centered);

    // Subtle radial chromatic dispersion at relativistic zoom speeds (keeps center crisp)
    let radial_dir = centered / max(length(centered), 0.0001);
    let chroma_offset = radial_dir * (abs_beta * radius * chroma_strength);
    let uv_r = clamp(in.uv + chroma_offset * select(-1.0, 1.0, beta > 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_g = in.uv;
    let uv_b = clamp(in.uv - chroma_offset * select(-1.0, 1.0, beta > 0.0), vec2<f32>(0.0), vec2<f32>(1.0));

    let sample_r = textureSampleLevel(source_texture, source_sampler, uv_r, 0.0);
    let sample_g = textureSampleLevel(source_texture, source_sampler, uv_g, 0.0);
    let sample_b = textureSampleLevel(source_texture, source_sampler, uv_b, 0.0);
    let base_rgb = vec3<f32>(sample_r.r, sample_g.g, sample_b.b);

    // Special-relativistic Doppler factor D = 1 / (gamma * (1 - beta * cos(theta)))
    let cos_theta = 1.0 / sqrt(1.0 + dot(aspect_centered, aspect_centered) * 0.85);
    let inv_gamma = sqrt(max(1.0 - beta * beta, 0.05));
    let doppler_factor = inv_gamma / max(1.0 - beta * cos_theta, 0.12);
    let shift = clamp(log(doppler_factor) * gain, -1.35, 1.35);

    var shifted = base_rgb;
    if (shift > 0.0) {
        // Blueshift (zooming IN at relativistic speed): shift spectrum toward cyan/blue/violet
        let amount = clamp(shift, 0.0, 1.0);
        let blue_shifted = vec3<f32>(
            base_rgb.r * (1.0 - 0.58 * amount) + base_rgb.g * (0.14 * amount),
            base_rgb.g * (1.0 - 0.10 * amount) + base_rgb.r * (0.34 * amount) + base_rgb.b * (0.12 * amount),
            base_rgb.b * (1.0 + 0.62 * amount) + base_rgb.g * (0.42 * amount) + base_rgb.r * (0.18 * amount),
        );
        // Subtle relativistic headlight beaming toward the forward center
        let beaming = 1.0 + amount * (0.16 * cos_theta);
        shifted = blue_shifted * beaming;
    } else {
        // Redshift (zooming OUT at relativistic speed): shift spectrum toward amber/crimson/infrared
        let amount = clamp(-shift, 0.0, 1.0);
        let red_shifted = vec3<f32>(
            base_rgb.r * (1.0 + 0.65 * amount) + base_rgb.g * (0.40 * amount) + base_rgb.b * (0.18 * amount),
            base_rgb.g * (1.0 - 0.24 * amount) + base_rgb.b * (0.28 * amount),
            base_rgb.b * (1.0 - 0.68 * amount),
        );
        let beaming = 1.0 - amount * (0.10 * cos_theta);
        shifted = red_shifted * beaming;
    }

    // Subtle edge warp glow tinted by shift polarity
    let edge_vignette = smoothstep(0.28, 0.95, radius) * abs_beta * 0.14;
    let warp_tint = select(
        vec3<f32>(0.55, 0.09, 0.03),
        vec3<f32>(0.08, 0.30, 0.68),
        beta > 0.0,
    );
    let final_rgb = max(shifted, vec3<f32>(0.0)) + warp_tint * edge_vignette;

    return vec4<f32>(final_rgb, sample_g.a);
}
