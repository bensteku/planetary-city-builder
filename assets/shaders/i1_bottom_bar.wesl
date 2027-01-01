import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0)
var<uniform> surface_color: vec4<f32>;
@group(1) @binding(1)
var<uniform> accent_color: vec4<f32>;
@group(1) @binding(2)
var<uniform> active_color: vec4<f32>;
// x: corner_cut_px, y: opacity, z: active_bar_weight, w: sheen_strength
@group(1) @binding(3)
var<uniform> params: vec4<f32>;

fn chamfered_box_distance(
    point: vec2<f32>,
    half_size: vec2<f32>,
    corner_cut: f32,
) -> f32 {
    let p = abs(point);
    let straight = max(p.x - half_size.x, p.y - half_size.y);
    let bevel = (p.x + p.y - half_size.x - half_size.y + corner_cut) * 0.70710678;
    return max(straight, bevel);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(2.0));
    let pixel = in.uv * size;
    let point = (in.uv - vec2<f32>(0.5)) * size;
    let half_size = size * 0.5;
    let corner_cut = clamp(params.x, 0.0, min(size.x, size.y) * 0.38);
    let opacity = clamp(params.y, 0.0, 1.0);
    let active_bar_weight = clamp(params.z, 0.0, 1.0);
    let sheen_strength = clamp(params.w, 0.0, 1.0);

    let outer_dist = chamfered_box_distance(point, half_size - vec2<f32>(0.5), corner_cut);
    let aa = max(fwidth(outer_dist), 0.75);
    let body_mask = 1.0 - smoothstep(-aa, aa, outer_dist);
    if body_mask <= 0.001 || opacity <= 0.001 {
        return vec4<f32>(0.0);
    }

    // Subtle vertical obsidian-to-ember depth gradient
    let vertical_grad = mix(1.22, 0.78, smoothstep(0.0, 1.0, in.uv.y));
    var color = surface_color.rgb * vertical_grad;

    // Restrained directional glassmorphic sheen from top-left
    let sheen_diag = clamp(1.0 - (in.uv.x * 0.55 + in.uv.y * 0.85), 0.0, 1.0);
    let warm_glow = pow(sheen_diag, 2.4) * 0.085 * sheen_strength;
    color += accent_color.rgb * warm_glow;

    // Subtle soft inner vignette along the bottom edge for grounded depth
    let bottom_shade = smoothstep(0.65, 1.0, in.uv.y) * 0.16;
    color *= 1.0 - bottom_shade;

    // Crisp 1px top inner specular highlight
    let top_hairline = (1.0 - smoothstep(0.5, 2.0, abs(pixel.y - 1.5)))
        * smoothstep(corner_cut, corner_cut + 6.0, pixel.x)
        * (1.0 - smoothstep(size.x - corner_cut - 6.0, size.x - corner_cut, pixel.x));
    color = mix(color, mix(accent_color.rgb, vec3<f32>(1.0, 0.94, 0.86), 0.35), top_hairline * 0.24 * sheen_strength);

    // Sleek crisp outer border with subtle directional catch-light
    let rim = 1.0 - smoothstep(0.35, 1.45, abs(outer_dist));
    let catch_light = clamp(1.0 - (in.uv.x * 0.35 + in.uv.y * 0.65), 0.0, 1.0);
    let rim_color = accent_color.rgb * mix(0.42, 0.92, catch_light);
    color = mix(color, rim_color, rim * 0.78);

    // Optional precision accent bar along the top edge (highlights active / selected states)
    let bar_span = smoothstep(corner_cut + 2.0, corner_cut + 8.0, pixel.x)
        * (1.0 - smoothstep(size.x - corner_cut - 8.0, size.x - corner_cut - 2.0, pixel.x));
    let top_bar = (1.0 - smoothstep(0.0, 2.4, pixel.y)) * bar_span * active_bar_weight;
    color = mix(color, active_color.rgb * 1.12, top_bar * 0.92);

    let rim_alpha = rim * 0.88;
    let bar_alpha = top_bar * 0.96;
    let final_alpha = max(max(surface_color.a, rim_alpha), bar_alpha) * body_mask * opacity;
    return vec4<f32>(color, final_alpha);
}
