use bevy::math::{Quat, Vec3};

use super::minor_body_shape_noise::{hash_lattice, hash_unit, value_noise};

const FAMILY_SALT: u64 = 0x7f4a_7c15_9e37_79b9;
const AXIS_SALT: u64 = 0x243f_6a88_85a3_08d3;
const ROTATION_SALT: u64 = 0x1319_8a2e_0370_7344;
const LOBE_SALT: u64 = 0xa409_3822_299f_31d0;
const RIDGE_SALT: u64 = 0x082e_fa98_ec4e_6c89;
const DENT_A_SALT: u64 = 0x4528_21e6_38d0_1377;
const DENT_B_SALT: u64 = 0xbe54_66cf_34e9_0c6c;
const FACET_SALT: u64 = 0xc0ac_29b7_c97c_50dd;
const FACET_PLANE_COUNT: usize = 20;

#[derive(Clone, Copy)]
pub(in crate::presentation) struct MinorBodyShapeTuning {
    pub(in crate::presentation) family_weights: [f32; 5],
    pub(in crate::presentation) axis_scale_range: [f32; 2],
    pub(in crate::presentation) noise_frequencies: [f32; 3],
    pub(in crate::presentation) noise_amplitudes: [f32; 3],
    pub(in crate::presentation) radial_bounds: [f32; 2],
    pub(in crate::presentation) lobe_strength_range: [f32; 2],
    pub(in crate::presentation) dent_depth_range: [f32; 2],
    pub(in crate::presentation) dent_angular_radius_rad_range: [f32; 2],
    pub(in crate::presentation) ridge_height_range: [f32; 2],
    pub(in crate::presentation) ridge_width_rad_range: [f32; 2],
    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) facet_plane_count: usize,
    pub(in crate::presentation) facet_plane_offset_range: [f32; 2],
}

pub(in crate::presentation) const MINOR_BODY_SHAPE_TUNING: MinorBodyShapeTuning =
    MinorBodyShapeTuning {
        // Triaxial, bilobate, impact-sculpted, faceted, and ridged outcomes.
        family_weights: [0.18, 0.24, 0.24, 0.16, 0.18],
        axis_scale_range: [0.58, 1.55],
        noise_frequencies: [2.7, 6.3, 13.1],
        noise_amplitudes: [0.10, 0.045, 0.015],
        radial_bounds: [0.62, 1.42],
        lobe_strength_range: [0.28, 0.42],
        dent_depth_range: [0.18, 0.29],
        dent_angular_radius_rad_range: [0.48, 0.86],
        ridge_height_range: [0.22, 0.38],
        ridge_width_rad_range: [0.09, 0.16],
        #[cfg(feature = "dev-control")]
        facet_plane_count: FACET_PLANE_COUNT,
        facet_plane_offset_range: [0.84, 1.04],
    };

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Morphology {
    Triaxial,
    Bilobate,
    ImpactSculpted,
    Faceted,
    EquatorialRidge,
}

impl Morphology {
    fn from_seed(seed: u64) -> Self {
        let selection = hash_unit(seed ^ FAMILY_SALT);
        let [triaxial, bilobate, impacted, faceted, _ridge] =
            MINOR_BODY_SHAPE_TUNING.family_weights;
        if selection < triaxial {
            Self::Triaxial
        } else if selection < triaxial + bilobate {
            Self::Bilobate
        } else if selection < triaxial + bilobate + impacted {
            Self::ImpactSculpted
        } else if selection < triaxial + bilobate + impacted + faceted {
            Self::Faceted
        } else {
            Self::EquatorialRidge
        }
    }

    #[cfg(feature = "dev-control")]
    const fn name(self) -> &'static str {
        match self {
            Self::Triaxial => "triaxial",
            Self::Bilobate => "bilobate",
            Self::ImpactSculpted => "impact-sculpted",
            Self::Faceted => "faceted",
            Self::EquatorialRidge => "equatorial-ridge",
        }
    }
}

#[derive(Clone, Copy)]
struct Crater {
    direction: Vec3,
    chord_radius: f32,
    depth: f32,
    rim_height: f32,
}

impl Crater {
    fn displacement(self, direction: Vec3) -> f32 {
        let chord_distance = (2.0 * (1.0 - direction.dot(self.direction).clamp(-1.0, 1.0)))
            .max(0.0)
            .sqrt();
        let across = chord_distance / self.chord_radius;
        if across >= 1.0 {
            return 0.0;
        }
        let bowl = 1.0 - across * across;
        let rim_distance = (across - 0.84) / 0.12;
        let rim = (-rim_distance * rim_distance).exp() * self.rim_height;
        -self.depth * bowl * bowl + rim
    }
}

#[derive(Clone, Copy)]
struct FacetPlane {
    normal: Vec3,
    offset: f32,
}

impl FacetPlane {
    const EMPTY: Self = Self {
        normal: Vec3::Z,
        offset: 1.0,
    };
}

pub(super) struct MinorBodyShapeProfile {
    seed: u64,
    morphology: Morphology,
    axes: Vec3,
    orientation: Quat,
    lobe_axis: Vec3,
    lobe_strength: f32,
    lobe_asymmetry: f32,
    craters: [Crater; 2],
    ridge_axis: Vec3,
    ridge_height: f32,
    ridge_width_sine: f32,
    facet_planes: [FacetPlane; FACET_PLANE_COUNT],
}

impl MinorBodyShapeProfile {
    pub(super) fn new(seed: u64) -> Self {
        let morphology = Morphology::from_seed(seed);
        let mut profile = Self {
            seed,
            morphology,
            axes: sample_axes(seed),
            orientation: sample_orientation(seed),
            lobe_axis: random_direction(seed, LOBE_SALT),
            lobe_strength: sample_range(seed, 0x51, MINOR_BODY_SHAPE_TUNING.lobe_strength_range),
            lobe_asymmetry: sample_range(seed, 0x52, [0.02, 0.08]),
            craters: [
                sample_crater(seed, DENT_A_SALT),
                sample_crater(seed, DENT_B_SALT),
            ],
            ridge_axis: random_direction(seed, RIDGE_SALT),
            ridge_height: sample_range(seed, 0x53, MINOR_BODY_SHAPE_TUNING.ridge_height_range),
            ridge_width_sine: sample_range(
                seed,
                0x54,
                MINOR_BODY_SHAPE_TUNING.ridge_width_rad_range,
            )
            .sin(),
            facet_planes: [FacetPlane::EMPTY; FACET_PLANE_COUNT],
        };
        profile.sample_facet_planes();
        profile
    }

    pub(super) fn point(&self, direction: Vec3) -> Vec3 {
        let local_direction = self.orientation.inverse() * direction.normalize_or_zero();
        let radial = self.radial(local_direction);
        self.orientation * (local_direction * self.axes * radial)
    }

    pub(super) fn sample(&self, direction: Vec3) -> super::minor_body_shape::ShapeSample {
        let direction = direction.normalize_or_zero();
        let point = self.point(direction);
        let reference = if direction.z.abs() < 0.9 {
            Vec3::Z
        } else {
            Vec3::X
        };
        let tangent_u = direction.cross(reference).normalize_or_zero();
        let tangent_v = direction.cross(tangent_u).normalize_or_zero();
        const NORMAL_STEP: f32 = 0.004;
        let point_u = self.point((direction + tangent_u * NORMAL_STEP).normalize());
        let point_v = self.point((direction + tangent_v * NORMAL_STEP).normalize());
        let mut normal = (point_u - point).cross(point_v - point).normalize_or_zero();
        if normal.dot(point) < 0.0 {
            normal = -normal;
        }
        super::minor_body_shape::ShapeSample { point, normal }
    }

    #[cfg(feature = "dev-control")]
    pub(super) fn feature_axis_body_local(&self) -> Vec3 {
        let axis = match self.morphology {
            Morphology::Triaxial => Vec3::X,
            Morphology::Bilobate => self.lobe_axis,
            Morphology::ImpactSculpted => self.craters[0].direction,
            Morphology::Faceted => self.facet_planes[0].normal,
            Morphology::EquatorialRidge => self.ridge_axis,
        };
        (self.orientation * axis).normalize_or_zero()
    }

    fn radial(&self, local_direction: Vec3) -> f32 {
        let broad = value_noise(
            local_direction * MINOR_BODY_SHAPE_TUNING.noise_frequencies[0],
            self.seed ^ 0x9e37_79b9_7f4a_7c15,
        );
        let mid = value_noise(
            local_direction * MINOR_BODY_SHAPE_TUNING.noise_frequencies[1],
            self.seed ^ 0xd1b5_4a32_d192_ed03,
        );
        let fine = value_noise(
            local_direction * MINOR_BODY_SHAPE_TUNING.noise_frequencies[2],
            self.seed ^ 0x94d0_49bb_1331_11eb,
        );
        let noise = MINOR_BODY_SHAPE_TUNING.noise_amplitudes[0] * broad
            + MINOR_BODY_SHAPE_TUNING.noise_amplitudes[1] * mid
            + MINOR_BODY_SHAPE_TUNING.noise_amplitudes[2] * fine;

        let (family_displacement, shape_radius) = match self.morphology {
            Morphology::Triaxial => (0.0, 1.0),
            Morphology::Bilobate => {
                let axial = local_direction.dot(self.lobe_axis);
                let waist_and_lobes = self.lobe_strength * (1.5 * axial * axial - 0.5);
                let asymmetric_lobe = self.lobe_asymmetry * axial;
                (waist_and_lobes + asymmetric_lobe, 1.0)
            }
            Morphology::ImpactSculpted => (
                self.craters[0].displacement(local_direction)
                    + self.craters[1].displacement(local_direction),
                1.0,
            ),
            Morphology::Faceted => (0.0, self.facet_radius(local_direction)),
            Morphology::EquatorialRidge => {
                let latitude = local_direction.dot(self.ridge_axis);
                let width_fraction = latitude / self.ridge_width_sine;
                let ring_profile = (-0.5 * width_fraction * width_fraction).exp();
                let unevenness =
                    value_noise(local_direction * 3.2, self.seed ^ 0x6a09_e667_f3bc_c909);
                let height = self.ridge_height * ring_profile * (0.84 + 0.16 * unevenness);
                (height, 1.0)
            }
        };
        (shape_radius + family_displacement + noise).clamp(
            MINOR_BODY_SHAPE_TUNING.radial_bounds[0],
            MINOR_BODY_SHAPE_TUNING.radial_bounds[1],
        )
    }

    fn sample_facet_planes(&mut self) {
        if self.morphology != Morphology::Faceted {
            return;
        }
        for (index, plane) in self
            .facet_planes
            .iter_mut()
            .enumerate()
            .take(FACET_PLANE_COUNT)
        {
            let salt = FACET_SALT.wrapping_add((index as u64).wrapping_mul(0x9e37_79b9));
            *plane = FacetPlane {
                normal: random_direction(self.seed, salt),
                offset: sample_range(
                    self.seed,
                    salt ^ 0x3c6e_f372_fe94_f82b,
                    MINOR_BODY_SHAPE_TUNING.facet_plane_offset_range,
                ),
            };
        }
    }

    fn facet_radius(&self, direction: Vec3) -> f32 {
        let mut closest_radius = f32::INFINITY;
        for plane in &self.facet_planes {
            let incidence = direction.dot(plane.normal);
            if incidence > 1.0e-4 {
                let radius = plane.offset / incidence;
                if radius < closest_radius {
                    closest_radius = radius;
                }
            }
        }
        closest_radius
    }
}

#[cfg(feature = "dev-control")]
pub(super) fn morphology_name(seed: u64) -> &'static str {
    Morphology::from_seed(seed).name()
}

fn sample_axes(seed: u64) -> Vec3 {
    let [minimum, maximum] = MINOR_BODY_SHAPE_TUNING.axis_scale_range;
    let mut raw = Vec3::new(
        minimum + hash_unit(seed ^ AXIS_SALT) * (maximum - minimum),
        minimum + hash_unit(seed ^ AXIS_SALT.rotate_left(21)) * (maximum - minimum),
        minimum + hash_unit(seed ^ AXIS_SALT.rotate_left(43)) * (maximum - minimum),
    );
    let mut components = [raw.x, raw.y, raw.z];
    components.sort_by(f32::total_cmp);
    components[0] = components[0].min(0.82);
    components[2] = components[2].max(1.18);
    raw = Vec3::from_array(components);
    raw / (raw.x * raw.y * raw.z).cbrt()
}

#[cfg(feature = "dev-control")]
pub(super) fn axis_scales(seed: u64) -> [f32; 3] {
    let axes = sample_axes(seed);
    [axes.x, axes.y, axes.z]
}

#[cfg(feature = "dev-control")]
pub(super) fn feature_axis_body_local(seed: u64) -> [f32; 3] {
    MinorBodyShapeProfile::new(seed)
        .feature_axis_body_local()
        .to_array()
}

fn sample_orientation(seed: u64) -> Quat {
    let yaw = hash_unit(seed ^ ROTATION_SALT) * std::f32::consts::TAU;
    let pitch = (hash_unit(seed ^ ROTATION_SALT.rotate_left(17)) - 0.5) * std::f32::consts::PI;
    let roll = hash_unit(seed ^ ROTATION_SALT.rotate_left(37)) * std::f32::consts::TAU;
    Quat::from_rotation_z(yaw) * Quat::from_rotation_y(pitch) * Quat::from_rotation_x(roll)
}

fn random_direction(seed: u64, salt: u64) -> Vec3 {
    let z = hash_lattice(0, 0, 0, seed ^ salt).clamp(-1.0, 1.0);
    let azimuth = hash_unit(seed ^ salt.rotate_left(29)) * std::f32::consts::TAU;
    let horizontal = (1.0 - z * z).sqrt();
    Vec3::new(horizontal * azimuth.cos(), horizontal * azimuth.sin(), z)
}

fn sample_crater(seed: u64, salt: u64) -> Crater {
    let angle = sample_range(
        seed,
        salt ^ 0x3c6e_f372_fe94_f82b,
        MINOR_BODY_SHAPE_TUNING.dent_angular_radius_rad_range,
    );
    Crater {
        direction: random_direction(seed, salt),
        chord_radius: 2.0 * (angle * 0.5).sin(),
        depth: sample_range(
            seed,
            salt ^ 0xa54f_f53a_5f1d_36f1,
            MINOR_BODY_SHAPE_TUNING.dent_depth_range,
        ),
        rim_height: sample_range(seed, salt ^ 0x510e_527f_ade6_82d1, [0.025, 0.055]),
    }
}

fn sample_range(seed: u64, salt: u64, range: [f32; 2]) -> f32 {
    range[0] + hash_unit(seed ^ salt) * (range[1] - range[0])
}

#[cfg(test)]
mod tests {
    use super::super::minor_body_interaction_envelope::{
        contains_point, fit_spin_invariant_envelope,
    };
    use super::*;

    #[test]
    fn seeded_profiles_reconstruct_identical_points_and_normals() {
        let direction = Vec3::new(0.37, -0.52, 0.77).normalize();
        let first = MinorBodyShapeProfile::new(42).sample(direction);
        let second = MinorBodyShapeProfile::new(42).sample(direction);

        assert_eq!(first.point, second.point);
        assert_eq!(first.normal, second.normal);
    }

    #[test]
    fn family_selection_covers_the_full_shape_family() {
        let families = (0..256)
            .map(Morphology::from_seed)
            .collect::<std::collections::HashSet<_>>();

        assert_eq!(families.len(), 5);
    }

    #[test]
    fn generated_profiles_stay_finite_and_have_visible_shape_spread() {
        let directions = [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ];
        let mut largest_axis_ratio = 1.0_f32;
        for seed in 0..128 {
            let profile = MinorBodyShapeProfile::new(seed);
            let mut extents = Vec3::ZERO;
            for direction in directions {
                let point = profile.sample(direction).point;
                assert!(point.is_finite());
                extents = extents.max(point.abs());
            }
            let smallest = extents.min_element();
            if smallest > 0.0 {
                largest_axis_ratio = largest_axis_ratio.max(extents.max_element() / smallest);
            }
        }

        assert!(
            largest_axis_ratio > 1.5,
            "axis ratio was {largest_axis_ratio}"
        );
    }

    #[test]
    fn surface_normals_are_finite_and_unit_length() {
        for seed in 0..64 {
            let profile = MinorBodyShapeProfile::new(seed);
            for direction in [
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(1.0, 1.0, 1.0).normalize(),
            ] {
                let normal = profile.sample(direction).normal;
                assert!(normal.is_finite());
                assert!((normal.length() - 1.0).abs() < 1.0e-5);
            }
        }
    }

    #[test]
    fn every_profile_has_a_broad_volume_preserving_axis_spread() {
        for seed in 0..256 {
            let axes = sample_axes(seed);
            let mut values = axes.to_array();
            values.sort_by(f32::total_cmp);
            let ratio = values[2] / values[0];
            let volume_scale = axes.x * axes.y * axes.z;

            assert!(ratio >= 1.43, "seed {seed} only had axis ratio {ratio}");
            assert!(
                (volume_scale - 1.0).abs() < 1.0e-5,
                "seed {seed} changed normalized volume scale to {volume_scale}"
            );
        }
    }

    #[test]
    fn spin_invariant_envelope_contains_each_shape_family_over_a_full_spin() {
        let families = [
            Morphology::Triaxial,
            Morphology::Bilobate,
            Morphology::ImpactSculpted,
            Morphology::Faceted,
            Morphology::EquatorialRidge,
        ];
        for family in families {
            let seed = (0..256)
                .find(|seed| Morphology::from_seed(*seed) == family)
                .expect("the deterministic seed range covers every morphology");
            let profile = MinorBodyShapeProfile::new(seed);
            let fitted_points = fibonacci_surface_points(&profile, 2_048);
            let envelope = fit_spin_invariant_envelope(fitted_points)
                .expect("a generated profile produces a finite interaction envelope");

            for point in fibonacci_surface_points(&profile, 4_096) {
                for spin_step in 0..16 {
                    let phase = std::f32::consts::TAU * spin_step as f32 / 16.0;
                    let rotated = bevy::math::Quat::from_rotation_z(phase) * point;
                    assert!(
                        contains_point(envelope, rotated),
                        "{family:?} seed {seed} escaped at spin phase {phase}"
                    );
                }
            }
        }
    }

    fn fibonacci_surface_points(profile: &MinorBodyShapeProfile, count: usize) -> Vec<Vec3> {
        let golden_angle = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
        (0..count)
            .map(|index| {
                let fraction = (index as f32 + 0.5) / count as f32;
                let z = 1.0 - 2.0 * fraction;
                let radial = (1.0 - z * z).sqrt();
                let azimuth = golden_angle * index as f32;
                let direction = Vec3::new(radial * azimuth.cos(), radial * azimuth.sin(), z);
                profile.point(direction)
            })
            .collect()
    }
}
