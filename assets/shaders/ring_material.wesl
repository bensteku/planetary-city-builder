import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import package::shaders::ring_profile::{
    ring_gap_density,
    ring_hash,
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

fn host_shadow_visibility(ring_point_host_radii: vec3<f32>) -> f32 {
    let weights = ring_display.lighting.star_weights;
    var visibility = 0.0;
    var total_weight = 0.0;
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let weight = weights[source_index];
        if weight > 0.0 {
            let source = ring_display.lighting.star_offsets[source_index];
            let to_star = source.xyz - ring_point_host_radii;
            let star_distance = length(to_star);
            let light_direction = to_star / max(star_distance, 0.0001);
            let closest_t = -dot(ring_point_host_radii, light_direction);
            var blocked = 0.0;
            if closest_t > 0.0 && closest_t < star_distance {
                let closest_point = ring_point_host_radii + light_direction * closest_t;
                let penumbra_radius = max(tan(source.w) * closest_t, 0.0015);
                blocked = 1.0 - smoothstep(
                    1.0 - penumbra_radius,
                    1.0 + penumbra_radius,
                    length(closest_point),
                );
            }
            visibility += weight * (1.0 - blocked);
            total_weight += weight;
        }
    }
    return select(1.0, visibility / max(total_weight, 0.0001), total_weight > 0.0);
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
    let grain_coordinate = vec2<f32>(
        radial_fraction,
        moving_angular_distance_in_widths,
    ) / grain_scale;
    let grain_cell = vec2<i32>(floor(grain_coordinate));
    let grain_local = fract(grain_coordinate);
    let grain_center = vec2<f32>(
        0.5 + (ring_hash(grain_cell, 0x2d31a7f5u, ring_display.seed.xy) - 0.5) * 0.28,
        0.5 + (ring_hash(grain_cell, 0x73a954cbu, ring_display.seed.xy) - 0.5) * 0.28,
    );
    let grain_rotation = ring_hash(grain_cell, 0xb5297a4du, ring_display.seed.xy) * 6.28318530718;
    let grain_delta = grain_local - grain_center;
    let grain_rotated = vec2<f32>(
        grain_delta.x * cos(grain_rotation) - grain_delta.y * sin(grain_rotation),
        grain_delta.x * sin(grain_rotation) + grain_delta.y * cos(grain_rotation),
    );
    let grain_radius = 0.37 + 0.10 * ring_hash(grain_cell, 0x3971a1e5u, ring_display.seed.xy);
    let grain_aspect = 0.62 + 0.72 * ring_hash(grain_cell, 0xc50498e3u, ring_display.seed.xy);
    let normalized_grain = grain_rotated / vec2<f32>(grain_radius * grain_aspect, grain_radius);
    let grain_angle = atan2(normalized_grain.y, normalized_grain.x);
    let facet_count = 4.0 + f32(
        hash_u32(u32(ring_hash(grain_cell, 0xe9a79013u, ring_display.seed.xy) * 16777216.0)) % 4u,
    );
    let grain_edge = 1.0 + 0.11 * sin(
        grain_angle * facet_count + ring_hash(grain_cell, 0x45c0e8d1u, ring_display.seed.xy) * 6.28318530718,
    ) + 0.05 * sin(grain_angle * (facet_count + 2.0));
    let grain_distance = length(normalized_grain) / grain_edge;
    let grain_antialias = max(fwidth(grain_distance), 0.0001);
    let grain_coverage = 1.0 - smoothstep(
        1.0 - grain_antialias,
        1.0 + grain_antialias,
        grain_distance,
    );
    // Keep the particle population from forming time-varying holes that can
    // masquerade as ring gaps. Clumping is expressed through particle tint.
    let grain_pixel_size = 1.0 / max(
        max(fwidth(grain_coordinate.x), fwidth(grain_coordinate.y)),
        0.0001,
    );
    let grain_filter = smoothstep(0.45, 1.2, grain_pixel_size);
    let particle_mix = ring_display.detail.w * grain_filter;
    let expected_particle_coverage = max(radial_particle_fill * 0.48, 0.12);
    let particle_alpha = grain_coverage * min(continuous_alpha / expected_particle_coverage, 1.0);
    let particle_transition = particle_mix * radial_particle_fill;
    let alpha = mix(continuous_alpha, particle_alpha, particle_transition);
    let visible_grain = grain_coverage * particle_transition;

    let grain_tint = 0.52 + 0.96 * ring_hash(grain_cell, 0x14f083e1u, ring_display.seed.xy);
    let grain_color = continuous_color * grain_tint * clump_tint;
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
    let facet_slope = tan(ring_display.detail.y);
    let facet_x = (ring_hash(grain_cell, 0xa52931d3u, ring_display.seed.xy) * 2.0 - 1.0) * facet_slope;
    let facet_y = (ring_hash(grain_cell, 0x32b89a51u, ring_display.seed.xy) * 2.0 - 1.0) * facet_slope;
    let facet_normal = normalize(
        smooth_normal
            + normalize(ring_display.basis_u.xyz) * facet_x
            + normalize(ring_display.basis_v.xyz) * facet_y,
    );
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
    let host_shadow = host_shadow_visibility(ring_point_host_radii);
    out.color = vec4<f32>(
        out.color.rgb * mix(RING_HOST_SHADOW_FLOOR, 1.0, host_shadow),
        out.color.a,
    );
    return out;
}
