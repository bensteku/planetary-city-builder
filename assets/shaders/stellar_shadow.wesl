import package::shaders::ring_profile::{
    ring_gap_density,
    ring_host_shadow_visibility,
    ring_radial_profile,
};

struct StellarRingShadowUniform {
    center_inner_radius: vec4<f32>,
    normal_outer_radius: vec4<f32>,
    profile: vec4<f32>,
    seed: vec4<u32>,
    gaps: array<vec4<f32>, 4>,
}

struct StellarShadowUniform {
    receiver_center_radius: vec4<f32>,
    star_offsets: array<vec4<f32>, 3>,
    star_weights: vec4<f32>,
    sphere_blockers: array<vec4<f32>, 12>,
    sphere_counts: vec4<u32>,
    ring_blockers: array<StellarRingShadowUniform, 6>,
    ring_counts: vec4<u32>,
}

fn stellar_sphere_shadow_visibility(
    surface_position: vec3<f32>,
    star: vec4<f32>,
    blocker: vec4<f32>,
) -> f32 {
    let blocker_radius = blocker.w;
    if blocker_radius <= 0.0001 {
        return 1.0;
    }
    let surface_blocker_radii = (surface_position - blocker.xyz) / blocker_radius;
    let star_blocker_radii = (star.xyz - blocker.xyz) / blocker_radius;
    let star_distance = length(star_blocker_radii);
    if star_distance <= 0.0001 {
        return 1.0;
    }
    let star_angular_radius = asin(clamp(star.w / (blocker_radius * star_distance), 0.0, 1.0));
    return ring_host_shadow_visibility(
        surface_blocker_radii,
        vec4<f32>(star_blocker_radii, star_angular_radius),
    );
}

fn stellar_ring_shadow_visibility(
    surface_position: vec3<f32>,
    star: vec4<f32>,
    ring: StellarRingShadowUniform,
) -> f32 {
    let inner_radius = ring.center_inner_radius.w;
    let outer_radius = ring.normal_outer_radius.w;
    let ring_width = outer_radius - inner_radius;
    if ring_width <= 0.0001 || ring.profile.x <= 0.0 {
        return 1.0;
    }
    let plane_normal = normalize(ring.normal_outer_radius.xyz);
    let to_star = star.xyz - surface_position;
    let star_distance = length(to_star);
    if star_distance <= 0.0001 {
        return 1.0;
    }
    let direction = to_star / star_distance;
    let plane_cosine = dot(direction, plane_normal);
    if abs(plane_cosine) <= 0.0001 {
        return 1.0;
    }
    let ring_center = ring.center_inner_radius.xyz;
    let distance_to_plane = dot(ring_center - surface_position, plane_normal) / plane_cosine;
    if distance_to_plane <= 0.0 || distance_to_plane >= star_distance {
        return 1.0;
    }

    let ring_point = surface_position + direction * distance_to_plane;
    let ring_radius = length(ring_point - ring_center);
    let edge_distance = min(ring_radius - inner_radius, outer_radius - ring_radius);
    let star_distance_at_ring = length(star.xyz - ring_point);
    let star_angular_radius = asin(clamp(star.w / max(star_distance_at_ring, 0.0001), 0.0, 1.0));
    let stellar_footprint = distance_to_plane * tan(star_angular_radius);
    if edge_distance <= -stellar_footprint {
        return 1.0;
    }
    var edge_coverage = select(0.0, 1.0, edge_distance >= 0.0);
    if stellar_footprint > 0.00001 {
        edge_coverage = smoothstep(-stellar_footprint, stellar_footprint, edge_distance);
    }

    let radial_fraction = clamp((ring_radius - inner_radius) / ring_width, 0.0, 1.0);
    let density = ring_radial_profile(radial_fraction, ring.profile.y, ring.seed.xy).x;
    let radial_footprint = max(stellar_footprint / ring_width, 0.00001);
    let gap_density = ring_gap_density(radial_fraction, radial_footprint, ring.gaps);
    let optical_depth = max(ring.profile.x * density * gap_density, 0.0);
    let transmission = exp(-optical_depth / max(abs(plane_cosine), 0.075));
    return 1.0 - edge_coverage * (1.0 - transmission);
}

fn evaluate_stellar_shadow_visibility(
    shadows: StellarShadowUniform,
    display_position: vec3<f32>,
) -> f32 {
    let receiver_radius = shadows.receiver_center_radius.w;
    if receiver_radius <= 0.0001 || shadows.star_weights.w <= 0.0 {
        return 1.0;
    }
    let surface_position =
        (display_position - shadows.receiver_center_radius.xyz) / receiver_radius;
    var visibility = 0.0;
    var total_weight = 0.0;
    for (var source_index = 0u; source_index < 3u; source_index += 1u) {
        let weight = shadows.star_weights[source_index];
        if weight > 0.0 {
            let star = shadows.star_offsets[source_index];
            var source_visibility = 1.0;
            for (var blocker_index = 0u; blocker_index < 4u; blocker_index += 1u) {
                if blocker_index < shadows.sphere_counts[source_index] {
                    source_visibility *= stellar_sphere_shadow_visibility(
                        surface_position,
                        star,
                        shadows.sphere_blockers[source_index * 4u + blocker_index],
                    );
                }
            }
            for (var ring_index = 0u; ring_index < 2u; ring_index += 1u) {
                if ring_index < shadows.ring_counts[source_index] {
                    source_visibility *= stellar_ring_shadow_visibility(
                        surface_position,
                        star,
                        shadows.ring_blockers[source_index * 2u + ring_index],
                    );
                }
            }
            visibility += weight * source_visibility;
            total_weight += weight;
        }
    }
    return select(1.0, visibility / max(total_weight, 0.0001), total_weight > 0.0);
}
