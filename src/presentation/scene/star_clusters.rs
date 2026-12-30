use super::{
    screen_space_cues::{DistantCueInputs, SyntheticStarPointMapping, fixture_star_point_input},
    starfield_dust::{DustCloudMask, transmission},
    starfield_view::StarfieldViewConfig,
};
mod profiles;

use self::profiles::{CLUSTER_PROFILES, ClusterProfile};
use crate::starfield::{StarfieldFixture, StarfieldOffsetM};
use bevy::prelude::Vec3;

/// Adds deterministic, irregular point populations through the common background-star renderer.
pub(super) fn append_cluster_point_sources(
    starfield_view: &StarfieldViewConfig,
    view_input: crate::starfield::StarfieldViewInput,
    camera_position: Vec3,
    proxy_depth: f32,
    mapping: SyntheticStarPointMapping,
    dust_masks: &[Option<DustCloudMask>; 2],
    distant_inputs: &mut DistantCueInputs,
) -> usize {
    let mut added = 0;
    for profile in CLUSTER_PROFILES {
        let Some((view_input, fixture)) =
            starfield_view.fixture_for_view_at(profile.id, view_input)
        else {
            continue;
        };
        for member_index in 0..profile.member_count {
            let member = sample_member(profile, member_index);
            added += usize::from(push_member(
                fixture,
                view_input,
                member,
                profile.magnitude_offset_g,
                camera_position,
                proxy_depth,
                mapping,
                dust_masks,
                distant_inputs,
            ));
        }
    }
    added
}

#[derive(Clone, Copy)]
struct ClusterMember {
    east_arcmin: f64,
    north_arcmin: f64,
    magnitude_g: f64,
    bp_rp: f64,
}

fn sample_member(profile: ClusterProfile, index: usize) -> ClusterMember {
    let radius_sample = deterministic_unit(profile.seed, index, 0).powf(profile.radial_exponent);
    let angle = std::f64::consts::TAU * deterministic_unit(profile.seed, index, 1);
    let brightness_sample = deterministic_unit(profile.seed, index, 2).sqrt();
    let color_sample = deterministic_unit(profile.seed, index, 3);
    ClusterMember {
        east_arcmin: profile.major_radius_arcmin * radius_sample * angle.cos(),
        north_arcmin: profile.minor_radius_arcmin * radius_sample * angle.sin(),
        magnitude_g: profile.magnitude_min_g + profile.magnitude_range_g * brightness_sample,
        bp_rp: profile.bp_rp_min + profile.bp_rp_range * color_sample,
    }
}

fn deterministic_unit(seed: u64, index: usize, stream: u64) -> f64 {
    let mut value = seed
        .wrapping_add((index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        .wrapping_add((stream + 1).wrapping_mul(0xd1b5_4a32_d192_ed03));
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 11) as f64 / (1_u64 << 53) as f64
}

#[allow(clippy::too_many_arguments)]
fn push_member(
    fixture: StarfieldFixture,
    view_input: crate::starfield::StarfieldViewInput,
    member: ClusterMember,
    presentation_magnitude_offset: f64,
    camera_position: Vec3,
    proxy_depth: f32,
    mapping: SyntheticStarPointMapping,
    dust_masks: &[Option<DustCloudMask>; 2],
    distant_inputs: &mut DistantCueInputs,
) -> bool {
    let offset = fixture
        .position_m
        .offset_from(view_input.observer_position_m);
    let Some(distance_m) = offset.length_m() else {
        return false;
    };
    if distance_m <= 0.0 {
        return false;
    }
    let center = StarfieldOffsetM::new(
        offset.x_m / distance_m,
        offset.y_m / distance_m,
        offset.z_m / distance_m,
    );
    let longitude = center.y_m.atan2(center.x_m);
    let latitude = center.z_m.clamp(-1.0, 1.0).asin();
    let east = StarfieldOffsetM::new(-longitude.sin(), longitude.cos(), 0.0);
    let north = StarfieldOffsetM::new(
        -latitude.sin() * longitude.cos(),
        -latitude.sin() * longitude.sin(),
        latitude.cos(),
    );
    let east_angle = (member.east_arcmin / 60.0).to_radians();
    let north_angle = (member.north_arcmin / 60.0).to_radians();
    let direction_starfield = add_scaled(
        add_scaled(center, scale(east, east_angle.tan())),
        scale(north, north_angle.tan()),
    );
    let Some(direction_system) = view_input
        .system_to_starfield_rotation
        .starfield_to_system(direction_starfield)
    else {
        return false;
    };
    let Some(direction_system_length) = direction_system.length_m() else {
        return false;
    };
    if direction_system_length <= 0.0 {
        return false;
    }
    let direction_system = Vec3::new(
        (direction_system.x_m / direction_system_length) as f32,
        (direction_system.y_m / direction_system_length) as f32,
        (direction_system.z_m / direction_system_length) as f32,
    );
    let world_position = camera_position + direction_system * proxy_depth;
    let Some(mut input) = fixture_star_point_input(
        fixture.id,
        world_position,
        member.magnitude_g + presentation_magnitude_offset,
        member.bp_rp,
        mapping,
    ) else {
        return false;
    };
    input.linear_intensity *= transmission(dust_masks, direction_starfield, distance_m);
    distant_inputs.push(input)
}

fn scale(vector: StarfieldOffsetM, factor: f64) -> StarfieldOffsetM {
    StarfieldOffsetM::new(
        vector.x_m * factor,
        vector.y_m * factor,
        vector.z_m * factor,
    )
}

fn add_scaled(left: StarfieldOffsetM, right: StarfieldOffsetM) -> StarfieldOffsetM {
    StarfieldOffsetM::new(
        left.x_m + right.x_m,
        left.y_m + right.y_m,
        left.z_m + right.z_m,
    )
}
