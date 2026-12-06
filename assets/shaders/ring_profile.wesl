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
    var density = 1.0;
    for (var gap_index = 0u; gap_index < 4u; gap_index += 1u) {
        let gap = gaps[gap_index];
        if gap.w > 0.5 {
            let gap_start = 1.0 - smoothstep(
                gap.x - radial_footprint,
                gap.x + radial_footprint,
                radial_fraction,
            );
            let gap_end = smoothstep(
                gap.y - radial_footprint,
                gap.y + radial_footprint,
                radial_fraction,
            );
            density = mix(density, gap.z, gap_start * gap_end);
        }
    }
    return density;
}
