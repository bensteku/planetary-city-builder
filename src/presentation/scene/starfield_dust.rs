use crate::starfield::{
    StarfieldFixture, StarfieldFixtureId, StarfieldOffsetM, StarfieldViewInput,
};

const MASK_DEFINITIONS: [DustMaskDefinition; 2] = [
    DustMaskDefinition {
        id: StarfieldFixtureId::Coalsack,
        major_radius_deg: 3.5,
        minor_radius_deg: 2.5,
        position_angle_deg: 18.0,
        opacity: 0.52,
        morphology: DustMorphology::Cloud,
    },
    DustMaskDefinition {
        id: StarfieldFixtureId::GreatRift,
        major_radius_deg: 45.0,
        minor_radius_deg: 5.0,
        position_angle_deg: 0.0,
        opacity: 0.42,
        morphology: DustMorphology::Rift,
    },
];

#[derive(Clone, Copy)]
pub(super) struct DustCloudMask {
    center_starfield: StarfieldOffsetM,
    foreground_distance_m: f64,
    major_axis_starfield: StarfieldOffsetM,
    minor_axis_starfield: StarfieldOffsetM,
    major_radius_rad: f64,
    minor_radius_rad: f64,
    opacity: f32,
    morphology: DustMorphology,
}

#[derive(Clone, Copy)]
enum DustMorphology {
    Cloud,
    Rift,
}

#[derive(Clone, Copy)]
struct DustMaskDefinition {
    id: StarfieldFixtureId,
    major_radius_deg: f64,
    minor_radius_deg: f64,
    position_angle_deg: f64,
    opacity: f32,
    morphology: DustMorphology,
}

pub(super) fn masks_for_view(
    fixtures: &[StarfieldFixture],
    view_input: StarfieldViewInput,
) -> [Option<DustCloudMask>; 2] {
    std::array::from_fn(|index| {
        let definition = MASK_DEFINITIONS[index];
        let fixture = fixtures
            .iter()
            .find(|fixture| fixture.id == definition.id)?;
        let offset = fixture
            .position_m
            .offset_from(view_input.observer_position_m);
        let distance_m = offset.length_m()?;
        if distance_m <= 0.0 {
            return None;
        }
        let center_starfield = StarfieldOffsetM::new(
            offset.x_m / distance_m,
            offset.y_m / distance_m,
            offset.z_m / distance_m,
        );
        let longitude = center_starfield.y_m.atan2(center_starfield.x_m);
        let latitude = center_starfield.z_m.clamp(-1.0, 1.0).asin();
        let east = StarfieldOffsetM::new(-longitude.sin(), longitude.cos(), 0.0);
        let north = StarfieldOffsetM::new(
            -latitude.sin() * longitude.cos(),
            -latitude.sin() * longitude.sin(),
            latitude.cos(),
        );
        let position_angle = definition.position_angle_deg.to_radians();
        let major_axis_starfield = add_scaled(
            scale(east, position_angle.cos()),
            scale(north, position_angle.sin()),
        );
        let minor_axis_starfield = add_scaled(
            scale(east, -position_angle.sin()),
            scale(north, position_angle.cos()),
        );
        Some(DustCloudMask {
            center_starfield,
            foreground_distance_m: distance_m,
            major_axis_starfield,
            minor_axis_starfield,
            major_radius_rad: definition.major_radius_deg.to_radians(),
            minor_radius_rad: definition.minor_radius_deg.to_radians(),
            opacity: definition.opacity,
            morphology: definition.morphology,
        })
    })
}

/// Attenuation for a source in the fixed Galactic frame. Foreground stars remain unobscured.
pub(super) fn transmission(
    masks: &[Option<DustCloudMask>; 2],
    direction_starfield: StarfieldOffsetM,
    source_distance_m: f64,
) -> f32 {
    masks.iter().flatten().fold(1.0, |remaining, mask| {
        if source_distance_m <= mask.foreground_distance_m {
            remaining
        } else {
            remaining * (1.0 - mask.opacity * coverage(*mask, direction_starfield))
        }
    })
}

fn coverage(mask: DustCloudMask, direction: StarfieldOffsetM) -> f32 {
    let Some(direction_length) = direction.length_m() else {
        return 0.0;
    };
    if direction_length <= 0.0 {
        return 0.0;
    }
    let direction = StarfieldOffsetM::new(
        direction.x_m / direction_length,
        direction.y_m / direction_length,
        direction.z_m / direction_length,
    );
    let center_dot = dot(direction, mask.center_starfield).clamp(-1.0, 1.0);
    if center_dot < 0.0 {
        return 0.0;
    }
    let sin_angle = (1.0 - center_dot * center_dot).max(0.0).sqrt();
    let angle = center_dot.acos();
    let tangent_scale = if sin_angle > 1.0e-8 {
        angle / sin_angle
    } else {
        1.0
    };
    let tangent = add_scaled(direction, scale(mask.center_starfield, -center_dot));
    let major = dot(tangent, mask.major_axis_starfield) * tangent_scale / mask.major_radius_rad;
    let minor = dot(tangent, mask.minor_axis_starfield) * tangent_scale / mask.minor_radius_rad;
    match mask.morphology {
        DustMorphology::Cloud => cloud_coverage(major, minor),
        DustMorphology::Rift => rift_coverage(major, minor),
    }
}

fn cloud_coverage(major: f64, minor: f64) -> f32 {
    let radius = major.hypot(minor);
    let angle = minor.atan2(major);
    let irregular_edge = 1.0
        + 0.075 * (4.0 * angle + 0.5).sin()
        + 0.045 * (7.0 * angle - 1.2).cos()
        + 0.025 * (11.0 * angle + 2.1).sin();
    let edge = irregular_edge.max(0.82);
    let fade = 1.0 - smootherstep(edge * 0.14, edge * 2.0, radius);
    let ribs = 0.97 + 0.03 * (2.1 * major + 0.8 * (minor * 1.1).sin()).cos();
    (fade * ribs).clamp(0.0, 1.0) as f32
}

fn rift_coverage(major: f64, minor: f64) -> f32 {
    let end_fade = 1.0 - smootherstep(0.56, 1.34, major.abs());
    let centerline = 0.15 * (2.7 * major + 0.3).sin() + 0.045 * major * major;
    let varying_width = 0.72 + 0.16 * (2.1 * major - 0.4).sin();
    let across = (minor - centerline) / varying_width;
    let main_lane = (-0.5 * across * across).exp();
    let offset_lane = 0.28 * (-0.5 * ((across + 1.45) / 0.62).powi(2)).exp();
    let breaks = 0.72 + 0.28 * (2.3 * major + 0.55 * (3.4 * major).sin()).cos();
    ((main_lane + offset_lane) * end_fade * breaks).clamp(0.0, 1.0) as f32
}

fn smootherstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn dot(left: StarfieldOffsetM, right: StarfieldOffsetM) -> f64 {
    left.x_m * right.x_m + left.y_m * right.y_m + left.z_m * right.z_m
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
