import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
@else
import bevy_pbr::render::forward_io::FragmentOutput;

struct StarSurfaceUniform {
    color: vec4<f32>,
    animation: vec4<f32>,
    surface: vec4<f32>,
    lod: vec4<f32>,
    appearance_profile: vec4<f32>,
    identity: vec4<u32>,
    active_centers: array<vec4<f32>, 8>,
    active_profiles: array<vec4<f32>, 8>,
    pulsar_spin_axis: vec4<f32>,
    hotspot_centers: array<vec4<f32>, 2>,
    hotspot_profiles: array<vec4<f32>, 2>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> star_surface: StarSurfaceUniform;

fn star_hash_bits(point: vec3<i32>, seed: u32) -> u32 {
    var value = bitcast<u32>(point.x) * 0x8da6b343u;
    value = value ^ (bitcast<u32>(point.y) * 0xd8163841u);
    value = value ^ (bitcast<u32>(point.z) * 0xcb1ab31fu);
    value = value ^ (seed * 0x9e3779b9u);
    value = (value ^ (value >> 16u)) * 0x7feb352du;
    value = (value ^ (value >> 15u)) * 0x846ca68bu;
    value = value ^ (value >> 16u);
    return value;
}

fn star_gradient(point: vec3<i32>, seed: u32) -> vec3<f32> {
    let value = star_hash_bits(point, seed);
    let vertical = f32(value & 0x0000ffffu) * (2.0 / 65535.0) - 1.0;
    let angle = f32(value >> 16u) * (6.28318530718 / 65535.0);
    let horizontal = sqrt(max(1.0 - vertical * vertical, 0.0));
    return vec3<f32>(horizontal * cos(angle), horizontal * sin(angle), vertical);
}

fn star_phase_flow(phase: f32) -> vec3<f32> {
    return vec3<f32>(sin(phase), cos(phase), sin(phase + 2.09439510239));
}

fn star_noise(point: vec3<f32>, seed: u32) -> f32 {
    let cell = vec3<i32>(floor(point));
    let fraction = fract(point);
    let blend = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - vec3<f32>(15.0)) + vec3<f32>(10.0));
    let corner_000 = star_gradient(cell, seed);
    let corner_100 = star_gradient(cell + vec3<i32>(1, 0, 0), seed);
    let corner_010 = star_gradient(cell + vec3<i32>(0, 1, 0), seed);
    let corner_110 = star_gradient(cell + vec3<i32>(1, 1, 0), seed);
    let corner_001 = star_gradient(cell + vec3<i32>(0, 0, 1), seed);
    let corner_101 = star_gradient(cell + vec3<i32>(1, 0, 1), seed);
    let corner_011 = star_gradient(cell + vec3<i32>(0, 1, 1), seed);
    let corner_111 = star_gradient(cell + vec3<i32>(1, 1, 1), seed);
    let x00 = mix(
        dot(corner_000, fraction),
        dot(corner_100, fraction - vec3<f32>(1.0, 0.0, 0.0)),
        blend.x,
    );
    let x10 = mix(
        dot(corner_010, fraction - vec3<f32>(0.0, 1.0, 0.0)),
        dot(corner_110, fraction - vec3<f32>(1.0, 1.0, 0.0)),
        blend.x,
    );
    let x01 = mix(
        dot(corner_001, fraction - vec3<f32>(0.0, 0.0, 1.0)),
        dot(corner_101, fraction - vec3<f32>(1.0, 0.0, 1.0)),
        blend.x,
    );
    let x11 = mix(
        dot(corner_011, fraction - vec3<f32>(0.0, 1.0, 1.0)),
        dot(corner_111, fraction - vec3<f32>(1.0, 1.0, 1.0)),
        blend.x,
    );
    let value = mix(mix(x00, x10, blend.y), mix(x01, x11, blend.y), blend.z);
    return clamp(0.5 + value * 0.78, 0.0, 1.0);
}

fn star_cellular(point: vec3<f32>, seed: u32) -> vec2<f32> {
    let cell = vec3<i32>(floor(point));
    let local = fract(point);
    var nearest = 100.0;
    var next_nearest = 100.0;
    for (var z = -1; z <= 1; z += 1) {
        for (var y = -1; y <= 1; y += 1) {
            for (var x = -1; x <= 1; x += 1) {
                let offset = vec3<i32>(x, y, z);
                let candidate = cell + offset;
                let bits = star_hash_bits(candidate, seed);
                let jitter = vec3<f32>(
                    f32(bits & 0x000003ffu) * (1.0 / 1023.0),
                    f32((bits >> 10u) & 0x000003ffu) * (1.0 / 1023.0),
                    f32((bits >> 20u) & 0x00000fffu) * (1.0 / 4095.0),
                );
                let delta = vec3<f32>(offset) + jitter - local;
                let distance_squared = dot(delta, delta);
                if distance_squared < nearest {
                    next_nearest = nearest;
                    nearest = distance_squared;
                } else if distance_squared < next_nearest {
                    next_nearest = distance_squared;
                }
            }
        }
    }
    return sqrt(vec2<f32>(nearest, next_nearest));
}

fn star_displaced_position(direction: vec3<f32>) -> vec3<f32> {
    let phase = star_surface.animation.x;
    let flow_offset = star_phase_flow(phase) * 2.0;
    let broad = star_noise(direction * 5.2 + flow_offset, (star_surface.identity.x ^ star_surface.identity.y));
    let macro_field = star_noise(
        direction * 2.4 + flow_offset.zxy + vec3<f32>(13.1, -7.7, 4.3),
        (star_surface.identity.x ^ star_surface.identity.y) ^ 0xa511e9b3u,
    );
    let convection_relief = ((broad - 0.5) * 0.72 + (macro_field - 0.5) * 0.28)
        * star_surface.surface.x;
    let height = convection_relief + star_hull_displacement(direction) + star_active_region_relief(direction);
    return direction * (1.0 + height);
}

fn star_active_region_relief(direction: vec3<f32>) -> f32 {
    let active_center = star_surface.active_centers[0];
    let profile = star_surface.active_profiles[0];
    let radius = max(2.0 * sin(active_center.w * 0.5), 0.008);
    let distance = length(direction - normalize(active_center.xyz));
    let seed = star_surface.identity.x ^ star_surface.identity.y;
    let broad_contour_noise = star_noise(
        direction * 31.0 + vec3<f32>(star_surface.animation.x * 0.11, 7.3, -3.1),
        seed ^ 0x9e3779b9u,
    );
    let fine_contour_noise = star_noise(
        direction * 67.0 + vec3<f32>(-4.7, star_surface.animation.y * 0.08, 12.5),
        seed ^ 0x85ebca77u,
    );
    let warped_distance = max(
        distance + (broad_contour_noise - 0.5) * radius * 0.22
            + (fine_contour_noise - 0.5) * radius * 0.10,
        0.0,
    );
    let magnetic_halo = 1.0 - smoothstep(radius * 0.48, radius * 1.78, warped_distance);
    let spot_core = 1.0 - smoothstep(radius * 0.10, radius * 0.34, warped_distance);
    let spot_coverage = clamp(star_surface.appearance_profile.z, 0.75, 1.25);
    return profile.x * (magnetic_halo * 0.0025 - spot_core * profile.z * spot_coverage * 0.0015);
}

fn star_neutron_hotspot_glow(direction: vec3<f32>) -> vec3<f32> {
    let seed = star_surface.identity.x ^ star_surface.identity.y;
    var hot_core = 0.0;
    var cyan_rim = 0.0;
    var soft_halo = 0.0;
    for (var index = 0u; index < 2u; index += 1u) {
        let hotspot = star_surface.hotspot_centers[index];
        let profile = star_surface.hotspot_profiles[index];
        if hotspot.w > 0.0 {
            let center = normalize(hotspot.xyz);
            let spin_axis = normalize(star_surface.pulsar_spin_axis.xyz);
            var tangent_a_raw = spin_axis - center * dot(spin_axis, center);
            if dot(tangent_a_raw, tangent_a_raw) < 0.0001 {
                let fallback_axis = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(center.z) > 0.88);
                tangent_a_raw = cross(center, fallback_axis);
            }
            let tangent_a = normalize(tangent_a_raw);
            let tangent_b = normalize(cross(center, tangent_a));
            let offset = direction - center;
            let tangent_x = dot(offset, tangent_a);
            let tangent_y = dot(offset, tangent_b);
            let shape_cos = cos(profile.w);
            let shape_sin = sin(profile.w);
            let rotated_x = tangent_x * shape_cos - tangent_y * shape_sin;
            let rotated_y = tangent_x * shape_sin + tangent_y * shape_cos;
            let elongation = clamp(profile.z, 0.0, 0.40);
            let chord_radius = max(2.0 * sin(hotspot.w * 0.5), 0.008);
            let normalized_distance = length(vec2<f32>(
                rotated_x * (1.0 + elongation),
                rotated_y * (1.0 - elongation),
            )) / chord_radius;
            let edge_noise = star_noise(
                direction * 34.0 + vec3<f32>(f32(index) * 7.1, star_surface.animation.y * 0.035, -5.3),
                seed ^ (0x9e3779b9u + index * 0x85ebca77u),
            );
            let detail_noise = star_noise(
                direction * 69.0 + vec3<f32>(-4.1, f32(index) * 8.3, star_surface.animation.z * 0.045),
                seed ^ (0x27d4eb2du + index * 0x165667b1u),
            );
            let warped_distance = max(normalized_distance + (edge_noise - 0.5) * 0.24, 0.0);
            let angular_position = atan2(tangent_y, tangent_x);
            let filament_phase = angular_position * 5.0 + warped_distance * 17.0
                + profile.w * 2.0 + (detail_noise - 0.5) * 2.4;
            let filament = pow(0.5 + 0.5 * sin(filament_phase), 5.0);
            let core = 1.0 - smoothstep(0.14, 0.62, warped_distance);
            let center_core = 1.0 - smoothstep(0.04, 0.24, warped_distance);
            let interior_variation = clamp(0.72 + detail_noise * 0.20 + filament * 0.16, 0.68, 1.08);
            let rim = smoothstep(0.30, 0.50, warped_distance)
                * (1.0 - smoothstep(0.64, 0.96, warped_distance))
                * (0.62 + filament * 0.38);
            let halo = 1.0 - smoothstep(0.60, 2.25, warped_distance);
            hot_core = max(hot_core, core * interior_variation * profile.x);
            hot_core = max(hot_core, center_core * profile.x * 0.86);
            cyan_rim = max(cyan_rim, rim * profile.y);
            soft_halo = max(soft_halo, halo * profile.y);
        }
    }
    return vec3<f32>(hot_core, cyan_rim, soft_halo);
}

fn star_hull_displacement(direction: vec3<f32>) -> f32 {
    let seed = star_surface.identity.x ^ star_surface.identity.y;
    let phase = star_surface.surface.z;
    let flow = star_phase_flow(phase) * 1.8;
    let warp = vec3<f32>(
        star_noise(direction * 2.2 + flow, seed),
        star_noise(
            direction * 2.2 + flow.zxy + vec3<f32>(5.7, -9.1, 3.4),
            seed ^ 0x6d2b79f5u,
        ),
        star_noise(
            direction * 2.2 + flow.yzx + vec3<f32>(-4.8, 7.3, 11.6),
            seed ^ 0x1b56c4e9u,
        ),
    ) * 2.0 - vec3<f32>(1.0);
    let warped_direction = normalize(direction + warp * 0.18);
    let broad = star_noise(warped_direction * 3.4 + flow, seed ^ 0xa511e9b3u);
    let detail = star_noise(warped_direction * 7.1 + flow.zxy, seed ^ 0x27d4eb2du);
    return ((broad - 0.5) * 0.76 + (detail - 0.5) * 0.24) * star_surface.surface.y;
}

fn star_surface_normal(direction: vec3<f32>) -> vec3<f32> {
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(direction.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(direction, reference_axis));
    let tangent_b = normalize(cross(direction, tangent_a));
    let step = 0.004;
    let forward_a = star_displaced_position(normalize(direction + tangent_a * step));
    let backward_a = star_displaced_position(normalize(direction - tangent_a * step));
    let forward_b = star_displaced_position(normalize(direction + tangent_b * step));
    let backward_b = star_displaced_position(normalize(direction - tangent_b * step));
    let derivative_a = (forward_a - backward_a) / (2.0 * step);
    let derivative_b = (forward_b - backward_b) / (2.0 * step);
    return normalize(cross(derivative_a, derivative_b));
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    let body_local_direction = normalize(vertex.position);
    let parent_a_raw = vertex.color.xyz * 2.0 - vec3<f32>(1.0);
    let parent_b_raw = vec3<f32>(
        vertex.uv * 2.0 - vec2<f32>(1.0),
        vertex.uv_b.x * 2.0 - 1.0,
    );
    let parent_a = normalize(parent_a_raw);
    let parent_b = normalize(parent_b_raw);
    let parent_delta = parent_a_raw - parent_b_raw;
    let morph = star_surface.lod.x;

    if dot(parent_delta, parent_delta) < 0.00000001 {
        vertex.position = star_displaced_position(parent_a);
@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        vertex.normal = parent_a;
}
    } else if morph < 0.9999 {
        let parent_position_a = star_displaced_position(parent_a);
        var parent_position_b = parent_position_a;
        if distance(parent_a, parent_b) > 0.000001 {
            parent_position_b = star_displaced_position(parent_b);
        }
        let parent_position = (parent_position_a + parent_position_b) * 0.5;
        let fine_position = star_displaced_position(body_local_direction);
        vertex.position = mix(parent_position, fine_position, clamp(morph, 0.0, 1.0));
@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        vertex.normal = normalize(mix(normalize(parent_a + parent_b), body_local_direction, morph));
}
    } else {
        vertex.position = star_displaced_position(body_local_direction);
    }
@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
    vertex.normal = star_surface_normal(normalize(vertex.position));
}

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
@if(PREPASS_PIPELINE) {
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
}
@if(PREPASS_PIPELINE) {
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
    }
} @else {
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
}
@if(VERTEX_UVS_A)
    out.uv = body_local_direction.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(body_local_direction.z, 0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

fn star_filter_visibility(coordinate: vec3<f32>, low: f32, high: f32) -> f32 {
    let footprint = max(length(dpdx(coordinate)), length(dpdy(coordinate)));
    return 1.0 - smoothstep(low, high, footprint);
}

fn star_surface_color(direction: vec3<f32>, normal: vec3<f32>, view_direction: vec3<f32>) -> vec3<f32> {
    let seed = star_surface.identity.x ^ star_surface.identity.y;
    let broad_motion = star_phase_flow(star_surface.animation.x);
    let medium_motion = star_phase_flow(star_surface.animation.y);
    let broad_warp = vec3<f32>(
        star_noise(direction * 2.8 + broad_motion * 1.4 + vec3<f32>(3.1, -8.7, 5.2), seed),
        star_noise(direction * 2.8 + broad_motion.yzx * 1.4 + vec3<f32>(-4.3, 12.2, 6.1), seed ^ 0x6d2b79f5u),
        star_noise(direction * 2.8 + broad_motion.zxy * 1.4 + vec3<f32>(9.2, -15.4, 2.7), seed ^ 0x1b56c4e9u),
    ) * 2.0 - vec3<f32>(1.0);
    let flow_direction = normalize(direction + broad_warp * 0.095);
    let broad_coordinate = flow_direction * 5.8 + broad_warp * 1.15 + broad_motion * 1.4;
    let broad_field = star_noise(broad_coordinate, seed ^ 0x27d4eb2du);

    let medium_coordinate = flow_direction * 16.0 + broad_warp * 0.78 + medium_motion * 1.1;
    let medium_field = star_noise(medium_coordinate, seed ^ 0x165667b1u);

    let close_detail = clamp(star_surface.lod.y, 0.0, 1.0);
    let ultra_close_detail = clamp(star_surface.lod.z, 0.0, 1.0);
    let granulation_scale = clamp(star_surface.appearance_profile.x, 0.40, 3.0);
    let granulation_contrast = clamp(star_surface.appearance_profile.y, 0.75, 1.25);
    let frequency_scale = 1.0 / granulation_scale;
    let granule_frequency = (58.0 + close_detail * 85.0 + ultra_close_detail * 100.0) * frequency_scale;
    let fine_frequency = (120.0 + close_detail * 190.0 + ultra_close_detail * 220.0) * frequency_scale;
    let boiling_frequency = (240.0 + close_detail * 350.0 + ultra_close_detail * 420.0) * frequency_scale;
    let granule_motion = star_phase_flow(star_surface.animation.z);
    let fine_motion = star_phase_flow(star_surface.animation.y);
    let granule_coordinate = flow_direction * granule_frequency + broad_warp * 1.15 + granule_motion * 0.72;
    let fine_coordinate = flow_direction * fine_frequency + broad_warp * 0.86 + fine_motion * 0.38;
    let boiling_coordinate = flow_direction * boiling_frequency + broad_warp * 0.58 + granule_motion * 0.22;
    let granule_field = star_noise(granule_coordinate, seed ^ 0xd3a2646cu);
    let fine_field = star_noise(fine_coordinate, seed ^ 0x85ebca77u);
    let boiling_field = star_noise(boiling_coordinate, seed ^ 0xc2b2ae3du);
    let granule_visibility = star_filter_visibility(granule_coordinate, 0.42, 1.35);
    let fine_visibility = star_filter_visibility(fine_coordinate, 0.46, 1.35);
    let boiling_visibility = star_filter_visibility(boiling_coordinate, 0.50, 1.30);
    var granule_cells = smoothstep(0.16, 0.84, granule_field);
    var granule_lanes = 0.0;
    if close_detail > 0.01 {
        let cell_distances = star_cellular(granule_coordinate * 0.82, seed ^ 0x9e3779b9u);
        let cell_gap = cell_distances.y - cell_distances.x;
        let cell_interiors = smoothstep(0.016, 0.18, cell_gap);
        granule_lanes = 1.0 - smoothstep(0.012, 0.035, cell_gap);
        granule_cells = mix(granule_cells, cell_interiors, close_detail * 0.42);
    }
    let plasma_brightening = smoothstep(0.59, 0.91, fine_field) * close_detail;

    let view_cosine = clamp(dot(normalize(normal), normalize(view_direction)), 0.0, 1.0);
    let granular_surface = ((granule_cells - 0.5) * 0.34 - granule_lanes * 0.045)
        * granule_visibility * granulation_contrast;
    var brightness = 1.0
        + ((broad_field - 0.5) * 0.30 + (medium_field - 0.5) * 0.28) * granulation_contrast
        + granular_surface
        + (fine_field - 0.5) * 0.21 * fine_visibility * granulation_contrast
        + (boiling_field - 0.5) * 0.12 * boiling_visibility * granulation_contrast
        + plasma_brightening * 0.32 * fine_visibility;
    var plage = 0.0;
    var spot_shadow = 0.0;
    var spot_filaments = 0.0;
    var umbra_cover = 0.0;
    var penumbra_cover = 0.0;
    let active_edge_noise = star_noise(
        direction * 19.0 + broad_motion.yzx * 0.7,
        seed ^ 0x27d4eb2du,
    );
    let active_fine_edge = star_noise(
        direction * 37.0 + medium_motion.zxy * 0.45,
        seed ^ 0x165667b1u,
    );
    let active_detail_noise = star_noise(
        direction * 83.0 + granule_motion.yzx * 0.28,
        seed ^ 0xa24baed5u,
    );
    let facula_field = clamp(fine_field * 0.58 + boiling_field * 0.22 + active_edge_noise * 0.2, 0.0, 1.0);
    for (var index = 0u; index < 8u; index += 1u) {
        let active_region = star_surface.active_centers[index];
        let profile = star_surface.active_profiles[index];
        let chord_radius = 2.0 * sin(active_region.w * 0.5);
        if chord_radius > 0.0 {
            let center = normalize(active_region.xyz);
            var reference_axis = vec3<f32>(0.0, 1.0, 0.0);
            if abs(center.y) > 0.88 {
                reference_axis = vec3<f32>(1.0, 0.0, 0.0);
            }
            let tangent_a = normalize(cross(center, reference_axis));
            let tangent_b = normalize(cross(center, tangent_a));
            let local_position = vec2<f32>(
                dot(direction - center, tangent_a),
                dot(direction - center, tangent_b),
            ) / chord_radius;
            // Work in the active site's tangent plane so cores can split and shear instead of
            // forming a single circular mask around the activity center.
            let local_warp = vec2<f32>(
                (active_edge_noise - 0.5) * 0.42 + (active_detail_noise - 0.5) * 0.14,
                (active_fine_edge - 0.5) * 0.38 + (active_edge_noise - 0.5) * 0.12,
            );
            let spot_position = local_position + local_warp;
            let cluster_axis = vec2<f32>(cos(profile.y), sin(profile.y));
            let cluster_cross_axis = vec2<f32>(-cluster_axis.y, cluster_axis.x);
            let second_core_offset = cluster_axis * (0.30 + 0.06 * sin(profile.y * 1.7))
                + cluster_cross_axis * (0.10 * cos(profile.y * 2.3));
            let third_core_offset = -cluster_axis * (0.32 + 0.07 * cos(profile.y * 1.3))
                + cluster_cross_axis * (0.13 * sin(profile.y * 2.1));
            let contour_noise = (active_edge_noise - 0.5) * 0.38
                + (active_fine_edge - 0.5) * 0.25
                + (active_detail_noise - 0.5) * 0.18;
            let first_core_distance = length(spot_position);
            let second_core_distance = length(spot_position - second_core_offset);
            let third_core_distance = length(spot_position - third_core_offset);
            let first_core = 1.0
                - smoothstep(0.12, 0.29, first_core_distance + contour_noise * 0.58);
            let second_core_strength = 0.24 + 0.72 * (0.5 + 0.5 * sin(profile.y * 1.41));
            let second_core = (1.0
                - smoothstep(0.10, 0.25, second_core_distance + contour_noise * 0.52))
                * second_core_strength;
            let third_core_strength = 0.14 + 0.82 * (0.5 + 0.5 * cos(profile.y * 1.17));
            let third_core = (1.0
                - smoothstep(0.08, 0.22, third_core_distance + contour_noise * 0.48))
                * third_core_strength;
            let umbra = max(first_core, max(second_core, third_core));
            let nearest_core_distance = min(
                first_core_distance,
                min(second_core_distance, third_core_distance),
            );
            var nearest_core_offset = vec2<f32>(0.0);
            if second_core_distance < first_core_distance {
                nearest_core_offset = second_core_offset;
            }
            if third_core_distance < min(first_core_distance, second_core_distance) {
                nearest_core_offset = third_core_offset;
            }
            let spot_activity = profile.x * profile.z * clamp(star_surface.appearance_profile.z, 0.75, 1.25);
            let warped_distance = nearest_core_distance + contour_noise * 0.62;
            let penumbra_base = smoothstep(0.18, 0.34, warped_distance)
                * (1.0 - smoothstep(0.62, 1.04, warped_distance));
            let radial_vector = spot_position - nearest_core_offset;
            let radial_angle = atan2(radial_vector.y, radial_vector.x);
            let filament_count = 21.0 + 13.0 * (0.5 + 0.5 * sin(profile.y * 1.9));
            let filament_noise = star_noise(
                direction * 139.0 + broad_motion.zxy * 0.63
                    + vec3<f32>(profile.y * 0.7, profile.w * 0.2, f32(index)),
                seed ^ (0x27d4eb2du + index * 0x165667b1u),
            );
            let filament_phase_warp = (active_edge_noise - 0.5) * 3.2
                + (active_fine_edge - 0.5) * 4.4
                + (filament_noise - 0.5) * 6.0;
            let filament_phase = radial_angle * filament_count
                + filament_phase_warp
                + profile.w * 0.35;
            let ridge_wave = 0.5 + 0.5 * sin(filament_phase);
            let ridge_breakup = smoothstep(
                0.35,
                0.80,
                filament_noise * 0.58 + active_detail_noise * 0.42,
            );
            let filament_ridges = pow(ridge_wave, 3.8) * ridge_breakup;
            let filament_gaps = smoothstep(0.34, 0.79, active_detail_noise * 0.55 + filament_noise * 0.45);
            let penumbra = penumbra_base
                * (0.16 + 0.76 * filament_ridges * filament_gaps);
            let active_area = 1.0 - smoothstep(0.75, 1.95, warped_distance);
            let broken_facula = smoothstep(0.28, 0.78, facula_field)
                * smoothstep(0.20, 0.72, active_detail_noise);
            let facula_band = smoothstep(0.34, 0.65, warped_distance)
                * (1.0 - smoothstep(0.92, 1.85, warped_distance));
            let activity = 0.72 + 0.28 * sin(profile.w + star_surface.animation.w);
            let limb_facula_gain = mix(0.55, 1.35, 1.0 - view_cosine);
            let umbra_mottle = 0.76 + 0.24 * smoothstep(0.18, 0.82, active_detail_noise);
            let local_umbra = umbra * umbra_mottle * spot_activity * activity;
            let local_penumbra = penumbra * spot_activity * activity;
            umbra_cover = max(umbra_cover, local_umbra);
            penumbra_cover = max(penumbra_cover, local_penumbra);
            spot_filaments = max(
                spot_filaments,
                penumbra_base * filament_ridges * filament_gaps * spot_activity * activity,
            );
            spot_shadow = max(
                spot_shadow,
                local_umbra + local_penumbra * 0.52,
            );
            plage = max(
                plage,
                max(active_area * 0.12, facula_band * broken_facula) * profile.x * 0.76
                    * activity * limb_facula_gain,
            );
        }
    }
    brightness = clamp(
        brightness - granular_surface * (umbra_cover * 0.78 + penumbra_cover * 0.24)
            + plage * 0.62 + spot_filaments * 0.22 - spot_shadow * 1.18,
        0.12,
        1.72,
    );

    let limb_darkening = 0.20 + 0.80 * pow(view_cosine, 0.42);
    let temperature_warmth = clamp(0.45 + star_surface.color.g - star_surface.color.b, 0.0, 0.9);
    let active_warmth = clamp(plage * 0.55 + plasma_brightening * 0.24, 0.0, 1.0);
    let warm_plasma_tint = mix(
        star_surface.color.rgb,
        star_surface.color.rgb * vec3<f32>(1.0, 0.72, 0.42),
        temperature_warmth * 0.34 * (0.3 + active_warmth),
    );
    let penumbra_tint = mix(
        vec3<f32>(1.0),
        vec3<f32>(0.78, 0.50, 0.34),
        penumbra_cover * 0.40,
    );
    let umbra_tint = mix(
        vec3<f32>(1.0),
        vec3<f32>(0.38, 0.24, 0.18),
        umbra_cover * 0.68,
    );
    let photosphere = warm_plasma_tint * penumbra_tint * umbra_tint * brightness * limb_darkening;
    let hotspot = star_neutron_hotspot_glow(direction);
    let hot_core = clamp(hotspot.x, 0.0, 1.0);
    let cyan_rim = clamp(hotspot.y, 0.0, 1.0);
    let soft_halo = clamp(hotspot.z, 0.0, 1.0);
    let white_hot_surface = mix(
        photosphere,
        vec3<f32>(1.12, 1.25, 1.40) * star_surface.color.rgb,
        hot_core * 0.92,
    );
    let cyan_edge = mix(
        white_hot_surface,
        vec3<f32>(0.22, 0.86, 1.34) * star_surface.color.rgb,
        cyan_rim * 0.72,
    );
    let blue_white_halo = vec3<f32>(0.07, 0.22, 0.48)
        * star_surface.color.rgb
        * soft_halo
        * 0.72;
    return (cyan_edge + blue_white_halo) * 1.35;
}

@if(!PREPASS_PIPELINE || PREPASS_FRAGMENT)
@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let alpha_accepted_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let direction = normalize(vec3<f32>(in.uv, in.uv_b.x));
    let photosphere_color = star_surface_color(direction, pbr_input.N, pbr_input.V);
    let emission_weight = clamp(star_surface.lod.w, 0.0, 1.0);
    pbr_input.material.base_color = vec4<f32>(
        photosphere_color * emission_weight,
        alpha_accepted_color.a,
    );

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = main_pass_post_lighting_processing(
        pbr_input,
        pbr_input.material.base_color,
    );
}
    return out;
}
