fn ring_hash_u32(value: u32) -> u32 {
    var mixed = value;
    mixed = (mixed ^ (mixed >> 16u)) * 0x7feb352du;
    mixed = (mixed ^ (mixed >> 15u)) * 0x846ca68bu;
    return mixed ^ (mixed >> 16u);
}

fn ring_hash(cell: vec2<i32>, salt: u32, seed: vec2<u32>) -> f32 {
    var value = bitcast<u32>(cell.x) * 0x8da6b343u
        + bitcast<u32>(cell.y) * 0xd8163841u
        + seed.x;
    value = value ^ ring_hash_u32(seed.y + salt);
    value = ring_hash_u32(value + salt * 0x9e3779b9u);
    return f32(value & 0x00ffffffu) / 16777216.0;
}

fn ring_value_noise(point: vec2<f32>, salt: u32, seed: vec2<u32>) -> f32 {
    let lattice = vec2<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * (3.0 - 2.0 * fraction);
    let lower = mix(
        ring_hash(lattice, salt, seed),
        ring_hash(lattice + vec2<i32>(1, 0), salt, seed),
        fade.x,
    );
    let upper = mix(
        ring_hash(lattice + vec2<i32>(0, 1), salt, seed),
        ring_hash(lattice + vec2<i32>(1, 1), salt, seed),
        fade.x,
    );
    return mix(lower, upper, fade.y);
}

fn ring_radial_profile(radial_fraction: f32, inner_fraction: f32, seed: vec2<u32>) -> vec4<f32> {
    let broad_coordinate = radial_fraction * (6.0 + f32(seed.x % 4u));
    let broad_filter = 1.0 - smoothstep(0.8, 1.8, abs(fwidth(broad_coordinate)));
    let broad_noise = ring_value_noise(
        vec2<f32>(broad_coordinate, 0.0),
        0x31a7d915u,
        seed,
    );
    let broad_density = mix(1.0, 0.55 + broad_noise * 0.90, broad_filter);

    let fine_coordinate = radial_fraction * 24.0;
    let fine_filter = 1.0 - smoothstep(0.65, 1.55, abs(fwidth(fine_coordinate)));
    let fine_noise = ring_value_noise(vec2<f32>(fine_coordinate, 0.0), 0x713bcac5u, seed);
    let fine_density = mix(1.0, 0.82 + fine_noise * 0.36, fine_filter);

    var ringlet_density = 1.0;
    let annulus_width = max(1.0 - inner_fraction, 0.0);
    let wide_annulus = smoothstep(0.18, 0.55, annulus_width);
    let count_variation = ring_hash(vec2<i32>(9, 97), 0x6a09e667u, seed);
    let ringlet_count = u32(clamp(
        round(mix(11.0, 7.0, wide_annulus) + (count_variation - 0.5) * 2.0),
        6.0,
        12.0,
    ));
    let radial_footprint = max(fwidth(radial_fraction), 0.00001);
    for (var ringlet_index = 0u; ringlet_index < 12u; ringlet_index += 1u) {
        if ringlet_index < ringlet_count {
            let index = i32(ringlet_index);
            let ringlet_hash = ring_hash(vec2<i32>(index, 53), 0x92b61c8du, seed);
            if ringlet_hash > 0.24 {
                let spacing = 1.0 / f32(ringlet_count);
                let center = (f32(ringlet_index) + 0.5 + (ringlet_hash - 0.5) * 0.44) * spacing;
                let width_hash = ring_hash(vec2<i32>(index, 91), 0x4ab35fc1u, seed);
                let width = 0.004 + width_hash * 0.010;
                let distance = abs(radial_fraction - center);
                let coverage = 1.0 - smoothstep(
                    width,
                    width + radial_footprint,
                    distance,
                );
                let ringlet_filter = smoothstep(0.25, 1.0, width / radial_footprint);
                ringlet_density *= mix(1.0, 0.22, coverage * ringlet_filter);
            }
        }
    }

    return vec4<f32>(
        clamp(broad_density * fine_density * ringlet_density, 0.08, 1.9),
        broad_noise,
        fine_noise,
        ringlet_density,
    );
}

fn ring_gap_density(
    radial_fraction: f32,
    radial_footprint: f32,
    gaps: array<vec4<f32>, 4>,
) -> f32 {
    return ring_gap_density_impl(radial_fraction, radial_footprint, gaps, false);
}

// Particle sites need a narrower edge filter than the screen-filtered annulus:
// when a pixel footprint approaches a small gap's width, the two edge ramps
// overlap and make the gap sample look denser than its authored residual.
fn ring_particle_gap_density(
    radial_fraction: f32,
    radial_footprint: f32,
    gaps: array<vec4<f32>, 4>,
) -> f32 {
    return ring_gap_density_impl(radial_fraction, radial_footprint, gaps, true);
}

fn ring_gap_density_impl(
    radial_fraction: f32,
    radial_footprint: f32,
    gaps: array<vec4<f32>, 4>,
    cap_to_gap_width: bool,
) -> f32 {
    var density = 1.0;
    for (var gap_index = 0u; gap_index < 4u; gap_index += 1u) {
        let gap = gaps[gap_index];
        if gap.w > 0.5 {
            let gap_width = max(gap.y - gap.x, 0.00001);
            let footprint = select(
                radial_footprint,
                min(radial_footprint, gap_width * 0.125),
                cap_to_gap_width,
            );
            // Coverage rises after the gap's inner edge and falls at its outer edge.
            let gap_start = smoothstep(
                gap.x - footprint,
                gap.x + footprint,
                radial_fraction,
            );
            let gap_end = 1.0 - smoothstep(
                gap.y - footprint,
                gap.y + footprint,
                radial_fraction,
            );
            density = mix(density, gap.z, gap_start * gap_end);
        }
    }
    return density;
}

// Approximate the fraction of a radial pixel footprint covered by an interval.
// Filtering this coverage after nonlinear light attenuation preserves partial
// transmission through subpixel gaps instead of turning them into a solid band.
fn ring_interval_coverage(
    radial_fraction: f32,
    radial_footprint: f32,
    interval_start: f32,
    interval_end: f32,
) -> f32 {
    let footprint = max(radial_footprint, 0.000001);
    let pixel_start = radial_fraction - footprint * 0.5;
    let pixel_end = radial_fraction + footprint * 0.5;
    let overlap = max(
        0.0,
        min(pixel_end, interval_end) - max(pixel_start, interval_start),
    );
    return clamp(overlap / footprint, 0.0, 1.0);
}

fn ring_gap_transmission(
    radial_fraction: f32,
    radial_footprint: f32,
    optical_depth: f32,
    view_cosine: f32,
    gaps: array<vec4<f32>, 4>,
) -> f32 {
    let path_cosine = max(abs(view_cosine), 0.075);
    var transmission = exp(-optical_depth / path_cosine);
    for (var gap_index = 0u; gap_index < 4u; gap_index += 1u) {
        let gap = gaps[gap_index];
        if gap.w > 0.5 {
            let coverage = ring_interval_coverage(
                radial_fraction,
                radial_footprint,
                gap.x,
                gap.y,
            );
            let gap_transmission = exp(-optical_depth * gap.z / path_cosine);
            transmission = mix(transmission, gap_transmission, coverage);
        }
    }
    return transmission;
}

fn ring_shadow_filter_footprint(
    pixel_footprint: f32,
    gaps: array<vec4<f32>, 4>,
) -> f32 {
    let base_footprint = max(pixel_footprint, 0.000001);
    var narrowest_gap_pixels = 1000000.0;
    var has_gap = false;
    for (var gap_index = 0u; gap_index < 4u; gap_index += 1u) {
        let gap = gaps[gap_index];
        if gap.w > 0.5 {
            let gap_width = max(gap.y - gap.x, 0.0);
            narrowest_gap_pixels = min(narrowest_gap_pixels, gap_width / base_footprint);
            has_gap = true;
        }
    }
    if !has_gap {
        return base_footprint;
    }

    // Broaden unresolved shadow gaps by at most 1.75 screen pixels. The
    // continuous footprint blend retains resolved edges as the view zooms in.
    let unresolved = 1.0 - smoothstep(0.75, 2.5, narrowest_gap_pixels);
    return base_footprint * (1.0 + 0.75 * unresolved);
}

fn ring_host_shadow_visibility(
    ring_point_host_radii: vec3<f32>,
    star_offset_and_radius: vec4<f32>,
) -> f32 {
    let to_star = star_offset_and_radius.xyz - ring_point_host_radii;
    let star_distance = length(to_star);
    if star_distance <= 0.0001 {
        return 1.0;
    }

    let light_direction = to_star / star_distance;
    let closest_t = -dot(ring_point_host_radii, light_direction);
    if closest_t <= 0.0 || closest_t >= star_distance {
        return 1.0;
    }

    let closest_point = ring_point_host_radii + light_direction * closest_t;
    let separation = length(closest_point);
    let stellar_disc_radius = max(tan(star_offset_and_radius.w) * closest_t, 0.00001);

    // At the host's plane, the projected host and stellar discs have radii 1
    // and stellar_disc_radius. Compute the fraction of the stellar disc not
    // covered by the host; this gives a true umbra and a physically sized
    // finite-star penumbra for both moons and ring particles.
    if separation >= 1.0 + stellar_disc_radius {
        return 1.0;
    }
    if separation + stellar_disc_radius <= 1.0 {
        return 0.0;
    }
    if separation + 1.0 <= stellar_disc_radius {
        return 1.0 - 1.0 / (stellar_disc_radius * stellar_disc_radius);
    }

    let distance_squared = separation * separation;
    let star_radius_squared = stellar_disc_radius * stellar_disc_radius;
    let host_angle = acos(clamp(
        (distance_squared + 1.0 - star_radius_squared) / (2.0 * separation),
        -1.0,
        1.0,
    ));
    let star_angle = acos(clamp(
        (distance_squared + star_radius_squared - 1.0)
            / (2.0 * separation * stellar_disc_radius),
        -1.0,
        1.0,
    ));
    let overlap_radicand = max(
        (-separation + stellar_disc_radius + 1.0)
            * (separation + stellar_disc_radius - 1.0)
            * (separation - stellar_disc_radius + 1.0)
            * (separation + stellar_disc_radius + 1.0),
        0.0,
    );
    let overlap_area = star_radius_squared * star_angle + host_angle
        - 0.5 * sqrt(overlap_radicand);
    return clamp(1.0 - overlap_area / (3.14159265359 * star_radius_squared), 0.0, 1.0);
}

fn ring_two_sided_face_illumination(
    face_cosine: f32,
    transmission: f32,
    scatter_floor: f32,
) -> f32 {
    let bounded_transmission = clamp(transmission, 0.0, 1.0);
    let opposite_face_transfer = bounded_transmission
        + clamp(scatter_floor, 0.0, 1.0) * (1.0 - bounded_transmission);
    return max(face_cosine, 0.0) + max(-face_cosine, 0.0) * opposite_face_transfer;
}
