import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import package::shaders::ring_profile::{
    ring_gap_density,
    ring_particle_gap_density,
    ring_hash,
    ring_host_shadow_visibility,
    ring_hash_u32 as hash_u32,
    ring_radial_profile,
    ring_value_noise as value_noise,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

// Retain a small material cue when the fixed sunlight exposure sees grazing light.
const RING_MINIMUM_DIFFUSE_FILL: f32 = 0.08;
const RING_HOST_SHADOW_FLOOR: f32 = 0.012;

struct RingLightingUniform {
    profile: vec4<f32>,
    color: vec4<f32>,
    plane_normal: vec4<f32>,
    host_position_radius: vec4<f32>,
    seed: vec4<u32>,
    gaps: array<vec4<f32>, 4>,
    star_offsets: array<vec4<f32>, 3>,
    star_weights: vec4<f32>,
}

struct RingDisplayUniform {
    position_transform: vec4<f32>,
    profile: vec4<f32>,
    detail: vec4<f32>,
    lod: vec4<f32>,
    color: vec4<f32>,
    motion: vec4<f32>,
    seed: vec4<u32>,
    basis_u: vec4<f32>,
    basis_v: vec4<f32>,
    basis_n: vec4<f32>,
    closeup_camera: vec4<f32>,
    closeup_view: vec4<f32>,
    closeup_particle: vec4<f32>,
    gaps: array<vec4<f32>, 4>,
    phase_samples: array<vec4<f32>, 8>,
    lighting: RingLightingUniform,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> ring_display: RingDisplayUniform;

fn phase_sample(sample_index: u32) -> f32 {
    let packed = ring_display.phase_samples[sample_index / 4u];
    let lane = sample_index % 4u;
    return select(
        select(packed.x, packed.y, lane == 1u),
        select(packed.z, packed.w, lane == 3u),
        lane >= 2u,
    );
}

fn phase_at(radial_fraction: f32) -> f32 {
    let table_position = clamp(radial_fraction, 0.0, 1.0) * 31.0;
    let first_index = u32(floor(table_position));
    let second_index = min(first_index + 1u, 31u);
    let first_phase = phase_sample(first_index);
    let second_phase = phase_sample(second_index);
    let phase_delta = atan2(sin(second_phase - first_phase), cos(second_phase - first_phase));
    return first_phase + phase_delta * fract(table_position);
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);

    // The shared mesh is a flat annulus with a normalized inner radius of 0.5.
    // Map that edge to this profile's generated inner radius without changing
    // the material coordinates or creating geometric thickness.
    let mesh_radius = length(vertex.position.xy);
    let radial_fraction = clamp((mesh_radius - 0.5) * 2.0, 0.0, 1.0);
    let mapped_radius = mix(ring_display.profile.x, 1.0, radial_fraction);
    vertex.position = vec3<f32>(normalize(vertex.position.xy) * mapped_radius, 0.0);
    vertex.normal = vec3<f32>(0.0, 0.0, 1.0);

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
    out.uv = vertex.uv * 2.0 - vec2<f32>(1.0);
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let ring_position = in.uv;
    let mesh_radius = length(ring_position);
    let radial_fraction = clamp((mesh_radius - 0.5) * 2.0, 0.0, 1.0);
    let radial_footprint = max(fwidth(radial_fraction), 0.00001);
    let inner_coverage = smoothstep(0.0, radial_footprint, radial_fraction);
    let outer_coverage = 1.0 - smoothstep(1.0 - radial_footprint, 1.0, radial_fraction);
    let edge_coverage = inner_coverage * outer_coverage;
    if edge_coverage <= 0.001 {
        discard;
    }

    let seed_offset = f32(ring_display.seed.y % 256u) * 0.024543693;
    let static_angle = atan2(ring_position.y, ring_position.x);

    // The shared profile function also drives analytic ring shadows on the host.
    let radial_profile = ring_radial_profile(
        radial_fraction,
        ring_display.profile.x,
        ring_display.seed.xy,
    );
    let band_density = radial_profile.x;
    let broad_noise = radial_profile.y;
    let fine_noise = radial_profile.z;
    let ringlet_density = radial_profile.w;
    let wide_annulus = smoothstep(0.18, 0.55, max(1.0 - ring_display.profile.x, 0.0));
    let gap_density = ring_gap_density(radial_fraction, radial_footprint, ring_display.gaps);
    let resolved_radial_density = clamp(band_density * gap_density, 0.0, 1.0);
    let radial_particle_fill = smoothstep(0.18, 0.42, resolved_radial_density);

    let sampled_phase = phase_at(radial_fraction);
    let epoch_phase = ring_display.motion.z;
    let sampled_phase_delta = atan2(
        sin(sampled_phase - epoch_phase),
        cos(sampled_phase - epoch_phase),
    );
    let grain_phase_weight = clamp(min(ring_display.motion.x, ring_display.motion.y), 0.0, 1.0);
    // The CPU fades motion before adjacent phase samples become ambiguous.
    // Fall back to the seeded epoch phase so the grain grid cannot fold into
    // moving hatch artifacts when the radial phase table is under-resolved.
    let phase = epoch_phase + sampled_phase_delta * grain_phase_weight;
    let radial_width_fraction = max(1.0 - ring_display.profile.x, 0.0001);
    let static_angular_distance_in_widths =
        static_angle * mesh_radius / radial_width_fraction;
    let moving_angular_distance_in_widths =
        (static_angle - phase) * mesh_radius / radial_width_fraction;
    let clump_coordinate = vec2<f32>(
        radial_fraction * 5.5,
        static_angular_distance_in_widths * 0.28,
    );
    let clump_noise = value_noise(clump_coordinate, 0x51ed270bu, ring_display.seed.xy) * 2.0 - 1.0;
    let clump_footprint = max(fwidth(clump_coordinate.x), fwidth(clump_coordinate.y));
    let clump_filter = 1.0 - smoothstep(0.75, 1.8, clump_footprint);
    let streak_coordinate = vec2<f32>(
        radial_fraction * 39.0,
        static_angular_distance_in_widths * 0.075,
    );
    let streak_noise = value_noise(streak_coordinate, 0x90fe27a1u, ring_display.seed.xy) * 2.0 - 1.0;
    let streak_filter = 1.0 - smoothstep(
        0.75,
        1.8,
        max(fwidth(streak_coordinate.x), fwidth(streak_coordinate.y)),
    );
    let intermediate_detail =
        ring_display.detail.z * clump_filter * radial_particle_fill;
    let clump_tint = clamp(
        1.0 + clump_noise * ring_display.profile.w * 0.12 * intermediate_detail
            + streak_noise * ring_display.profile.w * 0.05 * streak_filter * intermediate_detail,
        0.82,
        1.18,
    );

    // Radial ringlets and gaps are fixed in the profile. Moving clumps change
    // shading and particle placement, never the radial optical-depth mask.
    let optical_depth = max(0.0, ring_display.profile.y * band_density * gap_density);
    let plane_side = select(-1.0, 1.0, is_front);
    let plane_normal = normalize(ring_display.basis_n.xyz) * plane_side;
    let view_cosine = max(abs(dot(plane_normal, pbr_input.V)), 0.075);
    let continuous_alpha = (1.0 - exp(-optical_depth / view_cosine)) * edge_coverage;
    let material_luminance = dot(ring_display.color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let dark_material = 1.0 - smoothstep(0.10, 0.32, material_luminance);
    let radial_variation = 0.14 + dark_material * 0.24 + wide_annulus * 0.05;
    let broad_tone = (broad_noise - 0.5) * radial_variation;
    let fine_tone = (fine_noise - 0.5) * radial_variation * 0.20;
    let ringlet_tone = (ringlet_density - 1.0) * radial_variation * 0.10;
    let radial_tint = clamp(
        vec3<f32>(
            1.0 + broad_tone + fine_tone,
            1.0 + broad_tone * 0.74 + fine_tone * 0.60,
            1.0 + broad_tone * 0.42 - fine_tone * 0.25 + ringlet_tone,
        ),
        vec3<f32>(0.72),
        vec3<f32>(1.28),
    );
    let continuous_color = ring_display.color.rgb * radial_tint;

    let grain_scale = max(ring_display.detail.x, 0.0001);
    let grain_coordinate_unrotated = vec2<f32>(
        radial_fraction,
        static_angular_distance_in_widths,
    ) / grain_scale;
    let grain_field_angle = ring_hash(
        vec2<i32>(0, 0),
        0x6a09e667u,
        ring_display.seed.xy,
    ) * 6.28318530718;
    let grain_coordinate = vec2<f32>(
        grain_coordinate_unrotated.x * cos(grain_field_angle)
            - grain_coordinate_unrotated.y * sin(grain_field_angle),
        grain_coordinate_unrotated.x * sin(grain_field_angle)
            + grain_coordinate_unrotated.y * cos(grain_field_angle),
    );
    let ring_radius_fraction = mix(ring_display.profile.x, 1.0, radial_fraction);
    let ring_local_position = normalize(ring_position) * ring_radius_fraction;
    let host_radius_display = max(ring_display.closeup_camera.w, 0.0001);
    let outer_radius_display = host_radius_display * ring_display.lighting.profile.y;
    let surface_offset_display = vec3<f32>(
        ring_local_position * outer_radius_display - ring_display.closeup_camera.xy,
        -ring_display.closeup_camera.z,
    );
    let particle_size_display = max(
        outer_radius_display * radial_width_fraction * grain_scale,
        0.0001,
    );
    let distance_in_host_radii = length(surface_offset_display) / host_radius_display;
    let local_proximity = 1.0 - smoothstep(0.12, 1.6, distance_in_host_radii);
    let surface_depth = dot(surface_offset_display, ring_display.closeup_view.xyz);
    let projected_particle_size_px = particle_size_display * 0.65 * ring_display.closeup_view.w
        / max(surface_depth, 0.0001);
    let screen_resolution = smoothstep(0.55, 1.35, projected_particle_size_px);
    let particle_mix = ring_display.detail.w * local_proximity * screen_resolution
        * select(0.0, 1.0, surface_depth > 0.0);

    // Choose a deterministic, jittered Voronoi site instead of assigning one
    // particle to each visible texture cell. This removes the regular hatch
    // while keeping every clump fixed in ring-local coordinates.
    let base_cell = vec2<i32>(floor(grain_coordinate));
    var grain_cell = base_cell;
    var grain_center = vec2<f32>(base_cell) + vec2<f32>(0.5, 0.5);
    var nearest_site_distance = 1.0e6;
    for (var cell_x = -1; cell_x <= 1; cell_x += 1) {
        for (var cell_y = -1; cell_y <= 1; cell_y += 1) {
            let candidate_cell = base_cell + vec2<i32>(cell_x, cell_y);
            let candidate_center = vec2<f32>(candidate_cell) + vec2<f32>(
                -0.18 + ring_hash(candidate_cell, 0x2d31a7f5u, ring_display.seed.xy) * 1.36,
                -0.18 + ring_hash(candidate_cell, 0x73a954cbu, ring_display.seed.xy) * 1.36,
            );
            let candidate_delta = grain_coordinate - candidate_center;
            let candidate_distance = dot(candidate_delta, candidate_delta);
            if candidate_distance < nearest_site_distance {
                nearest_site_distance = candidate_distance;
                grain_cell = candidate_cell;
                grain_center = candidate_center;
            }
        }
    }
    let grain_rotation = ring_hash(grain_cell, 0xb5297a4du, ring_display.seed.xy) * 6.28318530718;
    let grain_delta = grain_coordinate - grain_center;
    let grain_field_cos = cos(grain_field_angle);
    let grain_field_sin = sin(grain_field_angle);
    let grain_center_material = vec2<f32>(
        grain_center.x * grain_field_cos + grain_center.y * grain_field_sin,
        -grain_center.x * grain_field_sin + grain_center.y * grain_field_cos,
    ) * grain_scale;
    let grain_radius = (0.25 + 0.16 * ring_hash(grain_cell, 0x3971a1e5u, ring_display.seed.xy))
        * ring_display.closeup_particle.x;
    let grain_aspect = 0.72 + 0.70 * ring_hash(grain_cell, 0xc50498e3u, ring_display.seed.xy);
    // Keep gap occupancy independent of particle diameter. The particle-gap
    // helper also caps pixel filtering to preserve each narrow gap's interior.
    let site_gap_density = ring_particle_gap_density(
        grain_center_material.x,
        radial_footprint,
        ring_display.gaps,
    );
    let site_gap_response = site_gap_density * site_gap_density;
    let site_occupancy = mix(ring_display.closeup_particle.y, 1.0, site_gap_response);
    let site_presence = select(
        0.0,
        1.0,
        ring_hash(grain_cell, 0x7f4a7c15u, ring_display.seed.xy) < site_occupancy,
    );
    let grain_rotated = vec2<f32>(
        grain_delta.x * cos(grain_rotation) - grain_delta.y * sin(grain_rotation),
        grain_delta.x * sin(grain_rotation) + grain_delta.y * cos(grain_rotation),
    );
    let radial_axis = vec2<f32>(cos(static_angle), sin(static_angle));
    let tangent_axis = vec2<f32>(-radial_axis.y, radial_axis.x);
    let view_in_plane = ring_display.closeup_view.xy;
    let view_in_plane_length = length(view_in_plane);
    let view_axis_polar = vec2<f32>(
        dot(view_in_plane, radial_axis),
        dot(view_in_plane, tangent_axis),
    ) / max(view_in_plane_length, 0.0001);
    let view_axis_angle = grain_rotation + grain_field_angle;
    let view_axis = vec2<f32>(
        view_axis_polar.x * cos(view_axis_angle) - view_axis_polar.y * sin(view_axis_angle),
        view_axis_polar.x * sin(view_axis_angle) + view_axis_polar.y * cos(view_axis_angle),
    );
    let foreshortening = abs(ring_display.closeup_view.z);
    let silhouette_expansion = min(1.0 / max(foreshortening, 0.15), 5.0);
    let view_axis_delta = dot(grain_rotated, view_axis);
    let view_shaped_delta = grain_rotated
        + view_axis * view_axis_delta * (silhouette_expansion - 1.0);
    let normalized_grain = view_shaped_delta / vec2<f32>(grain_radius * grain_aspect, grain_radius);
    let grain_angle = atan2(normalized_grain.y, normalized_grain.x);
    let facet_count = 5.0 + f32(
        hash_u32(u32(ring_hash(grain_cell, 0xe9a79013u, ring_display.seed.xy) * 16777216.0)) % 4u,
    );
    let grain_edge = 1.0 + 0.08 * sin(
        grain_angle * facet_count + ring_hash(grain_cell, 0x45c0e8d1u, ring_display.seed.xy) * 6.28318530718,
    ) + 0.035 * sin(grain_angle * (facet_count + 2.0));
    let grain_distance = length(normalized_grain) / grain_edge;
    let grain_antialias = max(fwidth(grain_distance), 0.0001);
    let grain_coverage = 1.0 - smoothstep(
        1.0 - grain_antialias,
        1.0 + grain_antialias,
        grain_distance,
    );
    // Filter each particle fragment at pixel resolution, with edge softness
    // capped by its authored gap width so narrow gaps attenuate silhouette spill.
    let fragment_gap_density = ring_particle_gap_density(
        radial_fraction,
        radial_footprint,
        ring_display.gaps,
    );
    let gap_particle_visibility = mix(
        ring_display.closeup_particle.z,
        1.0,
        fragment_gap_density,
    );
    let site_optical_depth = max(
        ring_display.profile.y * band_density * site_gap_density,
        0.0,
    );
    let site_alpha = (1.0 - exp(-site_optical_depth / view_cosine)) * edge_coverage;
    let expected_particle_coverage = max(
        0.48 * site_occupancy * ring_display.closeup_particle.x * ring_display.closeup_particle.x,
        0.015,
    );
    let particle_alpha = grain_coverage * site_presence
        * min(site_alpha / expected_particle_coverage, 1.0)
        * gap_particle_visibility;
    let particle_transition = particle_mix * max(radial_particle_fill, site_presence);
    let alpha = mix(continuous_alpha, particle_alpha, particle_transition);
    let visible_grain = grain_coverage * particle_transition * site_presence
        * gap_particle_visibility;

    let grain_tint = 0.72 + 0.55 * ring_hash(grain_cell, 0x14f083e1u, ring_display.seed.xy);
    let local_clump_tint = mix(clump_tint, 1.0, particle_mix);
    let grain_color = continuous_color * grain_tint * local_clump_tint;
    let lit_color = mix(continuous_color, grain_color, visible_grain)
        * ring_display.motion.w;

    // A very shallow, deterministic radial normal wave gives the bands soft
    // light and shade. It changes neither the annulus silhouette nor its
    // material coordinates, and fades out when the waves become subpixel.
    let broad_relief_coordinate = radial_fraction * (6.0 + f32(ring_display.seed.x % 4u));
    let relief_phase = broad_relief_coordinate * 6.28318530718 + seed_offset;
    let relief_footprint = fwidth(relief_phase);
    let relief_filter = 1.0 - smoothstep(0.8, 1.8, relief_footprint);
    let radial_relief_slope = (
        0.026 * cos(relief_phase) + 0.015 * cos(relief_phase * 1.7 + seed_offset)
    ) * relief_filter;
    let radial_direction = normalize(
        ring_display.basis_u.xyz * ring_position.x
            + ring_display.basis_v.xyz * ring_position.y,
    );
    let smooth_normal = normalize(
        plane_normal + radial_direction * radial_relief_slope * plane_side,
    );
    let facet_slope = clamp(tan(ring_display.detail.y), 0.0, 0.7);
    let facet_x = (ring_hash(grain_cell, 0xa52931d3u, ring_display.seed.xy) * 2.0 - 1.0) * facet_slope;
    let facet_y = (ring_hash(grain_cell, 0x32b89a51u, ring_display.seed.xy) * 2.0 - 1.0) * facet_slope;
    let virtual_particle_xy = clamp(normalized_grain, vec2<f32>(-1.0), vec2<f32>(1.0)) * 0.72;
    let virtual_particle_height = sqrt(max(1.0 - dot(virtual_particle_xy, virtual_particle_xy), 0.04));
    let particle_normal = normalize(
        plane_normal * virtual_particle_height
            + normalize(ring_display.basis_u.xyz) * (virtual_particle_xy.x + facet_x)
            + normalize(ring_display.basis_v.xyz) * (virtual_particle_xy.y + facet_y),
    );
    let facet_normal = normalize(mix(smooth_normal, particle_normal, 0.92));
    let lit_normal = normalize(mix(smooth_normal, facet_normal, visible_grain));
    pbr_input.world_normal = lit_normal;
    pbr_input.N = lit_normal;
    pbr_input.material.base_color = vec4<f32>(lit_color, alpha);
    pbr_input.material.perceptual_roughness = ring_display.profile.z;

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    let display_world_position = pbr_input.world_position;
    pbr_input.world_position = vec4<f32>(
        display_world_position.xyz * ring_display.position_transform.x
            + ring_display.position_transform.yzw,
        display_world_position.w,
    );
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    pbr_input.world_position = display_world_position;
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    out.color = vec4<f32>(
        max(out.color.rgb, lit_color * RING_MINIMUM_DIFFUSE_FILL),
        out.color.a,
    );
    let ring_radius_host_radii = mix(
        ring_display.lighting.profile.x,
        ring_display.lighting.profile.y,
        radial_fraction,
    );
    let ring_direction_system = normalize(
        ring_display.basis_u.xyz * ring_position.x
            + ring_display.basis_v.xyz * ring_position.y,
    );
    let ring_point_host_radii = ring_direction_system * ring_radius_host_radii;
    var host_shadow = 0.0;
    var total_shadow_weight = 0.0;
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let weight = ring_display.lighting.star_weights[source_index];
        if weight > 0.0 {
            let source = ring_display.lighting.star_offsets[source_index];
            host_shadow += weight * ring_host_shadow_visibility(
                ring_point_host_radii,
                source,
            );
            total_shadow_weight += weight;
        }
    }
    host_shadow = select(
        1.0,
        host_shadow / max(total_shadow_weight, 0.0001),
        total_shadow_weight > 0.0,
    );
    out.color = vec4<f32>(
        out.color.rgb * mix(RING_HOST_SHADOW_FLOOR, 1.0, host_shadow),
        out.color.a,
    );
    return out;
}
