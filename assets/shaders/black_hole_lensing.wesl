import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct BlackHoleLensingSettings {
    lens: vec4<f32>,
    view: vec4<f32>,
}

@group(0) @binding(0)
var source_texture: texture_2d<f32>;
@group(0) @binding(1)
var source_sampler: sampler;
@group(0) @binding(2)
var scene_depth: texture_depth_multisampled_2d;
@group(0) @binding(3)
var<uniform> settings: BlackHoleLensingSettings;

fn nearest_depth(pixel: vec2<i32>) -> f32 {
    return max(
        max(
            textureLoad(scene_depth, pixel, 0),
            textureLoad(scene_depth, pixel, 1),
        ),
        max(
            textureLoad(scene_depth, pixel, 2),
            textureLoad(scene_depth, pixel, 3),
        ),
    );
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let original_color = textureSampleLevel(source_texture, source_sampler, in.uv, 0.0);
    let lens_radius = settings.lens.z;
    let strength = settings.lens.w;
    if (settings.view.z < 0.5 || strength <= 0.0 || lens_radius <= 0.0) {
        return original_color;
    }

    let aspect = max(settings.view.y, 0.001);
    let uv_delta = vec2<f32>(
        (in.uv.x - settings.lens.x) * aspect,
        in.uv.y - settings.lens.y,
    );
    let radius = length(uv_delta);
    let normalized_radius = radius / lens_radius;
    if (normalized_radius >= 3.8) {
        return original_color;
    }

    let dimensions = vec2<f32>(textureDimensions(scene_depth));
    let maximum_pixel = dimensions - vec2<f32>(1.0);
    let current_pixel = vec2<i32>(clamp(in.uv * dimensions, vec2<f32>(0.0), maximum_pixel));
    let black_hole_depth = settings.view.x;
    let current_depth = nearest_depth(current_pixel);

    // Keep an opaque object between the camera and the black hole in front of the lens.
    if (current_depth > black_hole_depth + 0.00001) {
        return original_color;
    }

    // Preserve the black-hole shadow instead of sampling bright material across its center.
    if (radius <= settings.view.w) {
        return vec4<f32>(0.0, 0.0, 0.0, original_color.a);
    }

    let direction = uv_delta / max(radius, lens_radius * 0.0001);
    let edge_fade = 1.0 - smoothstep(2.2, 3.8, normalized_radius);
    let softened_radius = max(radius, lens_radius * 0.32);
    let deflection = min(
        strength * lens_radius * lens_radius / softened_radius * edge_fade,
        lens_radius * 1.6,
    );
    let source_radius = radius - deflection;
    let source_uv = clamp(
        vec2<f32>(
            settings.lens.x + direction.x * source_radius / aspect,
            settings.lens.y + direction.y * source_radius,
        ),
        vec2<f32>(0.0),
        vec2<f32>(1.0),
    );

    let source_pixel = vec2<i32>(clamp(source_uv * dimensions, vec2<f32>(0.0), maximum_pixel));
    let sampled_depth = nearest_depth(source_pixel);

    // Do not pull a foreground object into the lensed background.
    if (sampled_depth > black_hole_depth + 0.00001) {
        return original_color;
    }

    return textureSampleLevel(source_texture, source_sampler, source_uv, 0.0);
}
