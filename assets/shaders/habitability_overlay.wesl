import bevy_pbr::render::forward_io::{FragmentOutput, VertexOutput};
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::main_pass_post_lighting_processing;

struct HabitabilityOverlayUniform {
    grid: vec4<f32>,
    stable: vec4<f32>,
    mapping: vec4<f32>,
    mapping_curve: vec4<f32>,
    layout_knots: array<vec4<f32>, 12>,
    fade: vec4<f32>,
    green_weak: vec4<f32>,
    green_strong: vec4<f32>,
    yellow: vec4<f32>,
    red: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> habitability: HabitabilityOverlayUniform;

// Presentation mapping reference distance in physical metres (0.3 astronomical units).
const PRESENTATION_PLANET_ORBIT_REFERENCE_DISTANCE_M: f32 = 0.3 * 149597870700.0;
// System-scene display units per natural-log increment of the dimensionless orbit ratio.
const PRESENTATION_PLANET_ORBIT_LOG_SCALE: f32 = 14.0;

@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var flux_grid: texture_2d<f32>;

fn base_mapped_radius(physical_radius_m: f32) -> f32 {
    let adaptive_distance = habitability.mapping_curve.y
        * pow(physical_radius_m / habitability.mapping_curve.x, habitability.mapping_curve.z);
    let presentation_distance = PRESENTATION_PLANET_ORBIT_LOG_SCALE
        * log(1.0 + physical_radius_m / PRESENTATION_PLANET_ORBIT_REFERENCE_DISTANCE_M);
    let mapped_profile = mix(
        presentation_distance,
        adaptive_distance,
        clamp(habitability.mapping.y, 0.0, 1.0),
    );
    let physical_distance = physical_radius_m / habitability.mapping.z;
    return mix(
        mapped_profile,
        physical_distance,
        clamp(habitability.mapping.x, 0.0, 1.0),
    );
}

fn mapped_radius(physical_radius_m: f32) -> f32 {
    let base_display_radius = base_mapped_radius(physical_radius_m);
    let knot_count = u32(habitability.mapping.w);
    if knot_count == 0u {
        return base_display_radius;
    }

    let first = habitability.layout_knots[0u];
    if physical_radius_m <= first.x {
        return base_display_radius * first.z;
    }
    var previous = first;
    for (var index = 1u; index < knot_count; index = index + 1u) {
        let current = habitability.layout_knots[index];
        if physical_radius_m <= current.x {
            if abs(current.z - previous.z) <= 0.000001 {
                return base_display_radius * previous.z;
            }
            let amount = (physical_radius_m - previous.x) / (current.x - previous.x);
            return mix(previous.y, current.y, amount);
        }
        previous = current;
    }
    return base_display_radius * previous.z;
}

fn physical_radius_from_base_display(display_radius: f32) -> f32 {
    if display_radius <= 0.0 {
        return 0.0;
    }
    if habitability.mapping.x <= 0.0 {
        if habitability.mapping.y >= 1.0 {
            return habitability.mapping_curve.x
                * pow(
                    display_radius / habitability.mapping_curve.y,
                    1.0 / habitability.mapping_curve.z,
                );
        }
        if habitability.mapping.y <= 0.0 {
            return PRESENTATION_PLANET_ORBIT_REFERENCE_DISTANCE_M
                * (exp(display_radius / PRESENTATION_PLANET_ORBIT_LOG_SCALE) - 1.0);
        }
    }
    if habitability.mapping.x >= 1.0 {
        return display_radius * habitability.mapping.z;
    }
    var low = 0.0;
    var high = habitability.stable.z;
    for (var iteration = 0u; iteration < 12u; iteration = iteration + 1u) {
        let middle = (low + high) * 0.5;
        if base_mapped_radius(middle) < display_radius {
            low = middle;
        } else {
            high = middle;
        }
    }
    return (low + high) * 0.5;
}

fn physical_radius_from_display(display_radius: f32) -> f32 {
    let knot_count = u32(habitability.mapping.w);
    if knot_count == 0u {
        return physical_radius_from_base_display(display_radius);
    }

    let first = habitability.layout_knots[0u];
    if display_radius <= first.y {
        return physical_radius_from_base_display(display_radius / first.z);
    }
    var previous = first;
    for (var index = 1u; index < knot_count; index = index + 1u) {
        let current = habitability.layout_knots[index];
        if display_radius <= current.y {
            if abs(current.z - previous.z) <= 0.000001 {
                return physical_radius_from_base_display(display_radius / previous.z);
            }
            let amount = (display_radius - previous.y) / (current.y - previous.y);
            return mix(previous.x, current.x, amount);
        }
        previous = current;
    }
    return physical_radius_from_base_display(display_radius / previous.z);
}

fn flux_cell(cell: vec2<i32>) -> f32 {
    let side = i32(habitability.grid.y);
    if cell.x < 0 || cell.y < 0 || cell.x >= side || cell.y >= side {
        return -1.0;
    }
    return textureLoad(flux_grid, cell, 0).x;
}

fn weighted_flux(value: f32, weight: f32, accumulated: vec2<f32>) -> vec2<f32> {
    if value >= 0.0 && weight > 0.0 {
        return accumulated + vec2<f32>(value * weight, weight);
    }
    return accumulated;
}

fn suppressed_flux(value: f32, weight: f32) -> bool {
    return value <= -1.5 && weight > 0.0;
}

fn mean_flux_at(plane_offset_m: vec2<f32>) -> f32 {
    let extent_m = habitability.grid.x;
    if abs(plane_offset_m.x) > extent_m || abs(plane_offset_m.y) > extent_m {
        return -1.0;
    }
    let side = habitability.grid.y;
    let grid_position = (plane_offset_m / (2.0 * extent_m) + vec2<f32>(0.5)) * side
        - vec2<f32>(0.5);
    let cell_low = vec2<i32>(floor(grid_position));
    let fraction = fract(grid_position);
    let lower_left = flux_cell(cell_low);
    let lower_right = flux_cell(cell_low + vec2<i32>(1, 0));
    let upper_right = flux_cell(cell_low + vec2<i32>(1, 1));
    let upper_left = flux_cell(cell_low + vec2<i32>(0, 1));
    if suppressed_flux(lower_left, (1.0 - fraction.x) * (1.0 - fraction.y))
        || suppressed_flux(lower_right, fraction.x * (1.0 - fraction.y))
        || suppressed_flux(upper_right, fraction.x * fraction.y)
        || suppressed_flux(upper_left, (1.0 - fraction.x) * fraction.y)
    {
        return -1.0;
    }
    var accumulated = vec2<f32>(0.0);
    accumulated = weighted_flux(
        lower_left,
        (1.0 - fraction.x) * (1.0 - fraction.y),
        accumulated,
    );
    accumulated = weighted_flux(
        lower_right,
        fraction.x * (1.0 - fraction.y),
        accumulated,
    );
    accumulated = weighted_flux(upper_right, fraction.x * fraction.y, accumulated);
    accumulated = weighted_flux(
        upper_left,
        (1.0 - fraction.x) * fraction.y,
        accumulated,
    );
    let sum = accumulated.x;
    let total = accumulated.y;
    if total <= 0.0 {
        return -1.0;
    }
    return sum / total;
}

fn interval_coverage(value: f32, minimum: f32, maximum: f32, width: f32) -> f32 {
    if maximum <= minimum {
        return 1.0 - smoothstep(0.0, width, abs(value - minimum));
    }
    let lower = smoothstep(minimum - width, minimum + width, value);
    let upper = 1.0 - smoothstep(maximum - width, maximum + width, value);
    return lower * upper;
}

fn margin_alpha(distance: f32, fade_distance: f32) -> f32 {
    return habitability.fade.w
        + (habitability.yellow.a - habitability.fade.w) * exp(-distance / fade_distance);
}

fn fragment_color(plane_offset_m: vec2<f32>) -> vec4<f32> {
    let flux = mean_flux_at(plane_offset_m);
    if flux < 0.0 {
        return vec4<f32>(0.0);
    }

    let radius = length(plane_offset_m) / habitability.grid.x;
    let flux_width = max(fwidth(flux), 0.000001);
    let radius_width = max(fwidth(radius), 0.000001);
    let flux_coverage = interval_coverage(
        flux,
        habitability.grid.z,
        habitability.grid.w,
        flux_width,
    );
    let stable_coverage = interval_coverage(
        radius,
        habitability.stable.x,
        habitability.stable.y,
        radius_width,
    );

    let green_weight = flux_coverage * stable_coverage;
    let yellow_weight = (1.0 - flux_coverage) * stable_coverage;
    let red_weight = flux_coverage * (1.0 - stable_coverage);

    let minimum_log_flux = log(1.0 + habitability.grid.z);
    let maximum_log_flux = log(1.0 + habitability.grid.w);
    let log_flux_span = max(maximum_log_flux - minimum_log_flux, habitability.fade.x);
    let green_position = clamp(
        (log(1.0 + flux) - minimum_log_flux) / max(maximum_log_flux - minimum_log_flux, 0.000001),
        0.0,
        1.0,
    );
    let green_strength = 1.0 - abs(2.0 * green_position - 1.0);
    let green_blend = green_strength * green_strength * (3.0 - 2.0 * green_strength);
    let green_rgb = mix(habitability.green_weak.rgb, habitability.green_strong.rgb, green_blend);
    let green_alpha = mix(habitability.green_weak.a, habitability.green_strong.a, green_strength);

    let log_flux = log(1.0 + flux);
    var flux_margin_distance = 0.0;
    if log_flux < minimum_log_flux {
        flux_margin_distance = minimum_log_flux - log_flux;
    } else if log_flux > maximum_log_flux {
        flux_margin_distance = log_flux - maximum_log_flux;
    }
    let flux_fade_distance = max(log_flux_span, habitability.fade.x) * habitability.fade.y;
    let yellow_alpha = margin_alpha(flux_margin_distance, flux_fade_distance);

    var stability_margin_distance = 0.0;
    if radius < habitability.stable.x {
        stability_margin_distance = habitability.stable.x - radius;
    } else if radius > habitability.stable.y {
        stability_margin_distance = radius - habitability.stable.y;
    }
    let stability_fade_distance = max(
        (habitability.stable.y - habitability.stable.x) * habitability.fade.z,
        radius_width,
    );
    let red_alpha = margin_alpha(stability_margin_distance, stability_fade_distance);

    let green_opacity = green_weight * green_alpha;
    let yellow_opacity = yellow_weight * yellow_alpha;
    let radial_edge_position = length(plane_offset_m) / habitability.grid.x;
    let radial_edge_fade = 1.0 - smoothstep(0.95, 1.0, radial_edge_position);
    let red_opacity = red_weight * red_alpha * radial_edge_fade;
    let alpha = green_opacity + yellow_opacity + red_opacity;
    if alpha <= 0.0 {
        return vec4<f32>(0.0);
    }
    let rgb = (
        green_rgb * green_opacity
            + habitability.yellow.rgb * yellow_opacity
            + habitability.red.rgb * red_opacity
    ) / alpha;
    return vec4<f32>(rgb, alpha);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let normalized_plane_position = in.uv * 2.0 - vec2<f32>(1.0);
    let display_plane_position = normalized_plane_position * habitability.stable.w;
    let display_radius = length(display_plane_position);
    if display_radius > habitability.mapping_curve.w {
        discard;
    }
    let physical_radius_m = physical_radius_from_display(display_radius);
    var plane_offset_m = vec2<f32>(0.0);
    if display_radius > 0.0 {
        plane_offset_m = display_plane_position * (physical_radius_m / display_radius);
    }
    let color = fragment_color(plane_offset_m);
    pbr_input.material.base_color = color;

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, color);
    return out;
}
