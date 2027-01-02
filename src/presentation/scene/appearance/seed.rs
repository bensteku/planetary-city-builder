use crate::universe::{BodyId, BodyPath};

pub(in crate::presentation::scene::appearance) fn surface_seed(
    system_seed: u64,
    body_id: BodyId,
    seed_domain_id: u32,
) -> u64 {
    let path_key = match body_id.path {
        BodyPath::Star => 0x11,
        BodyPath::StarCompanion { index } => 0x20 | u64::from(index),
        BodyPath::Planet { index } => 0x30 | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => 0x40 | (u64::from(planet_index) << 8) | u64::from(moon_index),
        BodyPath::MinorMoon {
            planet_index,
            minor_index,
        } => 0x50 | (u64::from(planet_index) << 16) | u64::from(minor_index),
    };
    mix_seed(
        system_seed
            ^ body_id.system.0.rotate_left(19)
            ^ path_key.rotate_left(37)
            ^ u64::from(seed_domain_id).rotate_left(53),
    )
}

pub(in crate::presentation::scene::appearance) fn mix_seed(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

pub(in crate::presentation::scene::appearance) struct AppearanceRandom(
    pub(in crate::presentation::scene::appearance) u64,
);

impl AppearanceRandom {
    pub(in crate::presentation::scene::appearance) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix_seed(self.0)
    }

    pub(in crate::presentation::scene::appearance) fn range_f32(
        &mut self,
        minimum: f32,
        maximum: f32,
    ) -> f32 {
        let unit = (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32;
        minimum + (maximum - minimum) * unit
    }
}
