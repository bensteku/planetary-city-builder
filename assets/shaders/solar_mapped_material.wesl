import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};
import package::shaders::ring_profile::{
    ring_gap_density,
    ring_gap_transmission,
    ring_host_shadow_visibility,
    ring_interval_coverage,
    ring_radial_profile,
    ring_shadow_filter_footprint,
    ring_two_sided_face_illumination,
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

struct ParentShadowUniform {
    host_position_radius: vec4<f32>,
    star_offsets: array<vec4<f32>, 3>,
    star_weights: vec4<f32>,
}

struct SolarMappedLighting {
    position_transform: vec4<f32>,
    surface: vec4<f32>,
    noise_offset: vec4<f32>,
    illumination: vec4<f32>,
    accent_color: vec4<f32>,
    storm_colors: array<vec4<f32>, 8>,
    storm_profiles: array<vec4<f32>, 8>,
    storm_flow_profiles: array<vec4<f32>, 8>,
    storm_edge_offsets: array<vec4<f32>, 8>,
    storm_material_seeds: array<vec4<f32>, 8>,
    storm_runtime_centers: array<vec4<f32>, 8>,
    storm_runtime_winds: array<vec4<f32>, 8>,
    storm_runtime_phases: array<vec4<f32>, 8>,
    band_palette: array<vec4<f32>, 10>,
    band_traits: array<vec4<f32>, 10>,
    jet_speed_profiles: array<vec4<f32>, 10>,
    relief: vec4<f32>,
    gas: vec4<f32>,
    gas_style: vec4<f32>,
    gas_flow: vec4<f32>,
    gas_motion: vec4<f32>,
    lod: vec4<f32>,
    features: array<vec4<f32>, 32>,
    ring_lighting: RingLightingUniform,
    parent_shadow: ParentShadowUniform,
}

struct DisplacedSurfacePoint {
    position: vec3<f32>,
    normal: vec3<f32>,
}

struct GasStormSample {
    q: vec2<f32>,
    center: vec3<f32>,
    east: vec3<f32>,
    north: vec3<f32>,
    east_radius: f32,
    north_radius: f32,
    radius: f32,
    edge_radius: f32,
    signed_distance: f32,
    coverage: f32,
    valid: bool,
}

struct GasBackgroundSample {
    direction: vec3<f32>,
    wake_strength: f32,
}

struct GasJetSelection {
    lower_lane_index: u32,
    upper_lane_index: u32,
    lane_weight: f32,
    cap_weight: f32,
}

struct GasSurfaceFootprints {
    direction: f32,
    longitude: f32,
    latitude: f32,
}

const RINGSHINE_AZIMUTH_SAMPLES: u32 = 16u;
const RINGSHINE_RADIAL_SAMPLES: u32 = 3u;
const RINGSHINE_PI: f32 = 3.14159265359;
const RINGSHINE_DIFFUSE_SCATTER_GAIN: f32 = 0.65;
// The flat annulus cannot resolve particle facets or a finite vertical layer.
// These bounded floors approximate the broad two-sided scatter of unresolved
// ice and dust without adding geometric thickness to the system-view disk.
const RINGSHINE_PARTICLE_SCATTER_FLOOR: f32 = 0.12;

fn evaluate_parent_shadow_visibility(surface_position: vec3<f32>) -> f32 {
    let shadow = solar_mapped_lighting.parent_shadow;
    let host_radius = shadow.host_position_radius.w;
    if host_radius <= 0.0001 {
        return 1.0;
    }
    let surface_host_radii = (surface_position - shadow.host_position_radius.xyz) / host_radius;
    var visibility = 0.0;
    var total_weight = 0.0;
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let weight = shadow.star_weights[source_index];
        if weight > 0.0 {
            visibility += weight * ring_host_shadow_visibility(
                surface_host_radii,
                shadow.star_offsets[source_index],
            );
            total_weight += weight;
        }
    }
    return select(1.0, visibility / max(total_weight, 0.0001), total_weight > 0.0);
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> solar_mapped_lighting: SolarMappedLighting;

fn evaluate_ring_ringshine(
    surface_offset_host_radii: vec3<f32>,
    surface_normal: vec3<f32>,
) -> vec3<f32> {
    let ring = solar_mapped_lighting.ring_lighting;
    if ring.profile.y <= ring.profile.x || ring.profile.z <= 0.0 || ring.profile.w <= 0.0 {
        return vec3<f32>(0.0);
    }

    let plane_normal = normalize(ring.plane_normal.xyz);
    let surface_projection = surface_offset_host_radii
        - plane_normal * dot(surface_offset_host_radii, plane_normal);
    let reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    var basis_u = normalize(cross(plane_normal, reference_axis));
    if abs(dot(plane_normal, reference_axis)) > 0.9 {
        basis_u = normalize(cross(plane_normal, vec3<f32>(1.0, 0.0, 0.0)));
    }
    if dot(surface_projection, surface_projection) > 0.000001 {
        basis_u = normalize(surface_projection);
    }
    let basis_v = normalize(cross(plane_normal, basis_u));
    let surface_normalized = normalize(surface_normal);
    let ring_width = ring.profile.y - ring.profile.x;
    let radial_step = ring_width / f32(RINGSHINE_RADIAL_SAMPLES);
    let azimuth_step = 6.28318530718 / f32(RINGSHINE_AZIMUTH_SAMPLES);
    let radial_inner_fraction = ring.profile.x / ring.profile.y;
    var ringshine = vec3<f32>(0.0);
    var unresolved_ringshine = vec3<f32>(0.0);

    // The annulus has no geometric thickness, so a strict flat-surface
    // integral has no energy at the equatorial horizon. Approximate the broad
    // particle-scattering lobe using the overlap between the visible surface
    // azimuth and starward ring azimuth. It peaks near the terminator and fades
    // smoothly toward the anti-stellar point.
    let surface_direction = normalize(surface_offset_host_radii);
    let equatorial_visibility = pow(
        clamp(1.0 - abs(dot(surface_direction, plane_normal)), 0.0, 1.0),
        1.6,
    );
    var surface_ring_direction = vec3<f32>(0.0);
    let surface_projection_length_squared = dot(surface_projection, surface_projection);
    if surface_projection_length_squared > 0.000001 {
        surface_ring_direction = surface_projection * inverseSqrt(surface_projection_length_squared);
    }
    let diffuse_ring_radius = 0.5 * (ring.profile.x + ring.profile.y);
    let optical_depth_response = 1.0 - exp(-ring.profile.z);
    if surface_projection_length_squared > 0.000001 {
        for (var source_index = 0u; source_index < 3u; source_index += 1u) {
            let star_weight = ring.star_weights[source_index];
            if star_weight > 0.0 {
                let source = ring.star_offsets[source_index];
                let to_star = source.xyz - surface_offset_host_radii;
                let star_distance = length(to_star);
                if star_distance > 0.0001 {
                    let star_direction = to_star / star_distance;
                    let surface_sun_cosine = dot(surface_normalized, star_direction);
                    let night_side = 1.0 - smoothstep(-0.02, 0.12, surface_sun_cosine);
                    let star_ring_projection = star_direction
                        - plane_normal * dot(star_direction, plane_normal);
                    let star_ring_length_squared = dot(star_ring_projection, star_ring_projection);
                    if star_ring_length_squared > 0.000001 {
                        let star_ring_direction = star_ring_projection * inverseSqrt(star_ring_length_squared);
                        let azimuth_cosine = dot(surface_ring_direction, star_ring_direction);
                        let illuminated_visible_arc = pow(
                            clamp(0.5 + 0.5 * azimuth_cosine, 0.0, 1.0),
                            2.5,
                        );
                        var sector_direction = star_ring_direction;
                        let sector_bisector = surface_ring_direction + star_ring_direction;
                        let sector_bisector_length_squared = dot(sector_bisector, sector_bisector);
                        if sector_bisector_length_squared > 0.000001 {
                            sector_direction = sector_bisector * inverseSqrt(sector_bisector_length_squared);
                        }
                        let sector_shadow = ring_host_shadow_visibility(
                            sector_direction * diffuse_ring_radius,
                            source,
                        );
                        let stellar_plane_illumination = abs(dot(plane_normal, star_direction));
                        unresolved_ringshine += ring.color.rgb
                            * ring.profile.w
                            * star_weight
                            * optical_depth_response
                            * equatorial_visibility
                            * stellar_plane_illumination
                            * night_side
                            * illuminated_visible_arc
                            * sector_shadow
                            * RINGSHINE_DIFFUSE_SCATTER_GAIN;
                    }
                }
            }
        }
    }

    // A small fixed quadrature samples both radial extent and ring azimuth.
    // Each sample accounts for the visible ring face, local surface horizon,
    // stellar illumination, and the host planet's shadow across the ring.
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let star_weight = ring.star_weights[source_index];
        if star_weight > 0.0 {
            let source = ring.star_offsets[source_index];
            let to_star_from_surface = source.xyz - surface_offset_host_radii;
            let surface_star_distance = length(to_star_from_surface);
            if surface_star_distance > 0.0001 {
                let surface_star_direction = to_star_from_surface / surface_star_distance;
                let surface_sun_cosine = dot(surface_normalized, surface_star_direction);
                let night_side = 1.0 - smoothstep(-0.18, 0.12, surface_sun_cosine);
                // Reflected ring light falls off across the unlit hemisphere:
                // the near-terminator surface sees more illuminated ring arc
                // than the anti-stellar point on the far side.
                let terminator_falloff = pow(
                    clamp(1.0 + surface_sun_cosine, 0.0, 1.0),
                    1.25,
                );

                for (var radial_index = 0u; radial_index < RINGSHINE_RADIAL_SAMPLES; radial_index += 1u) {
                    let radial_start = ring.profile.x + f32(radial_index) * radial_step;
                    let radial_end = radial_start + radial_step;
                    let ring_radius = 0.5 * (radial_start + radial_end);
                    let radial_fraction = (ring_radius - ring.profile.x) / ring_width;
                    let radial_profile = ring_radial_profile(
                        radial_fraction,
                        radial_inner_fraction,
                        ring.seed.xy,
                    );
                    let gap_density = ring_gap_density(
                        radial_fraction,
                        0.0001,
                        ring.gaps,
                    );
                    let optical_depth = max(
                        ring.profile.z * radial_profile.x * gap_density,
                        0.0,
                    );
                    let annular_sample_area = 0.5
                        * (radial_end * radial_end - radial_start * radial_start)
                        * azimuth_step;

                    for (var sector_index = 0u; sector_index < RINGSHINE_AZIMUTH_SAMPLES; sector_index += 1u) {
                        // Anchor one sample to the surface point's radial direction.
                        // This avoids missing the narrow, nearby arc that dominates
                        // the local view factor on the planet's equatorial regions.
                        let angle = f32(sector_index) * azimuth_step;
                        let ring_direction = basis_u * cos(angle) + basis_v * sin(angle);
                        let ring_point = ring_direction * ring_radius;
                        let to_surface = surface_offset_host_radii - ring_point;
                        let distance_squared = max(dot(to_surface, to_surface), 0.0001);
                        let to_surface_direction = to_surface * inverseSqrt(distance_squared);
                        let surface_to_ring_direction = -to_surface_direction;
                        let surface_incidence = max(
                            dot(surface_normalized, surface_to_ring_direction),
                            0.0,
                        );

                        let surface_side = select(
                            -1.0,
                            1.0,
                            dot(to_surface, plane_normal) >= 0.0,
                        );
                        let ring_face_normal = plane_normal * surface_side;
                        let ring_exit_cosine = max(
                            dot(ring_face_normal, to_surface_direction),
                            0.0,
                        );
                        let to_star_from_ring = source.xyz - ring_point;
                        let star_distance = length(to_star_from_ring);
                        if surface_incidence > 0.0 && star_distance > 0.0001 {
                            let star_direction = to_star_from_ring / star_distance;
                            let stellar_plane_cosine = dot(plane_normal, star_direction);
                            let path_cosine = max(abs(stellar_plane_cosine), 0.075);
                            let ring_transmission = exp(-optical_depth / path_cosine);
                            let ring_scattering = 1.0 - ring_transmission;
                            let face_stellar_cosine = dot(ring_face_normal, star_direction);
                            let face_illumination = ring_two_sided_face_illumination(
                                face_stellar_cosine,
                                ring_transmission,
                                RINGSHINE_PARTICLE_SCATTER_FLOOR,
                            );
                            let host_shadow = ring_host_shadow_visibility(ring_point, source);
                            let particle_scatter_lobe = max(
                                ring_exit_cosine,
                                RINGSHINE_PARTICLE_SCATTER_FLOOR,
                            );
                            let geometric_weight = annular_sample_area
                                * surface_incidence
                                * particle_scatter_lobe
                                / (distance_squared * RINGSHINE_PI);
                            ringshine += ring.color.rgb
                                * ring.profile.w
                                * star_weight
                                * night_side
                                * terminator_falloff
                                * host_shadow
                                * face_illumination
                                * ring_scattering
                                * geometric_weight;
                        }
                    }
                }
            }
        }
    }

    return ringshine + unresolved_ringshine;
}

fn evaluate_ring_lighting(
    surface_offset_host_radii: vec3<f32>,
    surface_normal: vec3<f32>,
) -> vec4<f32> {
    let ring = solar_mapped_lighting.ring_lighting;
    if ring.profile.y <= ring.profile.x || ring.profile.z <= 0.0 {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }

    let plane_normal = normalize(ring.plane_normal.xyz);
    let ring_width_host_radii = max(ring.profile.y - ring.profile.x, 0.0001);
    var visibility = 0.0;
    var total_weight = 0.0;
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let weight = ring.star_weights[source_index];
        if weight > 0.0 {
            let source = ring.star_offsets[source_index];
            let to_star = source.xyz - surface_offset_host_radii;
            let star_distance = length(to_star);
            let light_direction = to_star / max(star_distance, 0.0001);
            let plane_incidence = dot(light_direction, plane_normal);
            var transmission = 1.0;

            if abs(plane_incidence) > 0.0001 {
                let ring_intersection_t = -dot(surface_offset_host_radii, plane_normal)
                    / plane_incidence;
                if ring_intersection_t > 0.0 && ring_intersection_t < star_distance {
                    let intersection = surface_offset_host_radii
                        + light_direction * ring_intersection_t;
                    let projected_intersection = intersection
                        - plane_normal * dot(intersection, plane_normal);
                    let ring_radius = length(projected_intersection);
                    let radial_fraction = (
                        ring_radius - ring.profile.x
                    ) / ring_width_host_radii;
                    let angular_softness = tan(source.w) * ring_intersection_t
                        / ring_width_host_radii;
                    let screen_footprint = max(fwidth(radial_fraction), 0.0001);
                    let filtered_screen_footprint = ring_shadow_filter_footprint(
                        screen_footprint,
                        ring.gaps,
                    );
                    let radial_footprint = max(filtered_screen_footprint, angular_softness);
                    let annulus_coverage = ring_interval_coverage(
                        radial_fraction,
                        radial_footprint,
                        0.0,
                        1.0,
                    );
                    let radial_profile = ring_radial_profile(
                        radial_fraction,
                        ring.profile.x / ring.profile.y,
                        ring.seed.xy,
                    );
                    let optical_depth = ring.profile.z * radial_profile.x;
                    let annulus_transmission = ring_gap_transmission(
                        radial_fraction,
                        radial_footprint,
                        optical_depth,
                        plane_incidence,
                        ring.gaps,
                    );
                    transmission = mix(1.0, annulus_transmission, annulus_coverage);
                }
            }

            visibility += weight * transmission;
            total_weight += weight;
        }
    }

    visibility = select(1.0, visibility / max(total_weight, 0.0001), total_weight > 0.0);
    let ringshine = evaluate_ring_ringshine(surface_offset_host_radii, surface_normal);
    return vec4<f32>(visibility, ringshine);
}

fn rotate_by_quaternion(vector: vec3<f32>, quaternion: vec4<f32>) -> vec3<f32> {
    let axis = quaternion.xyz;
    return vector + 2.0 * cross(axis, cross(axis, vector) + quaternion.w * vector);
}

fn hash_lattice_bits(point: vec3<i32>) -> u32 {
    var value = bitcast<u32>(point.x) * 374761393u
        + bitcast<u32>(point.y) * 668265263u
        + bitcast<u32>(point.z) * 2246822519u;
    value = (value ^ (value >> 13u)) * 1274126177u;
    value = value ^ (value >> 16u);
    return value;
}

fn hash_lattice(point: vec3<i32>) -> f32 {
    let value = hash_lattice_bits(point);
    return f32(value & 16777215u) / 16777215.0;
}

fn gradient_dot(hash: u32, offset: vec3<f32>) -> f32 {
    // Twelve edge-aligned gradients, with four duplicated orientations, avoid
    // the axis-aligned value-noise cells that read as blocky at probe distance.
    let choice = hash & 15u;
    let u = select(offset.y, offset.x, choice < 8u);
    let v = select(
        offset.z,
        select(offset.x, offset.y, choice < 4u),
        choice == 12u || choice == 14u || choice < 4u
    );
    let u_sign = select(1.0, -1.0, (choice & 1u) != 0u);
    let v_sign = select(1.0, -1.0, (choice & 2u) != 0u);
    return u * u_sign + v * v_sign;
}

fn gradient_noise(point: vec3<f32>) -> f32 {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let c100 = vec3<i32>(1, 0, 0);
    let c010 = vec3<i32>(0, 1, 0);
    let c001 = vec3<i32>(0, 0, 1);
    let n000 = gradient_dot(hash_lattice_bits(lattice), fraction);
    let n100 = gradient_dot(hash_lattice_bits(lattice + c100), fraction - vec3<f32>(1.0, 0.0, 0.0));
    let n010 = gradient_dot(hash_lattice_bits(lattice + c010), fraction - vec3<f32>(0.0, 1.0, 0.0));
    let n110 = gradient_dot(hash_lattice_bits(lattice + c100 + c010), fraction - vec3<f32>(1.0, 1.0, 0.0));
    let n001 = gradient_dot(hash_lattice_bits(lattice + c001), fraction - vec3<f32>(0.0, 0.0, 1.0));
    let n101 = gradient_dot(hash_lattice_bits(lattice + c100 + c001), fraction - vec3<f32>(1.0, 0.0, 1.0));
    let n011 = gradient_dot(hash_lattice_bits(lattice + c010 + c001), fraction - vec3<f32>(0.0, 1.0, 1.0));
    let n111 = gradient_dot(hash_lattice_bits(lattice + c100 + c010 + c001), fraction - vec3<f32>(1.0));
    let x00 = mix(n000, n100, fade.x);
    let x10 = mix(n010, n110, fade.x);
    let x01 = mix(n001, n101, fade.x);
    let x11 = mix(n011, n111, fade.x);
    let noise = mix(mix(x00, x10, fade.y), mix(x01, x11, fade.y), fade.z);
    // Preserve the noise's smooth gradient. Clamping its extrema made broad flat
    // regions with outlined edges, which looked like contour maps at close range.
    return 0.5 + noise * 0.65;
}

fn value_noise(point: vec3<f32>) -> f32 {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    // Quintic interpolation removes the visible derivative changes at lattice
    // cell boundaries that made the old close-up detail look blocky.
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let one = vec3<i32>(1, 0, 0);
    let x00 = mix(hash_lattice(lattice), hash_lattice(lattice + one), fade.x);
    let x10 = mix(
        hash_lattice(lattice + vec3<i32>(0, 1, 0)),
        hash_lattice(lattice + vec3<i32>(1, 1, 0)),
        fade.x
    );
    let x01 = mix(
        hash_lattice(lattice + vec3<i32>(0, 0, 1)),
        hash_lattice(lattice + vec3<i32>(1, 0, 1)),
        fade.x
    );
    let x11 = mix(
        hash_lattice(lattice + vec3<i32>(0, 1, 1)),
        hash_lattice(lattice + vec3<i32>(1, 1, 1)),
        fade.x
    );
    return mix(mix(x00, x10, fade.y), mix(x01, x11, fade.y), fade.z);
}

fn value_noise_with_gradient(point: vec3<f32>) -> vec4<f32> {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let fade_derivative = 30.0 * fraction * fraction
        * (fraction - vec3<f32>(1.0)) * (fraction - vec3<f32>(1.0));
    let x_step = vec3<i32>(1, 0, 0);
    let y_step = vec3<i32>(0, 1, 0);
    let z_step = vec3<i32>(0, 0, 1);

    let c000 = hash_lattice(lattice);
    let c100 = hash_lattice(lattice + x_step);
    let c010 = hash_lattice(lattice + y_step);
    let c110 = hash_lattice(lattice + x_step + y_step);
    let c001 = hash_lattice(lattice + z_step);
    let c101 = hash_lattice(lattice + x_step + z_step);
    let c011 = hash_lattice(lattice + y_step + z_step);
    let c111 = hash_lattice(lattice + x_step + y_step + z_step);

    let x00 = mix(c000, c100, fade.x);
    let x10 = mix(c010, c110, fade.x);
    let x01 = mix(c001, c101, fade.x);
    let x11 = mix(c011, c111, fade.x);
    let dx00 = (c100 - c000) * fade_derivative.x;
    let dx10 = (c110 - c010) * fade_derivative.x;
    let dx01 = (c101 - c001) * fade_derivative.x;
    let dx11 = (c111 - c011) * fade_derivative.x;
    let value0 = mix(x00, x10, fade.y);
    let value1 = mix(x01, x11, fade.y);
    let dx0 = mix(dx00, dx10, fade.y);
    let dx1 = mix(dx01, dx11, fade.y);
    let dy0 = (x10 - x00) * fade_derivative.y;
    let dy1 = (x11 - x01) * fade_derivative.y;

    return vec4<f32>(
        mix(value0, value1, fade.z),
        mix(dx0, dx1, fade.z),
        mix(dy0, dy1, fade.z),
        (value1 - value0) * fade_derivative.z
    );
}

fn smoothstep_derivative(edge0: f32, edge1: f32, value: f32) -> f32 {
    if value <= edge0 || value >= edge1 {
        return 0.0;
    }
    let t = clamp((value - edge0) / (edge1 - edge0), 0.0, 1.0);
    return 6.0 * t * (1.0 - t) / (edge1 - edge0);
}

fn crater_height_and_radial_derivative(distance: f32, radius: f32, depth: f32) -> vec2<f32> {
    let basin_edge = radius * 0.78;
    let basin = 1.0 - smoothstep(radius * 0.18, basin_edge, distance);
    let basin_derivative = smoothstep_derivative(radius * 0.18, basin_edge, distance);

    let rim_in = smoothstep(radius * 0.76, radius * 0.91, distance);
    let rim_out = 1.0 - smoothstep(radius * 0.91, radius * 1.13, distance);
    let rim_in_derivative = smoothstep_derivative(radius * 0.76, radius * 0.91, distance);
    let rim_out_derivative = -smoothstep_derivative(radius * 0.91, radius * 1.13, distance);
    let rim = rim_in * rim_out;
    let rim_derivative = rim_in_derivative * rim_out + rim_in * rim_out_derivative;
    let rim_height = depth * 0.38;

    return vec2<f32>(
        -depth * basin + rim_height * rim,
        depth * basin_derivative + rim_height * rim_derivative
    );
}

// TEMPORARY M1 PROTOTYPE: this displaces only the render proxy. It is not authoritative
// geography or collision data; M3 terrain is expected to replace this visual relief.
fn rocky_surface_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let terrain = solar_mapped_lighting.relief;
    let broad_noise = value_noise_with_gradient(direction * 5.0 + offset);
    let detail_noise = value_noise_with_gradient(direction * 13.0 + offset * 1.73);
    var height = (broad_noise.x - 0.5) * terrain.y * terrain.x
        + (detail_noise.x - 0.5) * terrain.z * terrain.x;
    var gradient = broad_noise.yzw * (5.0 * terrain.y * terrain.x)
        + detail_noise.yzw * (13.0 * terrain.z * terrain.x);

    let crater_strength = solar_mapped_lighting.surface.z;
    for (var crater_index = 0u; crater_index < 32u; crater_index = crater_index + 1u) {
        let crater = solar_mapped_lighting.features[crater_index];
        if crater.w > 0.0 {
            let difference = direction - crater.xyz;
            let distance = sqrt(max(dot(difference, difference), 0.000001));
            if distance < crater.w * 1.13 {
                let depth = crater.w * terrain.w * crater_strength * terrain.x;
                let profile = crater_height_and_radial_derivative(distance, crater.w, depth);
                height = height + profile.x;
                gradient = gradient + difference / distance * profile.y;
            }
        }
    }

    return vec4<f32>(height, gradient);
}

fn select_gas_jet_lanes(direction: vec3<f32>) -> GasJetSelection {
    let gas = solar_mapped_lighting.gas;
    let body_direction = normalize(direction);
    let latitude = asin(clamp(body_direction.z, -1.0, 1.0));
    // Keep the seeded longitude perturbation in the lane weights, so transition
    // boundaries remain irregular without making their motion rate-dependent.
    let jet_boundary_noise = value_noise(
        body_direction * 4.2 + solar_mapped_lighting.noise_offset.xyz * 0.29
    );
    let jet_coordinate = clamp(
        latitude * gas.x / 3.1415926 + 4.0 + (jet_boundary_noise - 0.5) * 0.12,
        0.0,
        9.0
    );
    let lower_lane_index = u32(floor(jet_coordinate));
    var selection: GasJetSelection;
    selection.lower_lane_index = lower_lane_index;
    selection.upper_lane_index = min(lower_lane_index + 1u, 9u);
    selection.lane_weight = smoothstep(0.30, 0.70, fract(jet_coordinate));
    selection.cap_weight = smoothstep(0.82, 0.985, abs(body_direction.z));
    return selection;
}

fn advect_gas_direction(direction: vec3<f32>, bulk_phase: f32) -> vec3<f32> {
    let gas = solar_mapped_lighting.gas;
    let body_direction = normalize(direction);
    let latitude = asin(clamp(body_direction.z, -1.0, 1.0));
    let longitude = atan2(body_direction.y, body_direction.x);
    let advected_longitude = longitude - bulk_phase;
    let latitude_cosine = cos(latitude);
    let advected_direction = vec3<f32>(
        latitude_cosine * cos(advected_longitude),
        latitude_cosine * sin(advected_longitude),
        sin(latitude)
    );

    // A low-frequency spherical stream function creates a smooth, tangent curl
    // for this independently advected ambient layer.
    let flow_potential = value_noise_with_gradient(
        advected_direction * 2.6 + solar_mapped_lighting.noise_offset.xyz * 0.37
    );
    let flow_gradient = flow_potential.yzw * 2.6;
    let tangent_gradient = flow_gradient
        - advected_direction * dot(advected_direction, flow_gradient);
    let tangent_flow = cross(advected_direction, tangent_gradient);
    let bounded_tangent_flow = tangent_flow / max(length(tangent_flow), 1.0);
    let warp_strength = mix(0.014, 0.030, clamp(gas.y, 0.0, 1.0));
    return normalize(advected_direction + bounded_tangent_flow * warp_strength);
}

fn gas_surface_footprints(direction: vec3<f32>) -> GasSurfaceFootprints {
    let body_direction = normalize(direction);
    let latitude = asin(clamp(body_direction.z, -1.0, 1.0));
    let horizontal_length = max(length(body_direction.xy), 0.001);
    let longitude_direction = body_direction.xy / horizontal_length;
    var footprints: GasSurfaceFootprints;
    footprints.direction = max(length(dpdx(body_direction)), length(dpdy(body_direction)));
    footprints.longitude = max(
        length(dpdx(longitude_direction)),
        length(dpdy(longitude_direction))
    );
    footprints.latitude = max(abs(dpdx(latitude)), abs(dpdy(latitude)));
    return footprints;
}

fn gas_anisotropic_footprint(
    footprints: GasSurfaceFootprints,
    longitude_scale: f32,
    latitude_scale: f32
) -> f32 {
    return sqrt(
        (footprints.longitude * longitude_scale) * (footprints.longitude * longitude_scale)
            + (footprints.latitude * latitude_scale) * (footprints.latitude * latitude_scale)
    );
}

// Marble-style cloud relief has no latitudinal belt ridges. It keeps only a
// shallow, broad cloud envelope and localized storm uplift on the render proxy.
fn marbled_gas_cloud_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let gas = solar_mapped_lighting.gas;
    let relief_detail = solar_mapped_lighting.lod.z;
    let broad_noise = value_noise_with_gradient(direction * 3.2 + offset * 0.71);
    let warped_direction = normalize(direction + broad_noise.yzw * 0.12);
    let detail_noise = value_noise_with_gradient(warped_direction * 7.4 + offset * 1.63);
    let relief = gas.z * mix(0.08, 0.24, relief_detail);
    var height = ((broad_noise.x - 0.5) * 0.12 + (detail_noise.x - 0.5) * 0.055)
        * relief;
    var gradient = (broad_noise.yzw * (3.2 * 0.12)
        + detail_noise.yzw * (7.4 * 0.055)) * relief;

    return vec4<f32>(height, gradient);
}

// Gas-giant relief is a render-only, opaque cloud-top envelope. Close-up layers
// add modest relief and storm uplift; this is not a volume, collision surface,
// atmospheric simulation, or landing surface.
fn gas_cloud_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    if solar_mapped_lighting.gas_style.x > 0.5 {
        return marbled_gas_cloud_height_and_gradient(direction);
    }

    let offset = solar_mapped_lighting.noise_offset.xyz;
    let gas = solar_mapped_lighting.gas;
    let relief = gas.z;
    let relief_detail = solar_mapped_lighting.lod.z;
    // Keep the globe close to a smooth sphere while it is fully framed. The
    // increasingly visible cloud-top relief is reserved for close inspection.
    let broad_relief = relief * mix(0.12, 0.62, relief_detail);
    let broad_noise = value_noise_with_gradient(direction * 5.0 + offset);
    let detail_noise = value_noise_with_gradient(direction * 13.0 + offset * 1.73);
    let turbulence = gas.y;
    let phase = direction.z * gas.x + (broad_noise.x - 0.5) * turbulence * 8.0;
    let phase_gradient = vec3<f32>(0.0, 0.0, gas.x)
        + broad_noise.yzw * (5.0 * turbulence * 8.0);
    // The broad rendered belt colors should not become giant topographic ridges
    // at close zoom. Keep their displacement subordinate to cloud decks/storms.
    var height = (sin(phase) * 0.055
        + (broad_noise.x - 0.5) * 0.12
        + (detail_noise.x - 0.5) * 0.08) * broad_relief;
    var gradient = (cos(phase) * phase_gradient * 0.055
        + broad_noise.yzw * (5.0 * 0.12)
        + detail_noise.yzw * (13.0 * 0.08)) * broad_relief;

    if relief_detail > 0.001 {
        // A broad, warped upper deck adds coherent cloud masses. Fine texture
        // stays in the fragment shader so close-up normals do not turn into
        // noisy contour lines at the mesh's vertex spacing.
        let cloud_warp = value_noise_with_gradient(direction * 4.0 + offset * 2.17);
        let warped_direction = normalize(direction + cloud_warp.yzw * 0.10);
        let upper_deck = value_noise_with_gradient(warped_direction * 15.0 + offset * 2.93);
        let deck_strength = relief * relief_detail * (0.34 + turbulence * 0.18);
        height = height + (upper_deck.x - 0.5) * deck_strength;
        gradient = gradient + upper_deck.yzw * (15.0 * deck_strength);

    }
    return vec4<f32>(height, gradient);
}

fn surface_height_and_gradient(direction: vec3<f32>, surface_kind: f32) -> vec4<f32> {
    if surface_kind > 1.5 && surface_kind < 2.5 {
        // Relief keeps one stable cap lookup; lane color candidates are
        // fragment-only and would multiply this vertex work at close LOD.
        let gas_advection = advect_gas_direction(direction, solar_mapped_lighting.gas_flow.x);
        return gas_cloud_height_and_gradient(gas_advection);
    }
    if (surface_kind > 0.5 && surface_kind < 1.5) || surface_kind > 2.5 {
        return rocky_surface_height_and_gradient(direction);
    }
    return vec4<f32>(0.0);
}

fn displaced_surface_point(direction: vec3<f32>, surface_kind: f32) -> DisplacedSurfacePoint {
    let height_gradient = surface_height_and_gradient(direction, surface_kind);
    let tangent_gradient = height_gradient.yzw - direction * dot(direction, height_gradient.yzw);
    let normal_strength = select(1.0, 0.72, surface_kind > 1.5 && surface_kind < 2.5);
    var point: DisplacedSurfacePoint;
    point.position = direction * (1.0 + height_gradient.x);
    point.normal = normalize(direction - tangent_gradient * normal_strength);
    return point;
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    // Keep material coordinates tied to the undeformed body-local sphere.
    // Relief and mesh LOD morphing may move the render proxy, but must not rotate,
    // stretch, or reflect a generated storm field as those positions change.
    let body_local_direction = normalize(vertex.position);
    let surface_kind = solar_mapped_lighting.surface.x;
    // Minor-body meshes store bounded radial shape variation in vertex length.
    // Other sphere meshes remain unit length and follow the existing shader relief.
    let keep_mesh_radius = surface_kind > 3.5;
    // Color stores parent endpoint A; UV0 and UV1 store endpoint B. These
    // procedural spheres do not use texture coordinates, so emit zero UVs.
    let parent_a_raw = vertex.color.xyz * 2.0 - vec3<f32>(1.0);
    let parent_b_raw = vec3<f32>(
        vertex.uv * 2.0 - vec2<f32>(1.0),
        vertex.uv_b.x * 2.0 - 1.0
    );
    let parent_a = normalize(parent_a_raw);
    let parent_b = normalize(parent_b_raw);
    let parent_a_radius = select(1.0, length(parent_a_raw), keep_mesh_radius);
    let parent_b_radius = select(1.0, length(parent_b_raw), keep_mesh_radius);
    let morph = solar_mapped_lighting.lod.x;
    let fine_radius = select(1.0, length(vertex.position), keep_mesh_radius);
    if dot(parent_a_raw - parent_b_raw, parent_a_raw - parent_b_raw) < 0.00000001 {
        // Reused parent vertices already lie on the fine mesh; evaluate the
        // displaced point once instead of doing redundant edge and fine work.
        var point = displaced_surface_point(parent_a, surface_kind);
        point.position = point.position * parent_a_radius;
        vertex.position = point.position;
        vertex.normal = point.normal;
    } else if morph < 0.9999 {
        // Morph against the already displaced parent edge. This makes each
        // finer icosphere exactly coincide with its parent mesh at morph=0,
        // including shader relief, removing the visible one-step LOD pop.
        var parent_a_surface = displaced_surface_point(parent_a, surface_kind);
        parent_a_surface.position = parent_a_surface.position * parent_a_radius;
        var parent_b_surface = parent_a_surface;
        if distance(parent_a, parent_b) > 0.000001 {
            parent_b_surface = displaced_surface_point(parent_b, surface_kind);
            parent_b_surface.position = parent_b_surface.position * parent_b_radius;
        }
        let parent_position = (parent_a_surface.position + parent_b_surface.position) * 0.5;
        let parent_normal = normalize(parent_a_surface.normal + parent_b_surface.normal);

        if morph <= 0.0001 {
            vertex.position = parent_position;
            vertex.normal = parent_normal;
        } else {
            var fine_point = displaced_surface_point(body_local_direction, surface_kind);
            fine_point.position = fine_point.position * fine_radius;
            vertex.position = mix(parent_position, fine_point.position, morph);
            vertex.normal = normalize(mix(parent_normal, fine_point.normal, morph));
        }
    } else {
        var point = displaced_surface_point(body_local_direction, surface_kind);
        point.position = point.position * fine_radius;
        vertex.position = point.position;
        vertex.normal = point.normal;
    }

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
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
    // These mesh UV channels are otherwise unused by the procedural material.
    // Carry the stable body-local direction so fragment shading never derives
    // coordinates from a world normal or a deformed surface position.
    out.uv = body_local_direction.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(body_local_direction.z, 0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

fn gas_temporal_detail_visibility(coordinate_step_per_frame: f32) -> f32 {
    // Scale only the temporal contribution. Screen-space filtering remains
    // independent so genuinely subpixel detail is still removed at every setting.
    let filtered_visibility = max(
        0.65,
        1.0 - smoothstep(0.22, 0.90, abs(coordinate_step_per_frame))
    );
    let strength = clamp(solar_mapped_lighting.gas_motion.z, 0.0, 3.0);
    return clamp(1.0 - (1.0 - filtered_visibility) * strength, 0.0, 1.0);
}

fn sample_gas_storm_geometry(direction: vec3<f32>, storm_index: u32) -> GasStormSample {
    var sample: GasStormSample;
    sample.q = vec2<f32>(0.0);
    sample.center = vec3<f32>(0.0);
    sample.east = vec3<f32>(0.0);
    sample.north = vec3<f32>(0.0);
    sample.east_radius = 0.0;
    sample.north_radius = 0.0;
    sample.radius = 0.0;
    sample.edge_radius = 1.0;
    sample.signed_distance = 1.0;
    sample.coverage = 0.0;
    sample.valid = false;

    // The shared compositor passes the normalized undeformed sphere direction.
    let point = direction;
    let storm = solar_mapped_lighting.features[storm_index];
    let shape = solar_mapped_lighting.storm_profiles[storm_index];
    let runtime_center = solar_mapped_lighting.storm_runtime_centers[storm_index];
    // Seeded centers are unit vectors; runtime rotation preserves their length.
    let center = runtime_center.xyz;
    let dot_center = dot(point, center);
    if dot_center <= 0.0 {
        return sample;
    }

    let aspect_scale = max(shape.x, 0.5);
    let angular_radius = max(storm.w, 0.001);
    let east_radius = angular_radius * aspect_scale;
    let north_radius = angular_radius / aspect_scale;
    let edge_width = mix(0.05, 0.18, clamp(shape.y, 0.0, 1.0));
    let edge_amplitude_bound = shape.z * (0.035 + 0.020 + 0.012);
    let support_radius = 2.8 + edge_amplitude_bound + edge_width;
    let support_angle = min(max(east_radius, north_radius) * support_radius, 1.5707963);
    if dot_center <= cos(support_angle) {
        return sample;
    }

    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(center.z) > 0.90 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let east = normalize(cross(reference_axis, center));
    let north = cross(center, east);
    let tangent = point - dot_center * center;
    let tangent_length = length(tangent);
    let theta = atan2(tangent_length, dot_center);
    var log_scale = 1.0;
    if tangent_length > 0.00001 {
        log_scale = theta / tangent_length;
    }
    let chart_position = vec2<f32>(dot(tangent, east), dot(tangent, north)) * log_scale;
    let q = vec2<f32>(chart_position.x / east_radius, chart_position.y / north_radius);
    let radius = length(q);
    if radius > support_radius {
        return sample;
    }

    var edge_angle = 0.0;
    if radius > 0.000001 {
        edge_angle = atan2(q.y, q.x);
    }
    let edge_phase = solar_mapped_lighting.storm_runtime_phases[storm_index].z;
    let offsets = solar_mapped_lighting.storm_edge_offsets[storm_index];
    let mode_3 = 0.035 * shape.z;
    let mode_5 = 0.020 * shape.z;
    let mode_7 = 0.012 * shape.z;
    let edge_normalization = sqrt(1.0
        + (mode_3 * mode_3 + mode_5 * mode_5 + mode_7 * mode_7) * 0.5);
    let edge_radius = (1.0
        + mode_3 * cos(3.0 * edge_angle + edge_phase + offsets.x)
        + mode_5 * cos(5.0 * edge_angle - 2.0 * edge_phase + offsets.y)
        + mode_7 * cos(7.0 * edge_angle + 3.0 * edge_phase + offsets.z))
        / edge_normalization;
    let signed_distance = radius - edge_radius;

    sample.q = q;
    sample.center = center;
    sample.east = east;
    sample.north = north;
    sample.east_radius = east_radius;
    sample.north_radius = north_radius;
    sample.radius = radius;
    sample.edge_radius = edge_radius;
    sample.signed_distance = signed_distance;
    sample.coverage = 1.0 - smoothstep(-edge_width, edge_width, signed_distance);
    sample.valid = true;
    return sample;
}

fn rotate_storm_chart(point: vec2<f32>, angle: f32) -> vec2<f32> {
    let sine = sin(angle);
    let cosine = cos(angle);
    return vec2<f32>(
        cosine * point.x - sine * point.y,
        sine * point.x + cosine * point.y
    );
}

fn storm_eddy_coordinate(
    point: vec2<f32>,
    center: vec2<f32>,
    support_radius: f32,
    static_angle: f32,
    core_phase: f32,
    phase_offset: f32
) -> vec3<f32> {
    let offset = point - center;
    let radial_fraction = length(offset) / max(support_radius, 0.001);
    let influence = 1.0 - smoothstep(0.55, 1.0, radial_fraction);
    let angle = influence * (static_angle + 0.45 * sin(core_phase + phase_offset));
    return vec3<f32>(center + rotate_storm_chart(offset, angle), influence);
}

fn sphere_from_storm_chart(sample: GasStormSample, chart_point: vec2<f32>) -> vec3<f32> {
    let tangent = sample.east * (sample.east_radius * chart_point.x)
        + sample.north * (sample.north_radius * chart_point.y);
    let angle = length(tangent);
    var sinc = 1.0;
    if angle > 0.00001 {
        sinc = sin(angle) / angle;
    }
    return normalize(cos(angle) * sample.center + sinc * tangent);
}

fn gas_storm_wake_strength(
    sample: GasStormSample,
    storm_index: u32,
    wind: vec4<f32>
) -> f32 {
    let flow = solar_mapped_lighting.storm_flow_profiles[storm_index];
    if flow.z <= 0.001 || abs(wind.z) <= 0.5 {
        return 0.0;
    }

    let downstream = sample.q.x * wind.z;
    let tail_progress = clamp((downstream - 0.82) / 2.0, 0.0, 1.0);
    let along_mask = smoothstep(0.82, 1.02, downstream)
        * (1.0 - smoothstep(2.45, 2.85, downstream));
    let edge_scale = max(sample.edge_radius, 0.001);
    let lobe_offset = edge_scale * mix(0.48, 0.12, tail_progress);
    let lobe_width = edge_scale * mix(0.070, 0.120, tail_progress);
    let positive_lobe = 1.0 - smoothstep(
        lobe_width * 0.45,
        lobe_width * 1.65,
        abs(sample.q.y - lobe_offset)
    );
    let negative_lobe = 1.0 - smoothstep(
        lobe_width * 0.45,
        lobe_width * 1.65,
        abs(sample.q.y + lobe_offset)
    );
    let outside = smoothstep(-0.02, 0.06, sample.signed_distance);
    let wake_mask = along_mask * max(positive_lobe, negative_lobe) * outside;
    if wake_mask <= 0.001 {
        return 0.0;
    }

    let material_seed = solar_mapped_lighting.storm_material_seeds[storm_index];
    let streak_noise = value_noise(vec3<f32>(
        downstream * 9.0,
        sample.q.y * 22.0,
        material_seed.x + material_seed.z * 1.3
    ));
    let broken_streak = smoothstep(0.32, 0.62, streak_noise);
    return clamp(flow.z * wind.y * wake_mask * broken_streak * 0.95, 0.0, 0.75);
}

fn gas_smoothstep_derivative(edge0: f32, edge1: f32, value: f32) -> f32 {
    if value <= edge0 || value >= edge1 {
        return 0.0;
    }
    let range = max(edge1 - edge0, 0.0001);
    let t = clamp((value - edge0) / range, 0.0, 1.0);
    return 6.0 * t * (1.0 - t) / range;
}

fn gas_storm_flow_velocity(
    point: vec2<f32>,
    wind: vec4<f32>,
    flow: vec4<f32>
) -> vec2<f32> {
    let radius = length(point);
    let safe_radius = max(radius, 0.001);
    // Inside the rim, r²(r²-1) has zero center velocity and the same
    // boundary derivative as the exterior cylinder potential 1-r⁻².
    let inner_factor = radius * radius * (radius * radius - 1.0);
    let inner_derivative = 4.0 * radius * radius * radius - 2.0 * radius;
    let outer_factor = 1.0 - 1.0 / max(radius * radius, 0.000001);
    let outer_potential_derivative = 2.0
        / max(safe_radius * safe_radius * safe_radius, 0.001);
    let boundary_blend = smoothstep(0.90, 1.10, radius);
    let boundary_blend_derivative = gas_smoothstep_derivative(0.90, 1.10, radius);
    let potential_factor = mix(inner_factor, outer_factor, boundary_blend);
    let potential_derivative = mix(
        inner_derivative,
        outer_potential_derivative,
        boundary_blend
    ) + boundary_blend_derivative * (outer_factor - inner_factor);

    let outer_fade = 1.0 - smoothstep(1.45, 2.8, radius);
    let outer_derivative = -gas_smoothstep_derivative(1.45, 2.8, radius);
    let streamfunction_factor = potential_factor * outer_fade;
    let radial_derivative = potential_derivative * outer_fade
        + potential_factor * outer_derivative;

    // The seeded differential vortex is independent of the exterior wind.
    // Its tangential speed falls smoothly to zero at both center and rim.
    var vortex_derivative = 0.0;
    if radius < 1.0 {
        vortex_derivative = -4.0 * flow.y * sign(flow.x) * radius
            * (1.0 - radius * radius);
    }
    let signed_background_flow = wind.y * wind.z;
    return vec2<f32>(
        signed_background_flow
            * (streamfunction_factor + radial_derivative * point.y * point.y / safe_radius)
            + vortex_derivative * point.y / safe_radius,
        -signed_background_flow * radial_derivative * point.x * point.y / safe_radius
            - vortex_derivative * point.x / safe_radius
    );
}

fn gas_storm_flow_map(point: vec2<f32>, wind: vec4<f32>, flow: vec4<f32>) -> vec2<f32> {
    var traced_point = point;
    let step = 0.30;
    for (var integration_step = 0u; integration_step < 2u; integration_step = integration_step + 1u) {
        let velocity_start = gas_storm_flow_velocity(traced_point, wind, flow);
        let midpoint = traced_point - velocity_start * (0.5 * step);
        let velocity_midpoint = gas_storm_flow_velocity(midpoint, wind, flow);
        traced_point = traced_point - velocity_midpoint * step;
    }
    return traced_point;
}

fn sample_gas_background(direction: vec3<f32>) -> GasBackgroundSample {
    let point = normalize(direction);
    let count = min(u32(solar_mapped_lighting.noise_offset.w), 8u);
    var displacement = vec3<f32>(0.0);
    var active_support = 0.0;
    var wake_strength = 0.0;
    for (var storm_index = 0u; storm_index < count; storm_index = storm_index + 1u) {
        let sample = sample_gas_storm_geometry(point, storm_index);
        let wind = solar_mapped_lighting.storm_runtime_winds[storm_index];
        if sample.valid && wind.y > 0.0001 {
            let flow = solar_mapped_lighting.storm_flow_profiles[storm_index];
            let normalized_radius = sample.radius / max(sample.edge_radius, 0.001);
            let outer_fade = 1.0 - smoothstep(1.45, 2.8, normalized_radius);
            let inner_fade = smoothstep(0.70, 0.90, normalized_radius);
            let support = outer_fade * inner_fade;
            let warp_weight = wind.y * support;
            if warp_weight > 0.0001 && abs(wind.z) > 0.5 {
                // Ambient jets and storm material use the same bounded,
                // rim-tangent local flow map.
                let edge_scale = max(sample.edge_radius, 0.001);
                let chart_point = sample.q / edge_scale;
                let background_q = gas_storm_flow_map(chart_point, wind, flow) * edge_scale;
                let mapped = sphere_from_storm_chart(sample, background_q);
                displacement = displacement + (mapped - point);
                active_support = active_support + support;
            }
            let storm_wake = gas_storm_wake_strength(sample, storm_index, wind);
            wake_strength = 1.0 - (1.0 - wake_strength) * (1.0 - storm_wake);
        }
    }

    // Merge every storm's displacement from the same original point. Averaging
    // overlaps and bounding the tangent offset keep the remap finite and stable.
    displacement = displacement / max(1.0, active_support);
    let displacement_length = length(displacement);
    if displacement_length > 0.35 {
        displacement = displacement * (0.35 / displacement_length);
    }
    var background: GasBackgroundSample;
    background.direction = normalize(point + displacement);
    background.wake_strength = wake_strength;
    return background;
}

fn storm_interior_material(
    sample: GasStormSample,
    storm_index: u32,
    ambient_color: vec3<f32>,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    let storm = solar_mapped_lighting.features[storm_index];
    let flow = solar_mapped_lighting.storm_flow_profiles[storm_index];
    let material_seed = solar_mapped_lighting.storm_material_seeds[storm_index];
    let phases = solar_mapped_lighting.storm_runtime_phases[storm_index];
    let wind = solar_mapped_lighting.storm_runtime_winds[storm_index];
    let primary = solar_mapped_lighting.storm_colors[storm_index].rgb;
    let accent = solar_mapped_lighting.accent_color.rgb;
    let major = solar_mapped_lighting.storm_colors[storm_index].a > 0.5;

    // Both texture domains follow the same interior/exterior flow map. The
    // edge mask remains on the original q, independent of material advection.
    let edge_scale = max(sample.edge_radius, 0.001);
    let chart_point = sample.q / edge_scale;
    let flowing_q = gas_storm_flow_map(chart_point, wind, flow);
    let normalized_radius = sample.radius / edge_scale;
    let radial_core_weight = 1.0 - smoothstep(0.10, 0.88, normalized_radius);
    let differential_shear = 0.34 * flow.y
        * sin(phases.y + material_seed.w * 6.2831853) * radial_core_weight;
    let spiral_twist = -0.58 * log(max(normalized_radius, 0.14))
        * (1.0 - smoothstep(0.82, 1.0, normalized_radius));
    let core_q = rotate_storm_chart(
        flowing_q,
        -phases.x + differential_shear + spiral_twist
    );
    let collar_q = rotate_storm_chart(flowing_q, -phases.y);
    let local_footprint = footprints.direction / max(storm.w, 0.001);
    let core_filter = 1.0 - smoothstep(0.8, 1.8, local_footprint * 9.2);
    let core_coordinates = vec3<f32>(
        core_q.x * 3.8,
        core_q.y * 6.2,
        material_seed.z + material_seed.w * 5.0
    );
    let core_noise = mix(0.5, value_noise(core_coordinates), core_filter);
    let core_detail_coordinates = vec3<f32>(
        core_q * 9.2 + vec2<f32>(material_seed.x, material_seed.y),
        material_seed.z * 1.7 + material_seed.w * 8.0
    );
    let core_detail = mix(0.5, value_noise(core_detail_coordinates), core_filter);

    // The independently seeded eddy centers live in the rotating core chart.
    // Major storms get a second, differently sized and counter-rotating eddy.
    let eddy_angle = material_seed.z;
    let eddy_radius = 0.20 + 0.40 * material_seed.w;
    let eddy_center = eddy_radius * vec2<f32>(cos(eddy_angle), sin(eddy_angle));
    let eddy = storm_eddy_coordinate(
        core_q,
        eddy_center,
        0.22,
        eddy_angle * 0.7,
        phases.x,
        material_seed.w * 6.2831853
    );
    let eddy_noise = value_noise(vec3<f32>(
        eddy.xy * 5.6,
        material_seed.y + material_seed.w * 11.0
    ));
    var structured_core = mix(core_noise, eddy_noise, eddy.z * 0.62 * flow.y);
    if major {
        let second_center_radius = 0.58 - eddy_radius * 0.45;
        let second_angle = eddy_angle + 2.35;
        let second_center = second_center_radius
            * vec2<f32>(cos(second_angle), sin(second_angle));
        let second_eddy = storm_eddy_coordinate(
            core_q,
            second_center,
            0.18,
            -eddy_angle * 0.9,
            phases.x,
            material_seed.x + 1.7
        );
        let second_noise = value_noise(vec3<f32>(
            second_eddy.xy * 6.4 + vec2<f32>(material_seed.x, material_seed.y),
            material_seed.z + 3.1
        ));
        structured_core = mix(
            structured_core,
            second_noise,
            second_eddy.z * 0.54 * flow.y
        );
    }

    let curved_collar = rotate_storm_chart(collar_q, 0.8 * (sample.radius - 0.70));
    let collar_coordinates = vec3<f32>(
        curved_collar.x * 11.0,
        curved_collar.y * 52.0,
        material_seed.x + material_seed.z * 2.0
    );
    let collar_noise = value_noise(collar_coordinates);
    let fine_coordinates = vec3<f32>(
        curved_collar.x * 19.0,
        curved_collar.y * 96.0,
        material_seed.y + material_seed.w * 13.0
    );
    let fine_spatial_filter = 1.0 - smoothstep(0.8, 1.8, local_footprint * 96.0);
    let fine_temporal_filter = gas_temporal_detail_visibility(
        solar_mapped_lighting.gas_motion.x * abs(flow.x) * 1.15 * 96.0
    );
    var fine_cloud_noise = 0.5;
    if fine_spatial_filter * fine_temporal_filter > 0.001 {
        fine_cloud_noise = mix(
            0.5,
            gradient_noise(fine_coordinates),
            fine_spatial_filter * fine_temporal_filter
        );
    }

    // Keep the main storm hue dominant, with darker folds and bounded pale
    // cloud patches. The high-frequency accents disappear under either filter.
    let supporting_tone = mix(primary * 0.26, accent, 0.08);
    let light_tone = mix(primary, accent, 0.30);
    let core_variation = clamp(0.50 + (structured_core - 0.5) * 1.15
        + (core_detail - 0.5) * 0.55, 0.08, 0.96);
    let core_tone = mix(supporting_tone, primary, core_variation);
    let collar_variation = clamp(collar_noise * 0.58 + fine_cloud_noise * 0.42, 0.0, 1.0);
    let collar_tone = mix(primary, light_tone, collar_variation * 0.85);
    let collar_weight = smoothstep(0.45, 0.69, sample.radius)
        * (1.0 - smoothstep(0.93, 1.13, sample.radius));
    var interior_color = mix(core_tone, collar_tone, collar_weight);
    let primary_luminance = dot(primary, vec3<f32>(0.2126, 0.7152, 0.0722));
    let pale_primary = smoothstep(0.35, 0.80, primary_luminance);
    let pale_clouds = mix(accent, vec3<f32>(1.0), mix(0.28, 0.10, pale_primary));
    let pale_mask = smoothstep(0.70, 0.90, core_detail * 0.55 + fine_cloud_noise * 0.45);
    let seeded_pale_strength = max(flow.w, select(0.12, 0.28, major));
    let pale_strength = mix(seeded_pale_strength, min(seeded_pale_strength, 0.18), pale_primary);
    interior_color = mix(interior_color, pale_clouds, pale_mask * pale_strength);

    let interior_weight = 1.0 - smoothstep(-0.25, 0.05, sample.signed_distance);
    let outer_tone = mix(supporting_tone, ambient_color, 0.90);
    return mix(outer_tone, interior_color, interior_weight);
}

fn composite_gas_storms(
    ambient_color: vec3<f32>,
    body_direction: vec3<f32>,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    var color = ambient_color;
    let count = min(u32(solar_mapped_lighting.noise_offset.w), 8u);
    for (var next = count; next > 0u; next = next - 1u) {
        let storm_index = next - 1u;
        let sample = sample_gas_storm_geometry(body_direction, storm_index);
        if sample.valid && sample.coverage > 0.0 {
            let profile = solar_mapped_lighting.storm_profiles[storm_index];
            let is_major = solar_mapped_lighting.storm_colors[storm_index].a > 0.5;
            let ordinary_opacity = clamp(0.86 * profile.w, 0.50, 0.98);
            let major_opacity = clamp(0.92 * profile.w, 0.65, 1.0);
            let opacity = select(ordinary_opacity, major_opacity, is_major);
            let material = storm_interior_material(
                sample,
                storm_index,
                ambient_color,
                footprints
            );
            color = mix(
                color,
                material,
                sample.coverage * opacity
            );
        }
    }
    return color;
}

fn marbled_fbm(point: vec3<f32>) -> f32 {
    var coordinate = point;
    var amplitude = 0.5;
    var total = 0.0;
    var amplitude_sum = 0.0;
    for (var octave = 0u; octave < 4u; octave = octave + 1u) {
        total = total + value_noise(coordinate) * amplitude;
        amplitude_sum = amplitude_sum + amplitude;
        coordinate = coordinate * 2.03 + vec3<f32>(17.0, 31.0, 47.0);
        amplitude = amplitude * 0.5;
    }
    return total / amplitude_sum;
}

fn independent_value_noise_vector(point: vec3<f32>) -> vec3<f32> {
    // Independent scalar fields keep the warp from collapsing into the
    // directional gradient of a single noise sample (which made the marble
    // pattern read as broad latitude-like stripes on a sphere).
    return vec3<f32>(
        value_noise(point),
        value_noise(point + vec3<f32>(11.7, 2.3, 7.1)),
        value_noise(point + vec3<f32>(5.3, 17.1, 3.8))
    ) * 2.0 - vec3<f32>(1.0);
}

// Marble-like cloud fields use a small, nested domain warp rather than the
// broad latitudinal palette bands below. This stays on the sphere's body-local
// coordinates and reuses generated wind, palette, storm and screen-space LOD data.
fn marbled_gas_surface_color(
    base_color: vec3<f32>,
    body_direction: vec3<f32>,
    fine_phase: f32,
    signed_jet_rate: f32,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    let direction = normalize(body_direction);
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let accent = solar_mapped_lighting.accent_color.rgb;
    let turbulence = solar_mapped_lighting.gas.y;
    let close_detail = solar_mapped_lighting.lod.y;
    let ultra_close_detail = solar_mapped_lighting.lod.w;
    let temporal_rate = abs(signed_jet_rate);

    // Nested independent fields bend the next scale in all three axes. This
    // produces irregular, folded cloud masses instead of latitude-like streaks,
    // without the ten-octave stack in the reference shader.
    let broad_coordinates = direction * 2.4 + offset * 0.41;
    let broad_warp = independent_value_noise_vector(broad_coordinates);
    let broad_value = broad_warp.x * 0.5 + 0.5;
    let medium_coordinates = direction * 3.2 + broad_warp * 1.4 + offset * 1.37;
    let medium_warp = independent_value_noise_vector(medium_coordinates);
    let medium_value = medium_warp.x * 0.5 + 0.5;
    let color_coordinates = direction * 3.4
        + broad_warp * 2.0
        + medium_warp * 3.1
        + offset * 2.11;
    let color_field = marbled_fbm(color_coordinates);
    let marble_tone = clamp(
        color_field * 0.76 + medium_value * 0.16 + broad_value * 0.08,
        0.0,
        1.0
    );
    let mid_mix = clamp(
        broad_value * 0.28 + medium_value * 0.42 + color_field * 0.30,
        0.0,
        1.0
    );
    let middle_cloud = mix(base_color, accent, 0.18 + mid_mix * 0.64);
    let dark_cloud = base_color * 0.44;
    let pale_vein = mix(accent, vec3<f32>(1.0), 0.14);
    let signed_tone = clamp(
        (marble_tone - 0.5) * 2.4
            + (medium_value - 0.5) * 0.9
            + (broad_value - 0.5) * 0.5,
        -1.0,
        1.0
    );
    var color = mix(middle_cloud, pale_vein, max(signed_tone, 0.0) * 0.68);
    color = mix(color, dark_cloud, max(-signed_tone, 0.0) * 0.76);

    var close_noise = 0.5;
    var ultra_noise = 0.5;
    if close_detail > 0.001 {
        // The fine lane phase is independently wrapped on the CPU, retaining
        // arbitrary signed jet rates without multiplying a shared angle.
        let fine_angle = -fine_phase;
        let fine_sin = sin(fine_angle);
        let fine_cos = cos(fine_angle);
        let fine_direction = normalize(vec3<f32>(
            direction.x * fine_cos - direction.y * fine_sin,
            direction.x * fine_sin + direction.y * fine_cos,
            direction.z
        ));
        let close_coordinates = fine_direction * 31.0 + offset * 3.23;
        let close_footprint = footprints.direction * 31.0;
        let close_filter = (1.0 - smoothstep(0.8, 1.8, close_footprint))
            * gas_temporal_detail_visibility(
                solar_mapped_lighting.gas_motion.y * 31.0 * temporal_rate
            );
        if close_filter > 0.001 {
            close_noise = mix(0.5, gradient_noise(close_coordinates), close_filter);
        }
        let close_tone = (close_noise - 0.5) * close_detail * turbulence * 0.34;
        color = color * (1.0 + close_tone);
        color = mix(color, accent, abs(close_tone) * 0.14);

        if ultra_close_detail > 0.001 {
            let ultra_coordinates = fine_direction * 118.0 + offset * 4.61;
            let ultra_footprint = footprints.direction * 118.0;
            let ultra_filter = (1.0 - smoothstep(0.8, 1.8, ultra_footprint))
                * gas_temporal_detail_visibility(
                    solar_mapped_lighting.gas_motion.y * 118.0 * temporal_rate
                );
            if ultra_filter > 0.001 {
                ultra_noise = mix(0.5, gradient_noise(ultra_coordinates), ultra_filter);
            }
            color = color * (1.0 + (ultra_noise - 0.5) * turbulence
                * ultra_close_detail * 0.24);
        }
    }

    return color;
}

fn banded_gas_surface_color(
    base_color: vec3<f32>,
    body_direction: vec3<f32>,
    lane_profile: vec4<f32>,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let accent = solar_mapped_lighting.accent_color.rgb;
    var color = base_color;
    let local_direction = advect_gas_direction(body_direction, lane_profile.y);
    let temporal_rate = abs(lane_profile.x);
    // Spin is local +Z. Longitude/latitude noise has low frequency along the
    // east-west flow and high frequency across it, so cloud filaments follow rotation.
    let turbulence = solar_mapped_lighting.gas.y;
    let band_contrast = solar_mapped_lighting.surface.y;
    let close_detail = solar_mapped_lighting.lod.y;
    let ultra_close_detail = solar_mapped_lighting.lod.w;
    var ultra_cloud_noise = 0.5;
    // Cold, weakly irradiated giants should read as one broad cloud mass.
    // Increase lane contrast continuously with the generated band strength;
    // the cold end keeps only softly smeared zonal variation.
    let band_visibility = smoothstep(0.12, 0.50, band_contrast);
    let band_activity = 1.0 - smoothstep(0.82, 0.985, abs(local_direction.z));
    let latitude = asin(clamp(local_direction.z, -1.0, 1.0));
    let horizontal_length = max(length(local_direction.xy), 0.001);
    let longitude_direction = local_direction.xy / horizontal_length;
    let cloud_flow_coordinates = vec3<f32>(
        longitude_direction.x * 1.5,
        longitude_direction.y * 1.5,
        latitude * 11.0
    ) + offset;
    let cloud_flow_footprint = gas_anisotropic_footprint(footprints, 1.5, 11.0);
    let cloud_flow_filter = (1.0 - smoothstep(0.8, 1.8, cloud_flow_footprint))
        * gas_temporal_detail_visibility(
            solar_mapped_lighting.gas_motion.x * 1.5 * 1.5 * temporal_rate
        );
    var cloud_flow = vec4<f32>(0.5, 0.0, 0.0, 0.0);
    if cloud_flow_filter > 0.001 {
        let sampled_cloud_flow = value_noise_with_gradient(cloud_flow_coordinates);
        cloud_flow = vec4<f32>(
            mix(0.5, sampled_cloud_flow.x, cloud_flow_filter),
            sampled_cloud_flow.yzw * cloud_flow_filter
        );
    }
    let cloud_noise = cloud_flow.x;
    let longitude_tangent = vec2<f32>(-longitude_direction.y, longitude_direction.x);
    let cloud_longitude_gradient = dot(cloud_flow.yz, longitude_tangent) * 1.5;
    let cloud_latitude_gradient = cloud_flow.w * 11.0;
    let detail_coordinates = vec3<f32>(
        longitude_direction.x * 5.0,
        longitude_direction.y * 5.0,
        latitude * 42.0
    ) + offset * 1.73;
    let detail_footprint = gas_anisotropic_footprint(footprints, 5.0, 42.0);
    let detail_spatial_filter = 1.0 - smoothstep(0.8, 1.8, detail_footprint);
    let detail_temporal_filter = gas_temporal_detail_visibility(
        solar_mapped_lighting.gas_motion.x * 5.0 * 1.5 * temporal_rate
    );
    let detail_filter = detail_spatial_filter * detail_temporal_filter;
    var detail_noise = 0.5;
    if detail_filter > 0.001 {
        detail_noise = mix(0.5, gradient_noise(detail_coordinates), detail_filter);
    }
    let filament_coordinates = vec3<f32>(
        longitude_direction.x * 14.0,
        longitude_direction.y * 14.0,
        latitude * 108.0
    ) + offset * 2.31;
    let filament_footprint = gas_anisotropic_footprint(footprints, 14.0, 108.0);
    let filament_spatial_filter = 1.0 - smoothstep(0.8, 1.8, filament_footprint);
    let filament_temporal_filter = gas_temporal_detail_visibility(
        solar_mapped_lighting.gas_motion.x * 14.0 * 1.5 * temporal_rate
    );
    let filament_filter = filament_spatial_filter * filament_temporal_filter;
    var filament_noise = 0.5;
    if filament_filter > 0.001 {
        filament_noise = mix(0.5, gradient_noise(filament_coordinates), filament_filter);
    }
    let micro_coordinates = vec3<f32>(
        longitude_direction.x * 32.0,
        longitude_direction.y * 32.0,
        latitude * 245.0
    ) + offset * 2.79;
    let micro_footprint = gas_anisotropic_footprint(footprints, 32.0, 245.0);
    let micro_spatial_filter = 1.0 - smoothstep(0.8, 1.8, micro_footprint);
    let micro_temporal_filter = gas_temporal_detail_visibility(
        solar_mapped_lighting.gas_motion.x * 32.0 * 1.5 * temporal_rate
    );
    let micro_filter = micro_spatial_filter * micro_temporal_filter;
    var micro_noise = 0.5;
    if micro_filter > 0.001 {
        micro_noise = mix(0.5, gradient_noise(micro_coordinates), micro_filter);
    }
    var close_cloud_noise = 0.5;
    var close_filament_noise = 0.5;
    if close_detail > 0.001 {
        // The extra octaves are skipped at overview scale and fade in with
        // projected size, while following the same generated zonal flow.
        // Keep the large-scale band boundary untouched. Close texture layers
        // follow a smooth, differential zonal drift; they add detail without
        // warping the coherent streams into spikes.
        let close_warp_strength = close_detail * (0.008 + turbulence * 0.010);
        let fine_detail_angle = -lane_profile.z;
        let fine_detail_sin = sin(fine_detail_angle);
        let fine_detail_cos = cos(fine_detail_angle);
        let warped_longitude = normalize(
            longitude_direction
                + longitude_tangent * cloud_latitude_gradient * close_warp_strength
        );
        let warped_latitude = latitude
            - cloud_longitude_gradient * close_warp_strength * 0.20;
        let filament_longitude = normalize(
            vec2<f32>(
                warped_longitude.x * fine_detail_cos - warped_longitude.y * fine_detail_sin,
                warped_longitude.x * fine_detail_sin + warped_longitude.y * fine_detail_cos
            )
        );
        let filament_latitude = warped_latitude;
        // Give medium-scale cloud texture some independent drift at close
        // zoom. Broad zones stay on the planet's bulk wind; fine filaments
        // move relative to them, as cloud layers should.
        let cloud_detail_longitude = normalize(mix(
            warped_longitude,
            filament_longitude,
            close_detail * 0.62
        ));

        let cloud_coordinates = vec3<f32>(
            cloud_detail_longitude.x * 34.0,
            cloud_detail_longitude.y * 34.0,
            warped_latitude * 240.0
        ) + offset * 3.43;
        let broad_cloud_coordinates = vec3<f32>(
            warped_longitude.x * 17.0,
            warped_longitude.y * 17.0,
            warped_latitude * 118.0
        ) + offset * 3.11;
        let broad_cloud_footprint = gas_anisotropic_footprint(footprints, 17.0, 118.0);
        let cloud_footprint = gas_anisotropic_footprint(footprints, 34.0, 240.0);
        let broad_cloud_filter = 1.0 - smoothstep(0.8, 1.8, broad_cloud_footprint);
        let broad_cloud_temporal_filter = gas_temporal_detail_visibility(
            solar_mapped_lighting.gas_motion.x * 17.0 * 1.5 * temporal_rate
        );
        let cloud_filter = (1.0 - smoothstep(0.8, 1.8, cloud_footprint))
            * gas_temporal_detail_visibility(
                solar_mapped_lighting.gas_motion.y * close_detail * 0.62 * 34.0 * temporal_rate
            );
        var broad_cloud_detail = 0.5;
        if broad_cloud_filter * broad_cloud_temporal_filter > 0.001 {
            broad_cloud_detail = mix(
                0.5,
                gradient_noise(broad_cloud_coordinates),
                broad_cloud_filter * broad_cloud_temporal_filter
            );
        }
        var cloud_detail = 0.5;
        if cloud_filter > 0.001 {
            cloud_detail = mix(
                0.5,
                gradient_noise(cloud_coordinates),
                cloud_filter
            );
        }
        // Filter each octave by its own pixel footprint. Using the finest
        // octave's footprint for both erased useful mid-scale motion as soon
        // as only the micro-filaments became subpixel.
        close_cloud_noise = mix(broad_cloud_detail, cloud_detail, 0.68);

        let filament_coordinates = vec3<f32>(
            filament_longitude.x * 84.0,
            filament_longitude.y * 84.0,
            filament_latitude * 550.0
        ) + offset * 4.11;
        let micro_filament_coordinates = vec3<f32>(
            filament_longitude.x * 128.0,
            filament_longitude.y * 128.0,
            filament_latitude * 820.0
        ) + offset * 4.73;
        let filament_footprint = gas_anisotropic_footprint(footprints, 84.0, 550.0);
        let micro_filament_footprint = gas_anisotropic_footprint(footprints, 128.0, 820.0);
        let filament_filter = (1.0 - smoothstep(0.8, 1.8, filament_footprint))
            * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 84.0 * temporal_rate);
        let micro_filament_filter = (1.0 - smoothstep(0.8, 1.8, micro_filament_footprint))
            * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 128.0 * temporal_rate);
        var filament_detail = 0.5;
        if filament_filter > 0.001 {
            filament_detail = mix(
                0.5,
                gradient_noise(filament_coordinates),
                filament_filter
            );
        }
        var micro_filament_detail = 0.5;
        if micro_filament_filter > 0.001 {
            micro_filament_detail = mix(
                0.5,
                gradient_noise(micro_filament_coordinates),
                micro_filament_filter
            );
        }
        filament_detail = mix(filament_detail, micro_filament_detail, 0.36);
        close_filament_noise = filament_detail;

        if ultra_close_detail > 0.001 {
            // One additional, smoothly filtered octave appears only when the
            // planet is large enough on screen to resolve it. It changes
            // cloud texture, never the bands' silhouette or storm outline.
            let ultra_coordinates = vec3<f32>(
                filament_longitude.x * 220.0,
                filament_longitude.y * 220.0,
                filament_latitude * 1420.0
            ) + offset * 5.29;
            let ultra_footprint = gas_anisotropic_footprint(footprints, 220.0, 1420.0);
            let ultra_filter = (1.0 - smoothstep(0.8, 1.8, ultra_footprint))
                * gas_temporal_detail_visibility(
                    solar_mapped_lighting.gas_motion.y * 220.0 * temporal_rate
                );
            if ultra_filter > 0.001 {
                ultra_cloud_noise = mix(
                    0.5,
                    gradient_noise(ultra_coordinates),
                    ultra_filter * ultra_close_detail
                );
            }
        }
    }

    let base_band_phase = latitude * solar_mapped_lighting.gas.x + 1.5707963;
    // The broad potential and its gradient form a cheap curl-like jet field.
    // It meanders whole belts gently while keeping their average direction zonal.
    let jet_meander = (cloud_noise - 0.5) * 0.30
        + cloud_latitude_gradient * 0.035
        - cloud_longitude_gradient * 0.085;
    let jet_phase = base_band_phase + jet_meander * turbulence;
    let broad_band_wave = sin(jet_phase);
    let boundary_activity = 1.0 - smoothstep(0.08, 0.62, abs(broad_band_wave));
    let band_phase_before_interface = jet_phase;
    let lane_position = band_phase_before_interface / 3.1415926;
    let lane_index = clamp(i32(floor(lane_position)) + 4, 0, 9);
    let lane_fraction = fract(lane_position);
    var lane_palette = solar_mapped_lighting.band_palette[u32(lane_index)].rgb;
    var lane_traits = solar_mapped_lighting.band_traits[u32(lane_index)];
    if lane_fraction < 0.12 {
        let previous_index = u32(max(lane_index - 1, 0));
        let boundary_blend = 0.5 + 0.5 * smoothstep(0.0, 0.12, lane_fraction);
        lane_palette = mix(
            solar_mapped_lighting.band_palette[previous_index].rgb,
            lane_palette,
            boundary_blend
        );
        lane_traits = mix(
            solar_mapped_lighting.band_traits[previous_index],
            lane_traits,
            boundary_blend
        );
    } else if lane_fraction > 0.88 {
        let next_index = u32(min(lane_index + 1, 9));
        let boundary_blend = 0.5 * smoothstep(0.88, 1.0, lane_fraction);
        lane_palette = mix(
            lane_palette,
            solar_mapped_lighting.band_palette[next_index].rgb,
            boundary_blend
        );
        lane_traits = mix(
            lane_traits,
            solar_mapped_lighting.band_traits[next_index],
            boundary_blend
        );
    }
    // Mid and fine scales distort only the interfaces, leaving band interiors
    // coherent. Their anisotropic coordinates stretch the turbulence east-west.
    // Keep belt edges broadly zonal. Only rounded, mid-scale flow meanders
    // them; the high-frequency octaves belong in cloud albedo, not in the
    // boundary geometry where they create pinched, spiky silhouettes.
    let interface_noise = (detail_noise - 0.5) * 0.30
        + (filament_noise - 0.5) * 0.18;
    let interface_warp = interface_noise * boundary_activity * turbulence * lane_traits.y;
    let band_phase = band_phase_before_interface + interface_warp;
    let band_wave = sin(band_phase);
    let boundary_width = mix(1.05, 0.32, band_visibility);
    let band_mask = smoothstep(
        -boundary_width,
        boundary_width,
        band_wave + interface_warp * 0.16 + lane_traits.x
    );
    let lane_palette_influence = mix(0.10, 0.72, band_visibility);
    let lane_base_color = mix(color, lane_palette, lane_palette_influence) * lane_traits.w;
    let belt_color = lane_base_color
        * (1.0 - band_contrast * 0.92 * band_visibility);
    let cloud_accent_influence = mix(0.04, 0.62, band_visibility)
        + (cloud_noise - 0.5) * 0.10 * band_visibility;
    let cloud_color = mix(
        lane_base_color,
        accent,
        cloud_accent_influence
    );
    let cloud_cells = clamp(
        filament_noise * 0.42 + detail_noise * 0.16 + cloud_noise * 0.08
            + micro_noise * 0.08
            + close_cloud_noise * 0.06 * close_detail,
        0.0,
        1.0
    );
    let broken_belts = mix(belt_color, cloud_color, band_mask);
    let mottling = 1.0
        + ((cloud_noise - 0.5) * 0.20
            + (detail_noise - 0.5) * 0.32
            + (filament_noise - 0.5) * 0.30
            + (micro_noise - 0.5) * 0.14
            + (close_cloud_noise - 0.5) * 0.08 * close_detail) * turbulence;
    let edge_activity = 1.0 - smoothstep(0.10, 0.62, abs(band_wave));
    let eddy_mix = clamp(
        0.5 + (detail_noise - 0.5) * 1.0 + (filament_noise - 0.5) * 0.85
            + (cloud_noise - 0.5) * 0.25,
        0.0,
        1.0
    );
    let turbulent_edges = mix(belt_color, cloud_color, eddy_mix);
    let turbulent_belts = mix(
        broken_belts * mottling,
        mix(turbulent_edges, accent, cloud_cells * 0.24),
        max(edge_activity * turbulence * 0.48, cloud_cells * turbulence * 0.38)
    );
    let polar_clouds = mix(color, accent, 0.16);
    color = mix(polar_clouds, turbulent_belts, band_activity);
    if close_detail > 0.001 {
        // Let the evolving fine filaments retain enough albedo contrast to
        // read at probe distance, without raising the broad belt contrast.
        let cloud_grain = (close_cloud_noise - 0.5) * 0.46
            + (close_filament_noise - 0.5) * 0.72
            + (ultra_cloud_noise - 0.5) * 0.88 * ultra_close_detail;
        let upper_deck_breakup = clamp(close_cloud_noise * 0.68
            + ultra_cloud_noise * 0.22 * ultra_close_detail, 0.0, 1.0);
        color = color * (1.0 + cloud_grain * turbulence * close_detail);
        color = mix(color, accent, upper_deck_breakup * close_detail * turbulence * 0.09);
    }

    return color;
}

fn evaluate_gas_candidate(
    base_color: vec3<f32>,
    body_direction: vec3<f32>,
    lane_profile: vec4<f32>,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    let ambient_direction = advect_gas_direction(body_direction, lane_profile.y);
    if solar_mapped_lighting.gas_style.x > 0.5 {
        return marbled_gas_surface_color(
            base_color,
            ambient_direction,
            lane_profile.z,
            lane_profile.x,
            footprints
        );
    }
    return banded_gas_surface_color(
        base_color,
        ambient_direction,
        lane_profile,
        footprints
    );
}

fn evaluate_gas_ambient_color(
    base_color: vec3<f32>,
    body_direction: vec3<f32>,
    footprints: GasSurfaceFootprints
) -> vec3<f32> {
    let selection = select_gas_jet_lanes(body_direction);
    let cap_profile = vec4<f32>(
        1.0,
        solar_mapped_lighting.gas_flow.x,
        solar_mapped_lighting.gas_flow.w,
        0.0
    );
    if selection.cap_weight >= 1.0 {
        return evaluate_gas_candidate(base_color, body_direction, cap_profile, footprints);
    }

    let lower_profile = solar_mapped_lighting.jet_speed_profiles[selection.lower_lane_index];
    var lane_color: vec3<f32>;
    if selection.lane_weight <= 0.0 {
        lane_color = evaluate_gas_candidate(
            base_color,
            body_direction,
            lower_profile,
            footprints
        );
    } else if selection.lane_weight >= 1.0 {
        let upper_profile = solar_mapped_lighting.jet_speed_profiles[selection.upper_lane_index];
        lane_color = evaluate_gas_candidate(
            base_color,
            body_direction,
            upper_profile,
            footprints
        );
    } else {
        let upper_profile = solar_mapped_lighting.jet_speed_profiles[selection.upper_lane_index];
        let lower_color = evaluate_gas_candidate(
            base_color,
            body_direction,
            lower_profile,
            footprints
        );
        let upper_color = evaluate_gas_candidate(
            base_color,
            body_direction,
            upper_profile,
            footprints
        );
        lane_color = mix(lower_color, upper_color, selection.lane_weight);
    }

    if selection.cap_weight <= 0.0 {
        return lane_color;
    }
    let cap_color = evaluate_gas_candidate(base_color, body_direction, cap_profile, footprints);
    return mix(lane_color, cap_color, selection.cap_weight);
}

fn procedural_surface_color(base_color: vec4<f32>, body_local_direction: vec3<f32>) -> vec4<f32> {
    let surface_kind = solar_mapped_lighting.surface.x;
    if surface_kind < 0.5 {
        return base_color;
    }

    // The varying is body-local by construction, independent of world spin.
    let storm_direction = normalize(body_local_direction);
    var local_direction = storm_direction;
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let noise_strength = solar_mapped_lighting.surface.w;
    let crater_strength = solar_mapped_lighting.surface.z;
    let accent = solar_mapped_lighting.accent_color.rgb;
    var color = base_color.rgb;

    if surface_kind > 1.5 && surface_kind < 2.5 {
        let storm_footprints = gas_surface_footprints(storm_direction);
        let background = sample_gas_background(storm_direction);
        let ambient_direction = background.direction;
        let ambient_footprints = gas_surface_footprints(ambient_direction);
        let ambient_color = evaluate_gas_ambient_color(
            color,
            ambient_direction,
            ambient_footprints
        );
        let pale_cloud = mix(solar_mapped_lighting.accent_color.rgb, vec3<f32>(1.0), 0.18);
        let wake_tone = mix(ambient_color, pale_cloud, 0.74);
        let wake_color = mix(ambient_color, wake_tone, background.wake_strength);
        let composited_color = composite_gas_storms(
            wake_color,
            storm_direction,
            storm_footprints
        );
        return vec4<f32>(
            composited_color * solar_mapped_lighting.illumination.x,
            base_color.a
        );
    }
    {
        let broad_noise = value_noise(local_direction * 3.2 + offset);
        let breakup_noise = value_noise(local_direction * 8.0 + offset * 1.37);
        let detail_noise = value_noise(local_direction * 23.0 + offset * 1.71);
        let grain_noise = value_noise(local_direction * 80.0 + offset * 2.31);
        let province = clamp(broad_noise + (breakup_noise - 0.5) * 0.52, 0.0, 1.0);
        let highland = smoothstep(0.40, 0.56, province);
        var terrain_color = mix(base_color.rgb * 0.62, accent * 0.92, highland);
        var region_mix = 0.78;
        let is_icy_moon = surface_kind > 2.5 && surface_kind < 3.5;
        if is_icy_moon {
            terrain_color = mix(base_color.rgb * 0.88, accent * 0.96, highland);
            region_mix = 0.42;
        }
        color = mix(color, terrain_color, region_mix);
        let mottling = (detail_noise - 0.5) * 0.34 + (grain_noise - 0.5) * 0.22;
        color = color * (1.0 + mottling * noise_strength);

        if is_icy_moon {
            // Icy moons get soft, intersecting groove provinces rather than strong rock-like bands.
            let axis_a = normalize(vec3<f32>(offset.y + 1.7, offset.z + 3.1, offset.x - 2.3));
            var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
            if abs(axis_a.z) > 0.85 {
                reference_axis = vec3<f32>(0.0, 1.0, 0.0);
            }
            let axis_b = normalize(cross(axis_a, reference_axis));
            let phase_a = dot(local_direction, axis_a) * 27.0 + (breakup_noise - 0.5) * 5.0;
            let phase_b = dot(local_direction, axis_b) * 19.0 + (detail_noise - 0.5) * 4.0;
            let groove_a = 1.0 - smoothstep(0.025, 0.20, abs(sin(phase_a)));
            let groove_b = 1.0 - smoothstep(0.025, 0.18, abs(sin(phase_b)));
            color = mix(color, color * 0.56, max(groove_a, groove_b) * 0.20);
        }

        if surface_kind > 3.5 {
            // A fine seeded grain layer adds small mineral variations to close-up
            // minor moons while reusing one inexpensive procedural noise sample.
            let fine_noise = value_noise(local_direction * 151.0 + offset * 2.83);
            let fine_mottle = (fine_noise - 0.5) * 0.28;
            let mineral_flecks = smoothstep(0.63, 0.82, fine_noise);
            color = color * (1.0 + fine_mottle * noise_strength);
            color = mix(color, accent * 0.96, mineral_flecks * noise_strength * 0.12);
        }

        for (var crater_index = 0u; crater_index < 32u; crater_index = crater_index + 1u) {
            let crater = solar_mapped_lighting.features[crater_index];
            if crater.w > 0.0 {
                let difference = local_direction - crater.xyz;
                let distance = sqrt(max(dot(difference, difference), 0.000001));
                let radius = crater.w;
                if distance < radius * 1.85 {
                    let pit = 1.0 - smoothstep(radius * 0.18, radius * 0.78, distance);
                    let rim = smoothstep(radius * 0.76, radius * 0.91, distance)
                        * (1.0 - smoothstep(radius * 0.91, radius * 1.13, distance));
                    let ejecta = 1.0 - smoothstep(radius * 1.10, radius * 1.85, distance);
                    color = mix(color, color * 0.48, pit * crater_strength * 0.78);
                    color = mix(color, accent, rim * crater_strength * 0.40);
                    color = mix(color, accent * 0.94, ejecta * crater_strength * 0.075);
                }
            }
        }
    }

    return vec4<f32>(color * solar_mapped_lighting.illumination.x, base_color.a);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let alpha_accepted_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    pbr_input.material.base_color = procedural_surface_color(
        alpha_accepted_color,
        normalize(vec3<f32>(in.uv, in.uv_b.x))
    );

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    let display_world_position = pbr_input.world_position;
    let position_transform = solar_mapped_lighting.position_transform;
    pbr_input.world_position = vec4<f32>(
        display_world_position.xyz * position_transform.x + position_transform.yzw,
        display_world_position.w
    );

    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    let ring_host = solar_mapped_lighting.ring_lighting.host_position_radius;
    let surface_offset_host_radii = (pbr_input.world_position.xyz - ring_host.xyz)
        / max(ring_host.w, 0.0001);
    let ring_lighting = evaluate_ring_lighting(surface_offset_host_radii, pbr_input.N);
    let parent_shadow_visibility = evaluate_parent_shadow_visibility(display_world_position.xyz);
    // Let ringshine illuminate the mapped surface color instead of painting a
    // uniform overlay across the night side. This preserves the cloud bands
    // and material variation visible on the directly lit hemisphere.
    let surface_albedo = clamp(
        pbr_input.material.base_color.rgb,
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
    out.color = vec4<f32>(
        out.color.rgb * mix(0.25, 1.0, ring_lighting.x)
            * parent_shadow_visibility
            + ring_lighting.yzw * surface_albedo,
        out.color.a,
    );

    // Only direct lighting uses the remapped world position. Restore display coordinates for
    // post-processing such as fog, which is defined in camera/render space.
    pbr_input.world_position = display_world_position;
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}

    return out;
}
