import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import package::shaders::ring_profile::{
    ring_hash,
    ring_gap_density,
    ring_host_shadow_visibility,
    ring_particle_gap_density,
    ring_radial_profile,
    ring_value_noise as value_noise,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    render::{
        mesh_functions,
        view_transformations::{direction_world_to_view, position_view_to_clip},
    },
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::{direction_world_to_view, position_view_to_clip},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

// Retain a small material cue when the fixed sunlight exposure sees grazing light.
const RING_MINIMUM_DIFFUSE_FILL: f32 = 0.08;
const RING_HOST_SHADOW_FLOOR: f32 = 0.012;
const RING_CLOSE_DETAIL_START_HOST_RADII: f32 = 0.45;
const RING_CLOSE_DETAIL_END_HOST_RADII: f32 = 2.25;
// Tier split thresholds are measured in the current coarser tier's particle diameters.
const RING_PARTICLE_TIER_0_SPLIT_START_DIAMETERS: f32 = 200.0;
const RING_PARTICLE_TIER_1_SPLIT_START_DIAMETERS: f32 = 100.0;
const RING_PARTICLE_TIER_2_SPLIT_START_DIAMETERS: f32 = 80.0;
const RING_PARTICLE_TIER_3_SPLIT_START_DIAMETERS: f32 = 60.0;
const RING_PARTICLE_TIER_0_SPLIT_FULL_DIAMETERS: f32 = 40.0;
const RING_PARTICLE_TIER_1_SPLIT_FULL_DIAMETERS: f32 = 20.0;
const RING_PARTICLE_TIER_2_SPLIT_FULL_DIAMETERS: f32 = 16.0;
const RING_PARTICLE_TIER_3_SPLIT_FULL_DIAMETERS: f32 = 12.0;
// Keep both particle tiers at partial weight through only the middle of the
// nominal split, reducing the distance band where their patterns overlap.
const RING_PARTICLE_BLEND_WEIGHT_START: f32 = 0.15;
const RING_PARTICLE_BLEND_WEIGHT_END: f32 = 0.85;
// Exact fifths keep the particle-cell lattice nested between detail tiers.
const RING_PARTICLE_TIER_SPACING_SCALE: f32 = 0.2;
// Numerical divide-by-zero guard in display units; mirror the Rust diagnostic constant.
const RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS: f32 = 1.0e-12;
// Mirror WAKE_MOON_CONTACT_CLEARANCE_FACTOR in ring_wake_field.rs.
const RING_MOON_CONTACT_CLEARANCE_FACTOR: f32 = 1.15;
// Mirror WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII in ring_wake_field.rs.
const RING_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII: f32 = 4.0;
// Mirror WAKE_MOON_CONTACT_ALONG_TRACK_RECOVERY_RADII in ring_wake_field.rs.
const RING_MOON_CONTACT_ALONG_TRACK_RECOVERY_RADII: f32 = 6.0;
const RING_MOON_DENSITY_ENVELOPE_RADII: f32 = 1.75;
// Mirror WAKE_SHEAR_SIGMA_RECOVERY_FRACTION in ring_wake_field.rs.
const RING_MOON_SHEAR_SIGMA_RECOVERY_FRACTION: f32 = 0.45;
// Mirror WAKE_MAX_FLOW_SHEAR_STRENGTH in ring_wake_field.rs.
const RING_MOON_MAX_FLOW_SHEAR_STRENGTH: f32 = 0.8;
// Mirror WAKE_MAX_FLOW_EXPANSION_STRENGTH in ring_wake_field.rs.
const RING_MOON_MAX_FLOW_EXPANSION_STRENGTH: f32 = 3.0;
// Mirror WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER in ring_wake_field.rs.
const RING_MOON_FLOW_EXPANSION_STRENGTH_MULTIPLIER: f32 = 4.0;
// Mirror WAKE_MAP_INVERSE_ITERATIONS in ring_wake_field.rs.
const RING_MOON_MAP_INVERSE_ITERATIONS: i32 = 4;
// Mirror the inclined-wake profile values from ring_wakes/nodes.rs.
const RING_WAKE_PATCH_MINIMUM_ACTIVITY: f32 = 0.001;
const RING_WAKE_PATCH_APPROACH_FADE_END_FRACTION: f32 = 0.65;
const RING_WAKE_PATCH_DOWNSTREAM_FADE_START_FRACTION: f32 = 0.75;
const RING_WAKE_PATCH_CROSS_TRACK_FADE_START_FRACTION: f32 = 0.72;
const RING_WAKE_PATCH_TAIL_DECAY_GAIN: f32 = 0.9;
// Mirror WAKE_EXPANSION_RECOVERY_RADII in ring_wake_field.rs.
const RING_MOON_EXPANSION_RECOVERY_RADII: f32 = 3.0;
// Mirror WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII in ring_wake_field.rs.
const RING_MOON_CORE_SITE_ADDITION_RECOVERY_END: f32 = 1.05;
const RING_PARTICLE_BASE_MEAN_SITES_PER_CELL: f32 = 1.5;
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

struct RingMoonWakeUniform {
    center_weight: vec4<f32>,
    shape_reach: vec4<f32>,
    relative_velocity: vec4<f32>,
    clearance_geometry: vec4<f32>,
    clearance_profile: vec4<f32>,
    motion_axis: vec4<f32>,
    wing_basis: vec4<f32>,
    wing_geometry: vec4<f32>,
    wing_flow: vec4<f32>,
    response_profile: vec4<f32>,
    site_profile: vec4<f32>,
}

struct RingMoonWakePatchUniform {
    center_activity: vec4<f32>,
    basis: vec4<f32>,
    extent_height: vec4<f32>,
    profile: vec4<f32>,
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
    closeup_particle: vec4<f32>,
    // The CPU ranks all candidates by camera-local wake relevance and packs the best eight.
    moon_wakes: array<RingMoonWakeUniform, 8>,
    moon_wake_count: vec4<u32>,
    moon_wake_patches: array<RingMoonWakePatchUniform, 16>,
    moon_wake_patch_count: vec4<u32>,
    gaps: array<vec4<f32>, 4>,
    phase_offsets: array<vec4<f32>, 256>,
    lighting: RingLightingUniform,
}

struct RingParticleSample {
    coverage: f32,
    tint: f32,
    normal: vec3<f32>,
    opacity_coverage: f32,
    transition_seed: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> ring_display: RingDisplayUniform;

fn rotate_ring_point(point: vec2<f32>, angle: f32) -> vec2<f32> {
    let sine = sin(angle);
    let cosine = cos(angle);
    return vec2<f32>(
        point.x * cosine - point.y * sine,
        point.x * sine + point.y * cosine,
    );
}

fn ring_particle_floor_div(value: i32, divisor: i32) -> i32 {
    let quotient = value / divisor;
    let remainder = value % divisor;
    if remainder < 0 {
        return quotient - 1;
    }
    return quotient;
}

fn ring_particle_tier_cell_scale(detail_tier: u32) -> i32 {
    if detail_tier == 0u {
        return 1;
    }
    if detail_tier == 1u {
        return 5;
    }
    if detail_tier == 2u {
        return 25;
    }
    if detail_tier == 3u {
        return 125;
    }
    return 625;
}

// Each fine cell inherits a seed from its parent cell, then adds its stable
// child offset. The iterative fold makes a tier's key identical to the key
// used for that same cell when it is sampled as the parent of the next tier.
fn ring_particle_hierarchy_key(
    cell: vec2<i32>,
    detail_tier: u32,
    seed: vec2<u32>,
) -> u32 {
    var child_scale = ring_particle_tier_cell_scale(detail_tier);
    var parent_cell = vec2<i32>(
        ring_particle_floor_div(cell.x, child_scale),
        ring_particle_floor_div(cell.y, child_scale),
    );
    var key = u32(ring_hash(parent_cell, 0x51ed270bu, seed) * 16777216.0);

    for (var level = 0u; level < detail_tier; level += 1u) {
        child_scale = child_scale / 5;
        let child_level_cell = vec2<i32>(
            ring_particle_floor_div(cell.x, child_scale),
            ring_particle_floor_div(cell.y, child_scale),
        );
        let child_slot = child_level_cell - parent_cell * 5;
        let level_salt = key ^ (0x9e3779b9u * (level + 1u)) ^ 0x90fe27a1u;
        key = u32(ring_hash(child_slot, level_salt, seed) * 16777216.0);
        parent_cell = child_level_cell;
    }
    return key;
}

// A seeded jittered cell field supplies close particles directly in the
// annulus fragment shader. The carrier mesh remains flat; only its local
// shading mask and virtual normal change, so the cost is bounded by covered
// pixels rather than a CPU-expanded quad for every particle.
fn ring_particle_field(
    point: vec2<f32>,
    reference_point: vec2<f32>,
    point_dx: vec2<f32>,
    point_dy: vec2<f32>,
    outer_radius: f32,
    inner_fraction: f32,
    cell_spacing: f32,
    radial_footprint: f32,
    rotation: f32,
    differential_phase_gradient: f32,
    normal_side: f32,
    wake_world_position: vec2<f32>,
    phase: f32,
    wake_detail_weight: f32,
    detail_tier: u32,
) -> RingParticleSample {
    let seed = ring_display.seed.xy;
    let inner_radius = outer_radius * inner_fraction;
    // Keep site offsets local to this cell. Building a large global site
    // center before subtracting the fragment loses fine-tier subcell bits.
    // Invert the smooth site-center map at the fragment, then run the ordinary
    // fixed 5x5 source-site search around that preimage. This keeps the search
    // bounded even when a grain center moves by more than one local cell.
    var source_world_offset = vec2<f32>(0.0);
    if wake_detail_weight > 0.001 {
        source_world_offset = ring_moon_site_source_position(
            wake_world_position,
            wake_detail_weight,
        ) - wake_world_position;
    }
    let source_point_offset = rotate_ring_point(source_world_offset, rotation - phase);
    let sampling_point = point + source_point_offset;
    let cell_position = sampling_point / cell_spacing;
    let cell = vec2<i32>(floor(cell_position));
    let local_point = fract(cell_position);
    var closest_distance = 1000000.0;
    var selected_cell = vec2<i32>(0);
    var selected_cell_key = 0u;
    var selected_site_index = 0;
    var selected_center_delta = vec2<f32>(0.0);
    var selected_reference_center_delta = vec2<f32>(0.0);

    // Hierarchically seeded jittered Cartesian cells avoid the repeated radial
    // bands of polar rows. Variable site counts keep the field irregular while
    // its material coordinates advect with local orbital phase.
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let candidate_cell = cell + vec2<i32>(x, y);
            let candidate_key = ring_particle_hierarchy_key(
                candidate_cell,
                detail_tier,
                seed,
            );
            let count_roll = ring_hash(
                candidate_cell,
                candidate_key ^ 0x2c1b3c6du,
                seed,
            );
            var base_site_count = 0;
            if count_roll >= 0.125 {
                base_site_count = 1;
            }
            if count_roll >= 0.375 {
                base_site_count = 2;
            }
            var site_count = base_site_count;
            if wake_detail_weight > 0.001 {
                site_count += 1;
            }
            for (var site_index = 0; site_index < site_count; site_index += 1) {
                let site_salt = u32(site_index) * 0x9e3779b9u;
                let jitter = vec2<f32>(
                    0.04 + ring_hash(
                        candidate_cell,
                        candidate_key ^ site_salt ^ 0x31a7d915u,
                        seed,
                    ) * 0.92,
                    0.04 + ring_hash(
                        candidate_cell,
                        candidate_key ^ site_salt ^ 0x713bcac5u,
                        seed,
                    ) * 0.92,
                );
                let center_offset = vec2<f32>(candidate_cell - cell) + jitter;
                let candidate_center_delta = (center_offset - local_point) * cell_spacing;
                let candidate_source_world_delta = rotate_ring_point(
                    candidate_center_delta,
                    phase - rotation,
                );
                let candidate_world_delta = source_world_offset + candidate_source_world_delta;
                let candidate_world_position = wake_world_position + candidate_world_delta;
                var site_response = vec4<f32>(0.0, 0.0, 1.0, 1.0);
                if wake_detail_weight > 0.001 {
                    site_response = ring_moon_site_response(
                        candidate_world_position,
                        wake_detail_weight,
                    );
                }
                let site_displacement = site_response.xy;
                let deformed_world_delta = candidate_world_delta + site_displacement;
                let deformed_center_delta = rotate_ring_point(
                    deformed_world_delta,
                    rotation - phase,
                );
                let candidate_distance = dot(deformed_center_delta, deformed_center_delta)
                    / max(cell_spacing * cell_spacing, 0.0000000001);
                let is_extra_site = site_index >= base_site_count;
                let site_density = site_response.w;
                let extra_site_probability = clamp(
                    (site_density - 1.0) * RING_PARTICLE_BASE_MEAN_SITES_PER_CELL,
                    0.0,
                    1.0,
                );
                let site_probability = select(1.0, extra_site_probability, is_extra_site);
                let site_survival_roll = ring_hash(
                    candidate_cell,
                    candidate_key ^ site_salt ^ 0xb5297a4du,
                    seed,
                );
                if (!is_extra_site || site_survival_roll < site_probability)
                    && candidate_distance < closest_distance
                {
                    closest_distance = candidate_distance;
                    selected_cell = candidate_cell;
                    selected_cell_key = candidate_key;
                    selected_site_index = site_index;
                    selected_center_delta = deformed_center_delta;
                    selected_reference_center_delta = source_point_offset + candidate_center_delta;
                }
            }
        }
    }

    if closest_distance >= 100000.0 {
        return RingParticleSample(0.0, 1.0, ring_display.basis_n.xyz, 0.0, 0.5);
    }

    // Keep authored ring profiles and gaps anchored to the undeformed site.
    let point_radius = length(reference_point);
    let radial_axis = normalize(reference_point);
    let tangent_axis = vec2<f32>(-radial_axis.y, radial_axis.x);
    let candidate_radius = (
        point_radius + dot(selected_reference_center_delta, radial_axis)
    ) / max(outer_radius, 0.0001);
    if candidate_radius < inner_fraction || candidate_radius > 1.0 {
        return RingParticleSample(0.0, 1.0, ring_display.basis_n.xyz, 0.0, 0.5);
    }
    let candidate_radial_fraction = clamp(
        (candidate_radius - inner_fraction) / max(1.0 - inner_fraction, 0.0001),
        0.0,
        1.0,
    );
    let gap_density = ring_particle_gap_density(
        candidate_radial_fraction,
        radial_footprint,
        ring_display.gaps,
    );
    let occupancy = max(gap_density * gap_density, ring_display.closeup_particle.y);
    let selected_site_salt = u32(selected_site_index) * 0x9e3779b9u;
    let transition_seed = ring_hash(
        selected_cell,
        selected_cell_key ^ selected_site_salt ^ 0x589965ccu,
        seed,
    );
    let alpha_scale = mix(ring_display.closeup_particle.z, 1.0, gap_density);
    if ring_hash(
        selected_cell,
        selected_cell_key ^ selected_site_salt ^ 0xa0761d65u,
        seed,
    ) > occupancy {
        return RingParticleSample(
            0.0,
            1.0,
            ring_display.basis_n.xyz * normal_side,
            0.0,
            transition_seed,
        );
    }

    let radii = cell_spacing * vec2<f32>(
        0.43 + ring_hash(
            selected_cell,
            selected_cell_key ^ selected_site_salt ^ 0xe7037ed1u,
            seed,
        ) * 0.15,
        0.30 + ring_hash(
            selected_cell,
            selected_cell_key ^ selected_site_salt ^ 0x8ebc6af1u,
            seed,
        ) * 0.12,
    );
    let orientation = transition_seed * 6.28318530718;
    let raw_delta = -selected_center_delta;
    let radial_delta = dot(raw_delta, radial_axis);
    let tangential_delta = dot(raw_delta, tangent_axis)
        + radial_delta * candidate_radius / max(1.0 - inner_fraction, 0.0001)
            * differential_phase_gradient;
    let shear_corrected_delta = radial_axis * radial_delta + tangent_axis * tangential_delta;
    let delta = rotate_ring_point(shear_corrected_delta, -orientation);
    let selected_offset = delta / radii;
    let angle = atan2(selected_offset.y, selected_offset.x);
    let edge_irregularity = 0.055 * sin(angle * 3.0 + orientation)
        + 0.035 * sin(angle * 5.0 - orientation * 1.7);
    let offset_length = length(selected_offset);
    let shape_denominator = max(1.0 + edge_irregularity, 0.7);
    let closest_shape = offset_length / shape_denominator;

    // Differentiate the local silhouette analytically from derivatives taken
    // in the fragment's uniform flow. This avoids fwidth after the per-site
    // early returns above while retaining subpixel contour antialiasing.
    let shear_factor = candidate_radius / max(1.0 - inner_fraction, 0.0001)
        * differential_phase_gradient;
    let radial_dx = dot(point_dx, radial_axis);
    let radial_dy = dot(point_dy, radial_axis);
    let tangent_dx = dot(point_dx, tangent_axis) + radial_dx * shear_factor;
    let tangent_dy = dot(point_dy, tangent_axis) + radial_dy * shear_factor;
    let shear_dx = radial_axis * radial_dx + tangent_axis * tangent_dx;
    let shear_dy = radial_axis * radial_dy + tangent_axis * tangent_dy;
    let selected_offset_dx = rotate_ring_point(shear_dx, -orientation) / radii;
    let selected_offset_dy = rotate_ring_point(shear_dy, -orientation) / radii;
    let safe_offset_length = max(offset_length, 0.0001);
    let angle_dx = (
        selected_offset.x * selected_offset_dx.y
            - selected_offset.y * selected_offset_dx.x
    ) / (safe_offset_length * safe_offset_length);
    let angle_dy = (
        selected_offset.x * selected_offset_dy.y
            - selected_offset.y * selected_offset_dy.x
    ) / (safe_offset_length * safe_offset_length);
    let irregularity_angle_derivative = 0.165 * cos(angle * 3.0 + orientation)
        + 0.175 * cos(angle * 5.0 - orientation * 1.7);
    let shape_derivative_dx = dot(selected_offset, selected_offset_dx)
        / safe_offset_length / shape_denominator
        - offset_length * irregularity_angle_derivative * angle_dx
            / (shape_denominator * shape_denominator);
    let shape_derivative_dy = dot(selected_offset, selected_offset_dy)
        / safe_offset_length / shape_denominator
        - offset_length * irregularity_angle_derivative * angle_dy
            / (shape_denominator * shape_denominator);
    let edge_width = max(abs(shape_derivative_dx) + abs(shape_derivative_dy), 0.015);
    let coverage = 1.0 - smoothstep(1.0 - edge_width, 1.0 + edge_width, closest_shape);
    let surface_radius = min(length(selected_offset), 1.0);
    let cap_height = sqrt(max(1.0 - surface_radius * surface_radius, 0.0));
    let virtual_normal_rotated = normalize(vec3<f32>(
        selected_offset.x * 0.82,
        selected_offset.y * 0.82,
        cap_height * 1.05,
    ));
    let virtual_normal_shape = rotate_ring_point(virtual_normal_rotated.xy, orientation);
    let virtual_normal_local = rotate_ring_point(virtual_normal_shape, rotation);
    let virtual_normal = normalize(
        ring_display.basis_u.xyz * virtual_normal_local.x
            + ring_display.basis_v.xyz * virtual_normal_local.y
            + ring_display.basis_n.xyz * virtual_normal_rotated.z * normal_side,
    );
    let tint = 0.70 + ring_hash(
        selected_cell,
        selected_cell_key ^ selected_site_salt ^ 0xc13fa9a9u,
        seed,
    ) * 0.46;
    return RingParticleSample(
        coverage,
        tint,
        virtual_normal,
        coverage * alpha_scale,
        transition_seed,
    );
}

fn ring_particle_tier_spacing_scale(detail_tier: u32) -> f32 {
    if detail_tier == 0u {
        return 1.0;
    }
    if detail_tier == 1u {
        return RING_PARTICLE_TIER_SPACING_SCALE;
    }
    if detail_tier == 2u {
        return RING_PARTICLE_TIER_SPACING_SCALE * RING_PARTICLE_TIER_SPACING_SCALE;
    }
    if detail_tier == 3u {
        return RING_PARTICLE_TIER_SPACING_SCALE
            * RING_PARTICLE_TIER_SPACING_SCALE
            * RING_PARTICLE_TIER_SPACING_SCALE;
    }
    return RING_PARTICLE_TIER_SPACING_SCALE
        * RING_PARTICLE_TIER_SPACING_SCALE
        * RING_PARTICLE_TIER_SPACING_SCALE
        * RING_PARTICLE_TIER_SPACING_SCALE;
}

fn ring_particle_tier_split_start_diameters(detail_tier: u32) -> f32 {
    if detail_tier == 0u {
        return RING_PARTICLE_TIER_0_SPLIT_START_DIAMETERS;
    }
    if detail_tier == 1u {
        return RING_PARTICLE_TIER_1_SPLIT_START_DIAMETERS;
    }
    if detail_tier == 2u {
        return RING_PARTICLE_TIER_2_SPLIT_START_DIAMETERS;
    }
    return RING_PARTICLE_TIER_3_SPLIT_START_DIAMETERS;
}

fn ring_particle_tier_split_full_diameters(detail_tier: u32) -> f32 {
    if detail_tier == 0u {
        return RING_PARTICLE_TIER_0_SPLIT_FULL_DIAMETERS;
    }
    if detail_tier == 1u {
        return RING_PARTICLE_TIER_1_SPLIT_FULL_DIAMETERS;
    }
    if detail_tier == 2u {
        return RING_PARTICLE_TIER_2_SPLIT_FULL_DIAMETERS;
    }
    return RING_PARTICLE_TIER_3_SPLIT_FULL_DIAMETERS;
}

fn ring_particle_field_at_tier(
    point: vec2<f32>,
    reference_point: vec2<f32>,
    point_dx: vec2<f32>,
    point_dy: vec2<f32>,
    outer_radius: f32,
    inner_fraction: f32,
    parent_spacing: f32,
    radial_footprint: f32,
    rotation: f32,
    differential_phase_gradient: f32,
    normal_side: f32,
    wake_world_position: vec2<f32>,
    phase: f32,
    wake_detail_weight: f32,
    detail_tier: u32,
) -> RingParticleSample {
    return ring_particle_field(
        point,
        reference_point,
        point_dx,
        point_dy,
        outer_radius,
        inner_fraction,
        parent_spacing * ring_particle_tier_spacing_scale(detail_tier),
        radial_footprint,
        rotation,
        differential_phase_gradient,
        normal_side,
        wake_world_position,
        phase,
        wake_detail_weight,
        detail_tier,
    );
}

fn mix_ring_particle_samples(
    first: RingParticleSample,
    second: RingParticleSample,
    weight: f32,
) -> RingParticleSample {
    return RingParticleSample(
        mix(first.coverage, second.coverage, weight),
        mix(first.tint, second.tint, weight),
        normalize(mix(first.normal, second.normal, weight)),
        mix(first.opacity_coverage, second.opacity_coverage, weight),
        mix(first.transition_seed, second.transition_seed, weight),
    );
}

fn ring_particle_detail_field(
    point: vec2<f32>,
    reference_point: vec2<f32>,
    point_dx: vec2<f32>,
    point_dy: vec2<f32>,
    outer_radius: f32,
    inner_fraction: f32,
    parent_spacing: f32,
    radial_footprint: f32,
    rotation: f32,
    differential_phase_gradient: f32,
    normal_side: f32,
    wake_world_position: vec2<f32>,
    phase: f32,
    wake_detail_weight: f32,
    distance_in_parent_diameters: f32,
) -> RingParticleSample {
    let child_scale = ring_particle_tier_spacing_scale(1u);
    let fine_scale = ring_particle_tier_spacing_scale(2u);
    let finer_scale = ring_particle_tier_spacing_scale(3u);
    var lower_tier = 0u;
    if distance_in_parent_diameters
        < ring_particle_tier_split_start_diameters(1u) * child_scale
    {
        lower_tier = 1u;
    }
    if distance_in_parent_diameters
        < ring_particle_tier_split_start_diameters(2u) * fine_scale
    {
        lower_tier = 2u;
    }
    if distance_in_parent_diameters
        < ring_particle_tier_split_start_diameters(3u) * finer_scale
    {
        lower_tier = 3u;
    }

    let lower_scale = ring_particle_tier_spacing_scale(lower_tier);
    let nominal_split_weight = 1.0 - smoothstep(
        ring_particle_tier_split_full_diameters(lower_tier),
        ring_particle_tier_split_start_diameters(lower_tier),
        distance_in_parent_diameters / lower_scale,
    );
    let split_weight = smoothstep(
        RING_PARTICLE_BLEND_WEIGHT_START,
        RING_PARTICLE_BLEND_WEIGHT_END,
        nominal_split_weight,
    );
    if split_weight >= 0.999 {
        return ring_particle_field_at_tier(
            point,
            reference_point,
            point_dx,
            point_dy,
            outer_radius,
            inner_fraction,
            parent_spacing,
            radial_footprint,
            rotation,
            differential_phase_gradient,
            normal_side,
            wake_world_position,
            phase,
            wake_detail_weight,
            lower_tier + 1u,
        );
    }
    let lower_particles = ring_particle_field_at_tier(
        point,
        reference_point,
        point_dx,
        point_dy,
        outer_radius,
        inner_fraction,
        parent_spacing,
        radial_footprint,
        rotation,
        differential_phase_gradient,
        normal_side,
        wake_world_position,
        phase,
        wake_detail_weight,
        lower_tier,
    );
    if split_weight <= 0.001 {
        return lower_particles;
    }

    let upper_particles = ring_particle_field_at_tier(
        point,
        reference_point,
        point_dx,
        point_dy,
        outer_radius,
        inner_fraction,
        parent_spacing,
        radial_footprint,
        rotation,
        differential_phase_gradient,
        normal_side,
        wake_world_position,
        phase,
        wake_detail_weight,
        lower_tier + 1u,
    );
    return mix_ring_particle_samples(lower_particles, upper_particles, split_weight);
}

fn ring_moon_head_distance(
    particle_position: vec3<f32>,
    wake: RingMoonWakeUniform,
    extent_scale: f32,
) -> f32 {
    let relative_plane_position = particle_position - wake.center_weight.xyz;
    let motion_axis = normalize(wake.motion_axis.xy);
    let cross_axis = vec2<f32>(-motion_axis.y, motion_axis.x);
    let along_track = dot(relative_plane_position.xy, motion_axis);
    let cross_track = dot(relative_plane_position.xy, cross_axis);
    let safe_extent_scale = max(extent_scale, 1.0);
    let along_extent = select(
        wake.clearance_geometry.y,
        wake.clearance_geometry.x,
        along_track >= 0.0,
    ) * safe_extent_scale;
    let along_fraction = clamp(
        along_track / max(along_extent, RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS),
        -1.0,
        1.0,
    );
    let taper = pow(
        max(1.0 - abs(along_fraction), 0.0),
        wake.clearance_profile.x,
    );
    let trailing_shoulder = 1.0
        + wake.clearance_profile.y
            * smoothstep(0.0, 1.0, -along_fraction)
            * (1.0 - abs(along_fraction));
    let local_cross_extent = max(
        wake.clearance_geometry.z * safe_extent_scale * taper * trailing_shoulder,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let local_vertical_extent = max(
        wake.clearance_geometry.w * safe_extent_scale * taper * trailing_shoulder,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let teardrop_distance = length(vec3<f32>(
        along_fraction,
        cross_track / local_cross_extent,
        relative_plane_position.z / local_vertical_extent,
    ));
    return teardrop_distance;
}

fn ring_moon_propeller_response(
    particle_position: vec3<f32>,
    wake: RingMoonWakeUniform,
) -> f32 {
    let radial_start = wake.wing_geometry.x;
    let radial_end = wake.wing_geometry.y;
    let half_width = max(
        wake.wing_geometry.z,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let wing_length = wake.wing_geometry.w;
    let radial_span = radial_end - radial_start;
    if radial_span <= RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS
        || wing_length <= RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS
    {
        return 0.0;
    }

    let radial_axis = wake.wing_basis.xy;
    let along_track_axis = wake.wing_basis.zw;
    let relative_position = particle_position.xy - wake.center_weight.xy;
    let radial_offset = dot(relative_position, radial_axis);
    let along_track_offset = dot(relative_position, along_track_axis);
    let radial_distance = abs(radial_offset);
    let radial_progress = clamp((radial_distance - radial_start) / radial_span, 0.0, 1.0);
    let radial_fade_fraction = clamp(half_width / radial_span, 0.05, 0.5);
    let radial_gate = smoothstep(0.0, radial_fade_fraction, radial_progress)
        * (1.0 - smoothstep(1.0 - radial_fade_fraction, 1.0, radial_progress));

    // Integrate exact local circular Kepler rates over the response interval.
    // The inner branch advances while the outer branch trails the moon.
    let moon_orbit_radius = max(
        length(wake.center_weight.xy),
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let radial_direction = sign(radial_offset);
    let launch_radius = max(
        moon_orbit_radius + radial_direction * radial_start,
        moon_orbit_radius * 0.25,
    );
    let current_radius = max(
        moon_orbit_radius + radial_offset,
        moon_orbit_radius * 0.25,
    );
    let launch_rate_ratio = pow(launch_radius / moon_orbit_radius, -1.5);
    let current_rate_ratio = pow(current_radius / moon_orbit_radius, -1.5);
    let response_angle = 6.28318530718 * max(wake.wing_flow.x, 0.0);
    let centerline_y = moon_orbit_radius * response_angle
        * (current_rate_ratio - launch_rate_ratio);
    let downstream_distance = sign(centerline_y) * along_track_offset;
    let forward_gate = smoothstep(0.0, half_width * 0.25, downstream_distance);
    let recovery_start = clamp(wake.wing_flow.y, 0.0, 0.99);
    let recovery = 1.0 - smoothstep(
        recovery_start * wing_length,
        wing_length,
        downstream_distance,
    );
    let local_half_width = half_width * mix(
        wake.response_profile.x,
        1.0,
        smoothstep(0.0, wake.response_profile.y, radial_progress),
    );
    let cross_track = (along_track_offset - centerline_y) / local_half_width;
    let cross_track_distance = abs(cross_track);
    let cross_track_gate = 1.0 - smoothstep(
        max(wake.wing_flow.z - 0.5, 0.5),
        max(wake.wing_flow.z, 1.0),
        cross_track_distance,
    );
    let field_gate = radial_gate * forward_gate * recovery * cross_track_gate;
    let cross_track_falloff = exp(-0.5 * cross_track * cross_track);
    let influence = clamp(field_gate * cross_track_falloff, 0.0, 1.0);
    return influence;
}

fn ring_moon_flow_scale(wake: RingMoonWakeUniform) -> f32 {
    return max(
        max(wake.clearance_geometry.y, wake.clearance_geometry.z),
        max(
            max(wake.shape_reach.x, wake.shape_reach.y),
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        ),
    );
}

fn ring_moon_site_support_active(
    site_position: vec2<f32>,
    search_margin: f32,
    detail_weight: f32,
) -> bool {
    let selected_wake_count = min(ring_display.moon_wake_count.x, 8u);
    for (var wake_index = 0u; wake_index < selected_wake_count; wake_index += 1u) {
        let wake = ring_display.moon_wakes[wake_index];
        let wake_weight = clamp(wake.center_weight.w * detail_weight, 0.0, 1.0);
        let relative_position = site_position - wake.center_weight.xy;
        let support_radius = max(
            wake.shape_reach.w,
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        ) + search_margin;
        if wake_weight > 0.001
            && dot(relative_position, relative_position) <= support_radius * support_radius
        {
            return true;
        }
    }
    return false;
}

fn ring_moon_contact_clearance(
    local_position: vec2<f32>,
    radial_axis: vec2<f32>,
    along_track_axis: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
    flow_scale: f32,
) -> f32 {
    let relative_position = radial_axis * local_position.x
        + along_track_axis * local_position.y;
    let distance = length(relative_position);
    var radial_direction = radial_axis;
    if distance > RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS {
        radial_direction = relative_position / distance;
    }
    let equatorial_axis = max(
        wake.shape_reach.x,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let polar_axis = max(
        wake.shape_reach.y,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let spin_projection = dot(radial_direction, wake.motion_axis.zw);
    let inverse_radius_squared = 1.0 / (equatorial_axis * equatorial_axis)
        + (1.0 / (polar_axis * polar_axis) - 1.0 / (equatorial_axis * equatorial_axis))
            * spin_projection * spin_projection;
    let proxy_radius = 1.0 / sqrt(max(inverse_radius_squared, 1.0e-24));
    return min(
        proxy_radius * RING_MOON_CONTACT_CLEARANCE_FACTOR / max(flow_scale, 1.0e-12)
            * wake_weight,
        0.30 * RING_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII,
    );
}

fn ring_moon_contact_recovery_radii() -> vec2<f32> {
    return vec2<f32>(
        RING_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII,
        RING_MOON_CONTACT_ALONG_TRACK_RECOVERY_RADII,
    );
}

fn ring_moon_contact_normalized_clearance(
    local_position: vec2<f32>,
    clearance: f32,
    recovery_radii: vec2<f32>,
) -> f32 {
    var radial_direction = vec2<f32>(1.0, 0.0);
    let distance = length(local_position);
    if distance > RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS {
        radial_direction = local_position / distance;
    }
    let normalized_direction = radial_direction / recovery_radii;
    let effective_recovery_radius = 1.0 / max(length(normalized_direction), 1.0e-6);
    return min(clearance / effective_recovery_radius, 0.30);
}

fn ring_moon_contact_push_radius(radius: f32, clearance: f32) -> f32 {
    let normalized_radius = clamp(radius, 0.0, 1.0);
    let remaining = 1.0 - normalized_radius;
    return radius + clearance * remaining * remaining * remaining;
}

fn ring_moon_contact_push_radius_derivative(radius: f32, clearance: f32) -> f32 {
    let normalized_radius = clamp(radius, 0.0, 1.0);
    let remaining = 1.0 - normalized_radius;
    return 1.0 - 3.0 * clearance * remaining * remaining;
}

fn ring_moon_inverse_contact_push_radius(destination_radius: f32, clearance: f32) -> f32 {
    if destination_radius >= 1.0 {
        return destination_radius;
    }

    if destination_radius <= clearance {
        return 0.0;
    }

    let center_derivative = max(1.0 - 3.0 * clearance, 0.1);
    var source_radius = clamp(
        (destination_radius - clearance) / center_derivative,
        0.0,
        destination_radius,
    );
    for (var inverse_step = 0; inverse_step < RING_MOON_MAP_INVERSE_ITERATIONS; inverse_step += 1) {
        let residual = ring_moon_contact_push_radius(source_radius, clearance)
            - destination_radius;
        let derivative = ring_moon_contact_push_radius_derivative(source_radius, clearance);
        source_radius = clamp(source_radius - residual / max(derivative, 0.1), 0.0, 1.0);
    }
    return source_radius;
}

fn ring_moon_response_angle(wake: RingMoonWakeUniform) -> f32 {
    return 6.28318530718 * max(wake.wing_flow.x, 0.0)
        * max(wake.response_profile.z, 0.0);
}

fn ring_moon_expansion_strength(
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> f32 {
    let mean_axis_gain = 0.5 * (wake.clearance_profile.z + wake.clearance_profile.w);
    return clamp(
        ring_moon_response_angle(wake)
            * max(wake.response_profile.w, 0.0)
            * RING_MOON_FLOW_EXPANSION_STRENGTH_MULTIPLIER
            * mean_axis_gain
            * wake_weight,
        0.0,
        RING_MOON_MAX_FLOW_EXPANSION_STRENGTH,
    );
}

fn ring_moon_expansion_radius(radius: f32, strength: f32) -> f32 {
    let normalized_radius = clamp(
        radius / RING_MOON_EXPANSION_RECOVERY_RADII,
        0.0,
        1.0,
    );
    let remaining = 1.0 - normalized_radius;
    return radius + strength * radius * remaining * remaining * remaining;
}

fn ring_moon_expansion_radius_derivative(radius: f32, strength: f32) -> f32 {
    let normalized_radius = clamp(
        radius / RING_MOON_EXPANSION_RECOVERY_RADII,
        0.0,
        1.0,
    );
    let remaining = 1.0 - normalized_radius;
    return 1.0 + strength * remaining * remaining * (1.0 - 4.0 * normalized_radius);
}

fn ring_moon_shear_strength(
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> f32 {
    return clamp(
        ring_moon_response_angle(wake)
            * max(wake.response_profile.w, 0.0)
            * 1.5
            * wake_weight,
        0.0,
        RING_MOON_MAX_FLOW_SHEAR_STRENGTH,
    );
}

fn ring_moon_shear_recovery_sigma(wake: RingMoonWakeUniform) -> f32 {
    let flow_scale = ring_moon_flow_scale(wake);
    return max(
        wake.shape_reach.z / flow_scale * RING_MOON_SHEAR_SIGMA_RECOVERY_FRACTION,
        0.5,
    );
}

fn ring_moon_radial_expansion(
    local_position: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> vec2<f32> {
    let flow_scale = ring_moon_flow_scale(wake);
    let cross_extent = max(
        wake.clearance_geometry.z / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let along_extent_display = select(
        wake.clearance_geometry.y,
        wake.clearance_geometry.x,
        local_position.y >= 0.0,
    );
    let along_extent = max(
        along_extent_display / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let normalized_position = vec2<f32>(
        local_position.x / cross_extent,
        local_position.y / along_extent,
    );
    let radius = length(normalized_position);
    if radius >= RING_MOON_EXPANSION_RECOVERY_RADII {
        return local_position;
    }

    let strength = ring_moon_expansion_strength(wake, wake_weight);
    let expanded_radius = ring_moon_expansion_radius(radius, strength);
    return normalized_position * (expanded_radius / max(radius, 0.0001))
        * vec2<f32>(cross_extent, along_extent);
}

fn ring_moon_shear_displacement(
    local_position: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> f32 {
    let flow_scale = ring_moon_flow_scale(wake);
    let cross_extent = max(
        wake.clearance_geometry.z / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let normalized_radial_offset = local_position.x / cross_extent;
    let radial_profile = normalized_radial_offset
        * exp(0.5 - 0.5 * normalized_radial_offset * normalized_radial_offset);
    let shear_sigma = ring_moon_shear_recovery_sigma(wake);
    let normalized_along_track = local_position.y / shear_sigma;
    let shear_envelope = exp(-0.5 * normalized_along_track * normalized_along_track);
    let shear_strength = ring_moon_shear_strength(wake, wake_weight);
    return -shear_strength * radial_profile * shear_envelope;
}

fn ring_moon_shear_derivative(
    local_position: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> f32 {
    let flow_scale = ring_moon_flow_scale(wake);
    let cross_extent = max(
        wake.clearance_geometry.z / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    let normalized_radial_offset = local_position.x / cross_extent;
    let radial_profile = normalized_radial_offset
        * exp(0.5 - 0.5 * normalized_radial_offset * normalized_radial_offset);
    let shear_sigma = ring_moon_shear_recovery_sigma(wake);
    let normalized_along_track = local_position.y / shear_sigma;
    let shear_envelope = exp(-0.5 * normalized_along_track * normalized_along_track);
    let shear_strength = ring_moon_shear_strength(wake, wake_weight);
    return shear_strength
        * radial_profile
        * shear_envelope
        * local_position.y
        / (shear_sigma * shear_sigma);
}

fn ring_moon_apply_wake_map(
    site_position: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> vec2<f32> {
    let radial_axis = normalize(wake.wing_basis.xy);
    let along_track_axis = normalize(wake.wing_basis.zw);
    let flow_scale = ring_moon_flow_scale(wake);
    let relative_position = site_position - wake.center_weight.xy;
    var local_position = vec2<f32>(
        dot(relative_position, radial_axis),
        dot(relative_position, along_track_axis),
    ) / flow_scale;

    local_position = ring_moon_radial_expansion(local_position, wake, wake_weight);
    local_position.y += ring_moon_shear_displacement(local_position, wake, wake_weight);
    let contact_clearance = ring_moon_contact_clearance(
        local_position,
        radial_axis,
        along_track_axis,
        wake,
        wake_weight,
        flow_scale,
    );
    let contact_recovery_radii = ring_moon_contact_recovery_radii();
    let contact_coordinates = local_position / contact_recovery_radii;
    let contact_radius = length(contact_coordinates);
    let normalized_clearance = ring_moon_contact_normalized_clearance(
        local_position,
        contact_clearance,
        contact_recovery_radii,
    );
    let diverted_radius = ring_moon_contact_push_radius(contact_radius, normalized_clearance);
    if contact_radius > RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS {
        local_position *= diverted_radius / contact_radius;
    } else if contact_clearance > 0.0 {
        local_position = vec2<f32>(contact_clearance, 0.0);
    }
    return wake.center_weight.xy
        + (radial_axis * local_position.x + along_track_axis * local_position.y) * flow_scale;
}

fn ring_moon_inverse_wake_map(
    destination_position: vec2<f32>,
    wake: RingMoonWakeUniform,
    wake_weight: f32,
) -> vec2<f32> {
    let radial_axis = normalize(wake.wing_basis.xy);
    let along_track_axis = normalize(wake.wing_basis.zw);
    let flow_scale = ring_moon_flow_scale(wake);
    let relative_position = destination_position - wake.center_weight.xy;
    var local_position = vec2<f32>(
        dot(relative_position, radial_axis),
        dot(relative_position, along_track_axis),
    ) / flow_scale;
    let contact_clearance = ring_moon_contact_clearance(
        local_position,
        radial_axis,
        along_track_axis,
        wake,
        wake_weight,
        flow_scale,
    );
    let contact_recovery_radii = ring_moon_contact_recovery_radii();
    let contact_coordinates = local_position / contact_recovery_radii;
    let contact_destination_radius = length(contact_coordinates);
    let normalized_clearance = ring_moon_contact_normalized_clearance(
        local_position,
        contact_clearance,
        contact_recovery_radii,
    );
    if contact_destination_radius < 1.0 {
        let contact_source_radius = ring_moon_inverse_contact_push_radius(
            contact_destination_radius,
            normalized_clearance,
        );
        if contact_destination_radius > RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS {
            local_position *= contact_source_radius / contact_destination_radius;
        } else {
            local_position = vec2<f32>(0.0);
        }
    }
    let destination_along_track = local_position.y;
    let cross_extent = max(
        wake.clearance_geometry.z / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );

    for (var inverse_step = 0; inverse_step < RING_MOON_MAP_INVERSE_ITERATIONS; inverse_step += 1) {
        let residual = local_position.y
            + ring_moon_shear_displacement(local_position, wake, wake_weight)
            - destination_along_track;
        let derivative = 1.0 + ring_moon_shear_derivative(
            local_position,
            wake,
            wake_weight,
        );
        local_position.y -= residual / max(derivative, 0.1);
    }

    let along_extent_display = select(
        wake.clearance_geometry.y,
        wake.clearance_geometry.x,
        local_position.y >= 0.0,
    );
    let along_extent = max(
        along_extent_display / flow_scale,
        RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
    );
    var normalized_position = vec2<f32>(
        local_position.x / cross_extent,
        local_position.y / along_extent,
    );
    let destination_radius = length(normalized_position);
    if destination_radius < RING_MOON_EXPANSION_RECOVERY_RADII {
        let strength = ring_moon_expansion_strength(wake, wake_weight);
        var source_radius = destination_radius / (1.0 + strength);
        for (
            var inverse_step = 0;
            inverse_step < RING_MOON_MAP_INVERSE_ITERATIONS;
            inverse_step += 1
        ) {
            let residual = ring_moon_expansion_radius(source_radius, strength)
                - destination_radius;
            let derivative = ring_moon_expansion_radius_derivative(source_radius, strength);
            source_radius = clamp(
                source_radius - residual / max(derivative, 0.1),
                0.0,
                RING_MOON_EXPANSION_RECOVERY_RADII,
            );
        }
        normalized_position *= source_radius / max(destination_radius, 0.0001);
    }

    local_position = normalized_position * vec2<f32>(cross_extent, along_extent);
    return wake.center_weight.xy
        + (radial_axis * local_position.x + along_track_axis * local_position.y) * flow_scale;
}

fn ring_moon_site_displacement(
    site_position: vec2<f32>,
    detail_weight: f32,
) -> vec2<f32> {
    var mapped_position = site_position;
    let selected_wake_count = min(ring_display.moon_wake_count.x, 8u);

    for (var wake_index = 0u; wake_index < selected_wake_count; wake_index += 1u) {
        let wake = ring_display.moon_wakes[wake_index];
        let wake_weight = clamp(wake.center_weight.w * detail_weight, 0.0, 1.0);
        let relative_position = mapped_position - wake.center_weight.xy;
        let support_radius = max(
            wake.shape_reach.w,
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        );
        if wake_weight > 0.001
            && dot(relative_position, relative_position) <= support_radius * support_radius
        {
            mapped_position = ring_moon_apply_wake_map(
                mapped_position,
                wake,
                wake_weight,
            );
        }
    }

    return mapped_position - site_position;
}

fn ring_moon_site_source_position(
    destination_position: vec2<f32>,
    detail_weight: f32,
) -> vec2<f32> {
    var source_position = destination_position;
    let selected_wake_count = min(ring_display.moon_wake_count.x, 8u);
    var wake_index = i32(selected_wake_count) - 1;

    loop {
        if wake_index < 0 {
            break;
        }
        let wake = ring_display.moon_wakes[u32(wake_index)];
        let wake_weight = clamp(wake.center_weight.w * detail_weight, 0.0, 1.0);
        let relative_position = source_position - wake.center_weight.xy;
        let support_radius = max(
            wake.shape_reach.w,
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        );
        if wake_weight > 0.001
            && dot(relative_position, relative_position) <= support_radius * support_radius
        {
            source_position = ring_moon_inverse_wake_map(
                source_position,
                wake,
                wake_weight,
            );
        }
        wake_index -= 1;
    }
    return source_position;
}

fn ring_moon_debug_flow_scale(site_position: vec2<f32>) -> f32 {
    var weighted_scale = 0.0;
    var active_weight = 0.0;
    let selected_wake_count = min(ring_display.moon_wake_count.x, 8u);
    for (var wake_index = 0u; wake_index < selected_wake_count; wake_index += 1u) {
        let wake = ring_display.moon_wakes[wake_index];
        let wake_weight = clamp(wake.center_weight.w, 0.0, 1.0);
        let relative_position = site_position - wake.center_weight.xy;
        let support_radius = max(
            wake.shape_reach.w,
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        );
        if wake_weight > 0.001
            && dot(relative_position, relative_position) <= support_radius * support_radius
        {
            weighted_scale += ring_moon_flow_scale(wake) * wake_weight;
            active_weight += wake_weight;
        }
    }
    return weighted_scale / max(active_weight, 0.001);
}

fn ring_moon_site_jacobian_determinant(
    site_position: vec2<f32>,
    detail_weight: f32,
    flow_scale: f32,
) -> f32 {
    let coordinate_scale = max(abs(site_position.x), abs(site_position.y));
    let representable_step = max(coordinate_scale * 0.000001, 0.000000000001);
    let step = max(flow_scale * 0.01, representable_step);
    let step_x = vec2<f32>(step, 0.0);
    let step_y = vec2<f32>(0.0, step);
    let displacement_x = (
        ring_moon_site_displacement(site_position + step_x, detail_weight)
            - ring_moon_site_displacement(site_position - step_x, detail_weight)
    ) / (2.0 * step);
    let displacement_y = (
        ring_moon_site_displacement(site_position + step_y, detail_weight)
            - ring_moon_site_displacement(site_position - step_y, detail_weight)
    ) / (2.0 * step);
    return (1.0 + displacement_x.x) * (1.0 + displacement_y.y)
        - displacement_y.x * displacement_x.y;
}

fn ring_moon_flow_debug_color(displacement: vec2<f32>, flow_scale: f32) -> vec3<f32> {
    let direction = atan2(displacement.y, displacement.x);
    let magnitude = clamp(length(displacement) / max(flow_scale, 0.000001), 0.0, 1.0);
    let brightness = 0.20 + 0.80 * sqrt(magnitude);
    let direction_color = vec3<f32>(
        0.5 + 0.5 * cos(direction),
        0.5 + 0.5 * cos(direction - 2.09439510239),
        0.5 + 0.5 * cos(direction + 2.09439510239),
    );
    return direction_color * brightness;
}

fn ring_moon_jacobian_debug_color(determinant: f32) -> vec3<f32> {
    let neutral = vec3<f32>(0.32, 0.32, 0.32);
    if determinant <= 0.0 {
        return vec3<f32>(1.0, 0.04, 0.72);
    }
    let log_determinant = log2(max(determinant, 0.000001));
    if log_determinant < 0.0 {
        return mix(
            neutral,
            vec3<f32>(1.0, 0.38, 0.025),
            clamp(-log_determinant * 0.5, 0.0, 1.0),
        );
    }
    return mix(
        neutral,
        vec3<f32>(0.025, 0.90, 1.0),
        clamp(log_determinant * 0.5, 0.0, 1.0),
    );
}

fn ring_moon_inverse_residual_debug_color(normalized_residual: f32) -> vec3<f32> {
    let transition_to_yellow = smoothstep(0.005, 0.025, normalized_residual);
    let transition_to_magenta = smoothstep(0.025, 0.10, normalized_residual);
    return mix(
        mix(
            vec3<f32>(0.05, 0.90, 0.20),
            vec3<f32>(1.0, 0.78, 0.025),
            transition_to_yellow,
        ),
        vec3<f32>(1.0, 0.025, 0.72),
        transition_to_magenta,
    );
}

fn ring_moon_site_response(
    site_position: vec2<f32>,
    detail_weight: f32,
) -> vec4<f32> {
    let applied_displacement = ring_moon_site_displacement(
        site_position,
        detail_weight,
    );
    let deformed_site_position = site_position + applied_displacement;
    let selected_wake_count = min(ring_display.moon_wake_count.x, 8u);
    var shoulder_density_gain = 0.0;
    var wing_density_gain = 0.0;
    var maximum_site_density = 1.0;

    for (var wake_index = 0u; wake_index < selected_wake_count; wake_index += 1u) {
        let wake = ring_display.moon_wakes[wake_index];
        let wake_weight = clamp(wake.center_weight.w * detail_weight, 0.0, 1.0);
        let relative_position = deformed_site_position - wake.center_weight.xy;
        let support_radius = max(
            wake.shape_reach.w,
            RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS,
        );
        if wake_weight > 0.001
            && dot(relative_position, relative_position) <= support_radius * support_radius
        {
            let particle_position = vec3<f32>(deformed_site_position, 0.0);
            let head_distance = ring_moon_head_distance(particle_position, wake, 1.0);
            let core_distance = ring_moon_head_distance(
                particle_position,
                wake,
                RING_MOON_DENSITY_ENVELOPE_RADII,
            );
            let core_addition_recovery = smoothstep(
                wake.site_profile.w,
                max(
                    RING_MOON_CORE_SITE_ADDITION_RECOVERY_END,
                    wake.site_profile.w + 0.01,
                ),
                core_distance,
            );

            let shoulder_width = max(wake.site_profile.y, 0.01);
            let shoulder_offset = (head_distance - 1.0) / shoulder_width;
            let outside_head = smoothstep(0.98, 1.05, head_distance);
            let shoulder_profile = exp(-0.5 * shoulder_offset * shoulder_offset)
                * outside_head
                * (1.0 - smoothstep(
                    1.0,
                    RING_MOON_DENSITY_ENVELOPE_RADII,
                    head_distance,
                ));
            shoulder_density_gain += shoulder_profile
                * wake.site_profile.x
                * core_addition_recovery
                * wake_weight;
            wing_density_gain += ring_moon_propeller_response(particle_position, wake)
                * wake.wing_flow.w
                * core_addition_recovery
                * wake_weight;
            maximum_site_density = max(maximum_site_density, wake.site_profile.z);
        }
    }

    return vec4<f32>(
        applied_displacement,
        1.0,
        clamp(1.0 + shoulder_density_gain + wing_density_gain, 1.0, maximum_site_density),
    );
}
fn phase_offset_sample(sample_index: u32) -> f32 {
    let packed = ring_display.phase_offsets[sample_index / 4u];
    let lane = sample_index % 4u;
    return select(
        select(packed.x, packed.y, lane == 1u),
        select(packed.z, packed.w, lane == 3u),
        lane >= 2u,
    );
}

fn phase_offset_at(radial_fraction: f32) -> f32 {
    let table_position = clamp(radial_fraction, 0.0, 1.0) * 1023.0;
    let first_index = u32(floor(table_position));
    let second_index = min(first_index + 1u, 1023u);
    let first_offset = phase_offset_sample(first_index);
    let second_offset = phase_offset_sample(second_index);
    return mix(first_offset, second_offset, fract(table_position));
}

fn ring_wake_patch_height(patch: RingMoonWakePatchUniform, coordinate: vec2<f32>) -> f32 {
    let activity = patch.center_activity.z;
    if activity <= RING_WAKE_PATCH_MINIMUM_ACTIVITY {
        return 0.0;
    }
    let approach = max(patch.extent_height.x, 0.000001);
    let downstream = max(patch.extent_height.y, 0.000001);
    let along = select(coordinate.x * approach, coordinate.x * downstream, coordinate.x >= 0.0);
    let approach_fade = smoothstep(
        -approach,
        -RING_WAKE_PATCH_APPROACH_FADE_END_FRACTION * approach,
        along,
    );
    let downstream_fade = 1.0 - smoothstep(
        RING_WAKE_PATCH_DOWNSTREAM_FADE_START_FRACTION * downstream,
        downstream,
        along,
    );
    let cross_fade = 1.0 - smoothstep(
        RING_WAKE_PATCH_CROSS_TRACK_FADE_START_FRACTION,
        1.0,
        abs(coordinate.y),
    );
    let total_length = approach + downstream;
    let approach_fraction = clamp(patch.profile.z, 0.01, 0.99);
    let wave_progress = select(
        (along / approach + 1.0) * approach_fraction,
        approach_fraction + along / total_length * (1.0 - approach_fraction),
        along >= 0.0,
    );
    let wave_phase = wave_progress * patch.profile.x * 6.28318530718 + patch.profile.y;
    let tail_progress = max(along / downstream, 0.0);
    let tail_decay = exp(
        -pow(tail_progress, max(patch.profile.w, 0.25)) * RING_WAKE_PATCH_TAIL_DECAY_GAIN,
    );
    return patch.extent_height.w
        * activity
        * patch.center_activity.w
        * approach_fade
        * downstream_fade
        * cross_fade
        * tail_decay
        * sin(wave_phase);
}

fn ring_wake_patch_masks_position(ring_position: vec2<f32>) -> bool {
    let patch_count = min(ring_display.moon_wake_patch_count.x, 16u);
    let outer_radius_display = ring_display.closeup_camera.w
        * ring_display.lighting.profile.y;
    let position_display = ring_position * outer_radius_display;
    for (var patch_index = 0u; patch_index < patch_count; patch_index += 1u) {
        let patch = ring_display.moon_wake_patches[patch_index];
        if patch.center_activity.z > RING_WAKE_PATCH_MINIMUM_ACTIVITY {
            let offset = position_display - patch.center_activity.xy;
            let along = dot(offset, patch.basis.xy);
            let cross_track = dot(offset, patch.basis.zw);
            let inside = along >= -patch.extent_height.x * 1.02
                && along <= patch.extent_height.y * 1.02
                && abs(cross_track) <= patch.extent_height.z * 1.02;
            if inside {
                return true;
            }
        }
    }
    return false;
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);

    var patch_slot = 0u;
    @if(VERTEX_UVS_B) {
        patch_slot = min(u32(vertex.uv_b.x), 15u);
        let patch = ring_display.moon_wake_patches[patch_slot];
        let coordinate = vertex.position.xy;
        let approach = max(patch.extent_height.x, 0.000001);
        let downstream = max(patch.extent_height.y, 0.000001);
        let along = select(coordinate.x * approach, coordinate.x * downstream, coordinate.x >= 0.0);
        let cross_track = coordinate.y * patch.extent_height.z;
        let ring_position = patch.center_activity.xy
            + patch.basis.xy * along
            + patch.basis.zw * cross_track;
        let outer_radius_display = max(
            ring_display.closeup_camera.w * ring_display.lighting.profile.y,
            0.000001,
        );
        let height = ring_wake_patch_height(patch, coordinate);
        let difference = max(min(min(approach, downstream), patch.extent_height.z) * 0.002, 0.000001);
        let along_scale = select(approach, downstream, coordinate.x >= 0.0);
        let along_step = difference / max(along_scale, 0.000001);
        let cross_step = difference / max(patch.extent_height.z, 0.000001);
        let along_slope = (
            ring_wake_patch_height(patch, coordinate + vec2<f32>(along_step, 0.0))
                - ring_wake_patch_height(patch, coordinate - vec2<f32>(along_step, 0.0))
        ) / (2.0 * difference);
        let cross_slope = (
            ring_wake_patch_height(patch, coordinate + vec2<f32>(0.0, cross_step))
                - ring_wake_patch_height(patch, coordinate - vec2<f32>(0.0, cross_step))
        ) / (2.0 * difference);
        let local_gradient = -patch.basis.xy * along_slope - patch.basis.zw * cross_slope;
        vertex.position = vec3<f32>(ring_position / outer_radius_display, height / outer_radius_display);
        vertex.normal = normalize(vec3<f32>(local_gradient, 1.0));
    } @else {
        // The shared mesh is a flat annulus with a normalized inner radius of 0.5.
        let mesh_radius = length(vertex.position.xy);
        let radial_fraction = clamp((mesh_radius - 0.5) * 2.0, 0.0, 1.0);
        let mapped_radius = mix(ring_display.profile.x, 1.0, radial_fraction);
        vertex.position = vec3<f32>(normalize(vertex.position.xy) * mapped_radius, 0.0);
        vertex.normal = vec3<f32>(0.0, 0.0, 1.0);
    }

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );

    // At moon scale the camera and a nearby vertex can be almost coincident.
    // Subtract in the ring plane before rotating that small offset into view.
    let outer_radius_display = ring_display.closeup_camera.w
        * ring_display.lighting.profile.y;
    let plane_offset = fma(
        vertex.position.xy,
        vec2<f32>(outer_radius_display),
        -ring_display.closeup_camera.xy,
    );
    let camera_relative_world = ring_display.basis_u.xyz * plane_offset.x
        + ring_display.basis_v.xyz * plane_offset.y
        + ring_display.basis_n.xyz * (
            vertex.position.z * outer_radius_display - ring_display.closeup_camera.z
        );
    let camera_relative_view = direction_world_to_view(camera_relative_world);
    out.position = position_view_to_clip(camera_relative_view);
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
    // Every ring fragment uses the actual post-remap ring-plane position.
    out.uv = vertex.position.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(f32(patch_slot), 0.0);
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
    let radial_fraction = clamp(
        (length(ring_position) - ring_display.profile.x)
            / max(1.0 - ring_display.profile.x, 0.0001),
        0.0,
        1.0,
    );
    let radial_footprint = max(fwidth(radial_fraction), 0.00001);
    let inner_coverage = smoothstep(0.0, radial_footprint, radial_fraction);
    let outer_coverage = 1.0 - smoothstep(1.0 - radial_footprint, 1.0, radial_fraction);
    var edge_coverage = inner_coverage * outer_coverage;
    var apply_wake_patch_mask = true;
    @if(VERTEX_UVS_B) {
        apply_wake_patch_mask = false;
    }
    if apply_wake_patch_mask {
        if ring_display.moon_wake_patch_count.x > 0u
            && ring_wake_patch_masks_position(ring_position)
        {
            edge_coverage = 0.0;
        }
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

    let phase_offset = phase_offset_at(radial_fraction);
    let differential_motion_weight = clamp(
        min(ring_display.motion.x, ring_display.motion.y),
        0.0,
        1.0,
    );
    let gradient_lower = max(radial_fraction - 0.001, 0.0);
    let gradient_upper = min(radial_fraction + 0.001, 1.0);
    let differential_phase_gradient = (
        phase_offset_at(gradient_upper) - phase_offset_at(gradient_lower)
    ) / max(gradient_upper - gradient_lower, 0.0001) * differential_motion_weight;
    // Keep rigid orbital rotation at the geometric-mean radius while filtering
    // differential shear as its radial phase becomes unresolved.
    let phase = ring_display.motion.z + phase_offset * differential_motion_weight;
    let radial_width_fraction = max(1.0 - ring_display.profile.x, 0.0001);
    let static_angular_distance_in_widths =
        static_angle * length(ring_position) / radial_width_fraction;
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

    // Radial ringlets and gaps stay fixed in the profile while close particles
    // move through them. The smooth annulus shading remains static in this step.
    let optical_depth = max(0.0, ring_display.profile.y * band_density * gap_density);
    let plane_side = select(-1.0, 1.0, is_front);
    var plane_normal = normalize(ring_display.basis_n.xyz) * plane_side;
    @if(VERTEX_UVS_B) {
        plane_normal = normalize(in.world_normal) * plane_side;
    }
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

    let ring_radius_fraction = mix(ring_display.profile.x, 1.0, radial_fraction);
    let ring_local_position = normalize(ring_position) * ring_radius_fraction;
    let host_radius_display = max(ring_display.closeup_camera.w, 0.0001);
    let outer_radius_display = host_radius_display * ring_display.lighting.profile.y;
    let grain_scale = max(ring_display.detail.x, 0.0001);
    let parent_spacing = outer_radius_display * radial_width_fraction * grain_scale;
    let particle_size_display = parent_spacing * ring_display.closeup_particle.x;
    // One geometric distance controls the local handoff. This keeps particle
    // eligibility consistent as the camera pans or tilts over the flat ring.
    let surface_offset_display = vec3<f32>(
        ring_local_position * outer_radius_display - ring_display.closeup_camera.xy,
        -ring_display.closeup_camera.z,
    );
    let surface_distance_display = length(surface_offset_display);
    let distance_in_host_radii = surface_distance_display / host_radius_display;
    let local_proximity = 1.0 - smoothstep(
        RING_CLOSE_DETAIL_START_HOST_RADII,
        RING_CLOSE_DETAIL_END_HOST_RADII,
        distance_in_host_radii,
    );
    // The same Euclidean distance in parent-grain diameters determines the
    // local detail tier; screen angle and viewport scale cannot change it.
    let distance_in_parent_diameters = surface_distance_display
        / max(particle_size_display, 0.0001);
    let impostor_handoff = local_proximity;
    let particle_position_display = vec3<f32>(
        ring_local_position * outer_radius_display,
        0.0,
    );
    var wake_detail_weight = 0.0;
    if impostor_handoff > 0.001
        && ring_display.moon_wake_count.x > 0u
        && ring_moon_site_support_active(
            particle_position_display.xy,
            parent_spacing * 4.5,
            impostor_handoff,
        )
    {
        wake_detail_weight = impostor_handoff;
    }
    let advected_particle_position = rotate_ring_point(
        particle_position_display.xy / outer_radius_display,
        -phase,
    ) * outer_radius_display;
    let reference_advected_particle_position = rotate_ring_point(ring_position, -phase)
        * outer_radius_display;
    let rotation = ring_hash(vec2<i32>(71, 19), 0x6a09e667u, ring_display.seed.xy)
        * 6.28318530718;
    let particle_point = rotate_ring_point(advected_particle_position, rotation);
    let reference_particle_point = rotate_ring_point(
        reference_advected_particle_position,
        rotation,
    );
    let particle_point_dx = dpdx(particle_point);
    let particle_point_dy = dpdy(particle_point);
    // Keep more annulus contribution while seeded particles progressively
    // appear, so the two representations overlap through a broader visual blend.
    let remaining_annulus = 1.0 - impostor_handoff;
    let annulus_weight = remaining_annulus;
    let particle_progress = impostor_handoff;
    let broad_relief_coordinate = radial_fraction * (6.0 + f32(ring_display.seed.x % 4u));
    let relief_phase = broad_relief_coordinate * 6.28318530718 + seed_offset;
    let relief_footprint = fwidth(relief_phase);
    let relief_filter = 1.0 - smoothstep(0.8, 1.8, relief_footprint);
    let radial_relief_slope = (
        0.026 * cos(relief_phase) + 0.015 * cos(relief_phase * 1.7 + seed_offset)
    ) * relief_filter;
    var particle_coverage = 0.0;
    var particle_opacity_coverage = 0.0;
    var particle_tint = 1.0;
    var particle_normal = plane_normal;
    var particle_transition_seed = 0.5;
    if impostor_handoff > 0.001 && ring_display.closeup_particle.w < 0.5 {
        let particles = ring_particle_detail_field(
            particle_point,
            reference_particle_point,
            particle_point_dx,
            particle_point_dy,
            outer_radius_display,
            ring_display.profile.x,
            parent_spacing,
            radial_footprint,
            rotation,
            differential_phase_gradient,
            plane_side,
            particle_position_display.xy,
            phase,
            wake_detail_weight,
            distance_in_parent_diameters,
        );
        particle_coverage = clamp(
            particles.coverage,
            0.0,
            1.0,
        );
        particle_opacity_coverage = clamp(
            particles.opacity_coverage,
            0.0,
            1.0,
        );
        particle_tint = particles.tint;
        particle_normal = particles.normal;
        particle_transition_seed = particles.transition_seed;
    }
    // The shader particle field replaces the annulus locally. Its coverage and
    // the smooth disk share one handoff, so holes appear only as the smooth
    // representation fades away, and the distant annulus remains untouched.
    let particle_optical_depth = max(
        ring_display.profile.y * mix(0.72, 1.28, broad_noise),
        0.0,
    );
    let particle_continuous_alpha = (
        1.0 - exp(-particle_optical_depth / view_cosine)
    ) * edge_coverage;
    let particle_activation_start = particle_transition_seed * 0.60;
    let particle_activation = smoothstep(
        particle_activation_start,
        particle_activation_start + 0.40,
        particle_progress,
    );
    let particle_alpha =
        particle_continuous_alpha * particle_opacity_coverage * particle_activation;
    let alpha = clamp(continuous_alpha * annulus_weight + particle_alpha, 0.0, 1.0);
    let particle_mix = particle_activation * particle_coverage;
    let smooth_color = continuous_color * clump_tint;
    // Close grains use the authored bulk material directly. Carrying the
    // annulus's radial clump/streak modulation into each grain made the field
    // read as a hatch overlay instead of distinct seeded particles.
    // A small cap-facing shade preserves a rounded read even when the broad
    // ring lighting is nearly uniform. The virtual normal supplies the depth
    // cue; this adds only one dot product and a square root per fragment.
    let particle_cap_facing = clamp(dot(particle_normal, plane_normal), 0.0, 1.0);
    let particle_depth_tone = 0.92 + 0.08 * sqrt(particle_cap_facing);
    let particle_color = ring_display.color.rgb * particle_tint * particle_depth_tone;
    let lit_color = mix(smooth_color, particle_color, particle_mix) * ring_display.motion.w;

    // A very shallow, deterministic radial normal wave gives the bands soft
    // light and shade. It changes neither the annulus silhouette nor its
    // material coordinates, and fades out when the waves become subpixel.
    let radial_direction = normalize(
        ring_display.basis_u.xyz * ring_position.x
            + ring_display.basis_v.xyz * ring_position.y,
    );
    let smooth_normal = normalize(
        plane_normal + radial_direction * radial_relief_slope * plane_side,
    );
    let lit_normal = normalize(mix(smooth_normal, particle_normal, particle_mix));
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
    if ring_display.closeup_particle.w > 0.5 && wake_detail_weight > 0.001 {
        let field_position = particle_position_display.xy;
        let field_displacement = ring_moon_site_displacement(
            field_position,
            wake_detail_weight,
        );
        let flow_scale = ring_moon_debug_flow_scale(field_position);
        let normalized_displacement = length(field_displacement) / max(flow_scale, 0.000001);
        var diagnostic_color = ring_moon_flow_debug_color(field_displacement, flow_scale);
        var diagnostic_response = smoothstep(0.002, 0.025, normalized_displacement);
        if ring_display.closeup_particle.w > 1.5
            && ring_display.closeup_particle.w < 2.5
        {
            let determinant = ring_moon_site_jacobian_determinant(
                field_position,
                wake_detail_weight,
                flow_scale,
            );
            diagnostic_color = ring_moon_jacobian_debug_color(determinant);
            diagnostic_response = max(
                smoothstep(0.002, 0.025, normalized_displacement),
                smoothstep(0.08, 0.75, abs(determinant - 1.0)),
            );
        } else if ring_display.closeup_particle.w > 2.5 {
            let source_position = ring_moon_site_source_position(
                field_position,
                wake_detail_weight,
            );
            let inverse_displacement = ring_moon_site_displacement(
                source_position,
                wake_detail_weight,
            );
            let residual_scale = max(
                flow_scale,
                max(
                    max(abs(field_position.x), abs(field_position.y)) * 0.000001,
                    0.000000000001,
                ),
            );
            let normalized_source_displacement = length(inverse_displacement)
                / residual_scale;
            let reconstructed_destination = source_position + inverse_displacement;
            let normalized_residual = length(
                reconstructed_destination - field_position,
            ) / residual_scale;
            diagnostic_color = ring_moon_inverse_residual_debug_color(normalized_residual);
            diagnostic_response = max(
                smoothstep(0.002, 0.025, normalized_source_displacement),
                smoothstep(0.002, 0.025, normalized_residual),
            );
        }
        let overlay_alpha = 0.92 * diagnostic_response;
        out.color = vec4<f32>(
            mix(out.color.rgb, diagnostic_color, overlay_alpha),
            mix(out.color.a, max(out.color.a, 0.92), diagnostic_response),
        );
    }
    return out;
}
