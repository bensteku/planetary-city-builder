import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0)
var<uniform> surface_color: vec4<f32>;
@group(1) @binding(1)
var<uniform> accent_color: vec4<f32>;
@group(1) @binding(2)
var<uniform> active_color: vec4<f32>;
@group(1) @binding(3)
var<uniform> opacity: f32;

fn chamfered_panel_distance(
    point: vec2<f32>,
    half_size: vec2<f32>,
    corner_cut: f32,
) -> f32 {
    let absolute_point = abs(point);
    let straight_edge = max(
        absolute_point.x - half_size.x,
        absolute_point.y - half_size.y,
    );
    let bevel_edge = (
        absolute_point.x + absolute_point.y - half_size.x - half_size.y + corner_cut
    ) * 0.70710678;
    return max(straight_edge, bevel_edge);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = max(in.size, vec2<f32>(1.0));
    let pixel = in.uv * size;
    let point = (in.uv - vec2<f32>(0.5)) * size;
    let outer_distance = chamfered_panel_distance(point, size * 0.5, 17.0);
    let inner_half_size = max(size * 0.5 - vec2<f32>(7.0), vec2<f32>(1.0));
    let inner_distance = chamfered_panel_distance(point, inner_half_size, 10.0);
    let anti_alias = max(fwidth(outer_distance), 0.7);
    let outer_coverage = 1.0 - smoothstep(-anti_alias, anti_alias, outer_distance);
    let inner_coverage = 1.0 - smoothstep(-anti_alias, anti_alias, inner_distance);
    let frame_region = outer_coverage * (1.0 - inner_coverage);

    let vertical_lift = mix(1.34, 0.68, smoothstep(0.0, 1.0, in.uv.y));
    var color = surface_color.rgb * vertical_lift;

    let warm_wash_distance = (in.uv.x - 0.19) / 0.32;
    let warm_wash = exp(-warm_wash_distance * warm_wash_distance)
        * (1.0 - in.uv.y)
        * 0.22;
    color += accent_color.rgb * warm_wash;

    let scanline = 0.5 + 0.5 * sin(pixel.y * 3.14159265);
    color += accent_color.rgb * scanline * 0.012;

    let top_highlight = 1.0 - smoothstep(0.0, 4.0, pixel.y);
    let left_highlight = 1.0 - smoothstep(0.0, 4.0, pixel.x);
    let edge_highlight = max(top_highlight, left_highlight);
    let frame_tone = accent_color.rgb * mix(0.25, 0.62, edge_highlight);
    color = mix(color, frame_tone, frame_region);

    let outer_rim = 1.0 - smoothstep(0.45, 1.65, abs(outer_distance));
    let outer_rim_tone = accent_color.rgb * mix(0.5, 1.2, edge_highlight);
    color = mix(color, outer_rim_tone, outer_rim * 0.95);

    let inner_rim = 1.0 - smoothstep(0.55, 1.6, abs(inner_distance));
    let inner_rim_tone = accent_color.rgb * mix(0.2, 0.58, edge_highlight);
    color = mix(color, inner_rim_tone, inner_rim * 0.88);

    let rail_span = smoothstep(6.0, 10.0, pixel.y)
        * (1.0 - smoothstep(size.y - 10.0, size.y - 6.0, pixel.y));
    let left_rail = (1.0 - smoothstep(0.9, 2.2, abs(pixel.x - 11.0))) * rail_span;
    let left_echo = (1.0 - smoothstep(0.9, 2.2, abs(pixel.x - 16.0))) * rail_span;
    let right_rail = (1.0 - smoothstep(0.9, 2.2, abs(pixel.x - (size.x - 11.0)))) * rail_span;
    let right_echo = (1.0 - smoothstep(0.9, 2.2, abs(pixel.x - (size.x - 16.0)))) * rail_span;
    color = mix(color, accent_color.rgb * 1.16, left_rail * 0.9);
    color = mix(color, accent_color.rgb * 0.42, left_echo * 0.65);
    color = mix(color, accent_color.rgb * 0.72, right_rail * 0.72);
    color = mix(color, accent_color.rgb * 0.32, right_echo * 0.52);

    let lower_notch_x = step(size.x * 0.64, pixel.x) * (1.0 - step(size.x * 0.82, pixel.x));
    let lower_notch_y = 1.0 - smoothstep(1.0, 2.4, abs(pixel.y - (size.y - 8.0)));
    let lower_notch = lower_notch_x * lower_notch_y * inner_coverage;
    color = mix(color, accent_color.rgb * 1.08, lower_notch * 0.72);

    let active_segment = step(size.x - 156.0, pixel.x)
        * (1.0 - step(size.x - 22.0, pixel.x))
        * (1.0 - smoothstep(2.0, 4.0, pixel.y));
    color = mix(color, active_color.rgb, active_segment * 0.82);

    let frame_opacity = max(outer_rim * 0.99, inner_rim * 0.9);
    let rail_opacity = max(max(left_rail, left_echo), max(right_rail, right_echo)) * 0.98;
    let detail_opacity = max(rail_opacity, lower_notch * 0.96);
    let base_alpha = max(surface_color.a * inner_coverage, frame_region * 0.95);
    let final_alpha = max(max(base_alpha, frame_opacity), detail_opacity) * outer_coverage * opacity;
    return vec4<f32>(color, final_alpha);
}
