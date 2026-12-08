use bevy::math::Vec3;

pub(super) fn value_noise(point: Vec3, seed: u64) -> f32 {
    let cell = point.floor().as_ivec3();
    let fraction = point - cell.as_vec3();
    let smooth = fraction * fraction * (Vec3::splat(3.0) - 2.0 * fraction);
    let mut layers = [0.0_f32; 8];
    for z in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                layers[(z * 2 + y) * 2 + x] = hash_lattice(
                    cell.x + x as i32,
                    cell.y + y as i32,
                    cell.z + z as i32,
                    seed,
                );
            }
        }
    }
    let x00 = lerp(layers[0], layers[1], smooth.x);
    let x10 = lerp(layers[2], layers[3], smooth.x);
    let x01 = lerp(layers[4], layers[5], smooth.x);
    let x11 = lerp(layers[6], layers[7], smooth.x);
    lerp(lerp(x00, x10, smooth.y), lerp(x01, x11, smooth.y), smooth.z)
}

pub(super) fn hash_lattice(x: i32, y: i32, z: i32, seed: u64) -> f32 {
    let mut value = seed
        ^ (x as u32 as u64).wrapping_mul(0x9e37_79b1)
        ^ (y as u32 as u64).wrapping_mul(0x85eb_ca77)
        ^ (z as u32 as u64).wrapping_mul(0xc2b2_ae3d);
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 40) as f32 / 8_388_607.5 - 1.0
}

pub(super) fn hash_unit(seed: u64) -> f32 {
    hash_lattice(0, 0, 0, seed) * 0.5 + 0.5
}

pub(super) fn lerp(first: f32, second: f32, amount: f32) -> f32 {
    first + (second - first) * amount
}
