use super::super::constants::*;
use super::config::*;
use super::major_moons::MajorMoonGenerationSettings;
use super::profiles::{GenerationProfile, ProfileTendencies, profile_tendencies};
use super::resolve_orbits::{blend_planetary_orbit_settings, blend_stellar_orbit_settings};
use super::stellar_population::resolve_stellar_population;
use super::validation::{
    validate_count, validate_eccentricity_range, validate_gas_giant_appearance,
    validate_inclination_range, validate_major_moon_settings, validate_planetary_orbit_settings,
    validate_probability, validate_range_bounds, validate_stellar_orbit_settings,
    validate_value_range,
};

impl GenerationConfig {
    pub fn validate(&self) -> Result<(), GenerationConfigError> {
        self.resolve().map(|_| ())
    }

    pub fn resolve(&self) -> Result<ResolvedGenerationConfig, GenerationConfigError> {
        let weights = [
            self.profile_weights.solar_like,
            self.profile_weights.compact_rocky,
            self.profile_weights.giant_rich,
            self.profile_weights.multiple_star,
        ];
        let total_weight: f64 = weights.iter().sum();
        if weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight < 0.0)
            || !total_weight.is_finite()
            || total_weight <= 0.0
        {
            return Err(GenerationConfigError::InvalidProfileWeights);
        }
        let weights = weights.map(|weight| weight / total_weight);
        let normalized_profile_weights = GenerationProfileWeights {
            solar_like: weights[0],
            compact_rocky: weights[1],
            giant_rich: weights[2],
            multiple_star: weights[3],
        };
        let overrides = &self.overrides;
        let stellar_population = resolve_stellar_population(self.stellar_population, overrides)?;
        let star_like_object_weights = self.star_like_object_weights.normalized()?;
        self.accretion_disks.validate()?;
        validate_gas_giant_appearance(self.gas_giant_appearance)?;
        self.habitability_screen
            .validate()
            .map_err(GenerationConfigError::InvalidHabitabilityScreenSettings)?;
        let profiles = [
            profile_tendencies(GenerationProfile::SolarLike),
            profile_tendencies(GenerationProfile::CompactRocky),
            profile_tendencies(GenerationProfile::GiantRich),
            profile_tendencies(GenerationProfile::MultipleStar),
        ];
        let blend_range_log = |select: fn(&ProfileTendencies) -> ValueRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min_log = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.min.ln())
                .sum::<f64>();
            let max_log = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.max.ln())
                .sum::<f64>();
            ValueRange::new(min_log.exp(), max_log.exp())
        };
        let blend_range_linear = |select: fn(&ProfileTendencies) -> ValueRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.min)
                .sum();
            let max = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.max)
                .sum();
            ValueRange::new(min, max)
        };
        let blend_count = |select: fn(&ProfileTendencies) -> CountRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * f64::from(range.min))
                .sum::<f64>()
                .round() as u8;
            let max = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * f64::from(range.max))
                .sum::<f64>()
                .round() as u8;
            CountRange::new(min.min(max), max.max(min))
        };
        let blend_probability = |select: fn(&ProfileTendencies) -> f64| {
            weights
                .iter()
                .zip(profiles.iter())
                .map(|(weight, profile)| weight * select(profile))
                .sum::<f64>()
        };
        let star_count_probabilities = std::array::from_fn(|index| {
            weights
                .iter()
                .zip(profiles.iter())
                .map(|(weight, profile)| weight * profile.star_count_probabilities[index])
                .sum()
        });
        let major_moons = overrides
            .major_moons
            .unwrap_or_else(|| blend_major_moon_settings(profiles, weights));
        let stellar_orbits = overrides
            .stellar_orbits
            .unwrap_or_else(|| blend_stellar_orbit_settings(profiles, weights));
        let planetary_orbits = overrides
            .planetary_orbits
            .unwrap_or_else(|| blend_planetary_orbit_settings(profiles, weights));
        let resolved = ResolvedGenerationConfig {
            star_like_object_fixture: self.star_like_object_fixture,
            star_like_object_weights,
            accretion_disks: self.accretion_disks,
            profile_weights: normalized_profile_weights,
            stellar_population,
            gas_giant_appearance: self.gas_giant_appearance,
            minor_moons: self.minor_moons,
            habitability_screen: self.habitability_screen,
            major_moons,
            star_count: self.star_like_object_fixture.map_or_else(
                || {
                    overrides
                        .star_count
                        .unwrap_or_else(|| blend_count(|profile| profile.star_count))
                },
                |_| CountRange::new(1, 1),
            ),
            planet_count: overrides
                .planet_count
                .unwrap_or_else(|| blend_count(|profile| profile.planet_count)),
            star_mass_kg: overrides.star_mass_kg,
            star_radius_multiplier: overrides.star_radius_multiplier,
            star_luminosity_multiplier: overrides.star_luminosity_multiplier,
            planet_orbit_radius_m: overrides
                .planet_orbit_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.planet_orbit_radius_m)),
            planet_eccentricity: overrides
                .planet_eccentricity
                .unwrap_or_else(|| blend_range_linear(|profile| profile.planet_eccentricity)),
            planet_inclination_rad: overrides
                .planet_inclination_rad
                .unwrap_or_else(|| blend_range_linear(|profile| profile.planet_inclination_rad)),
            rocky_planet_radius_m: overrides
                .rocky_planet_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_radius_m)),
            rocky_planet_density_kg_m3: overrides
                .rocky_planet_density_kg_m3
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_density_kg_m3)),
            gas_giant_radius_m: overrides
                .gas_giant_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_radius_m)),
            gas_giant_density_kg_m3: overrides
                .gas_giant_density_kg_m3
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_density_kg_m3)),
            moon_eccentricity: overrides
                .moon_eccentricity
                .unwrap_or_else(|| blend_range_linear(|profile| profile.moon_eccentricity)),
            binary_separation_m: overrides
                .binary_separation_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.binary_separation_m)),
            outer_companion_separation_m: overrides
                .outer_companion_separation_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.outer_companion_separation_m)),
            stellar_orbits,
            planetary_orbits,
            star_spin_period_s: overrides
                .star_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.star_spin_period_s)),
            rocky_planet_spin_period_s: overrides
                .rocky_planet_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_spin_period_s)),
            gas_giant_spin_period_s: overrides
                .gas_giant_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_spin_period_s)),
            moon_spin_period_s: overrides
                .moon_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.moon_spin_period_s)),
            body_spin_tilt_rad: overrides
                .body_spin_tilt_rad
                .unwrap_or_else(|| blend_range_linear(|profile| profile.body_spin_tilt_rad)),
            gas_giant_probability: overrides
                .gas_giant_probability
                .unwrap_or_else(|| blend_probability(|profile| profile.gas_giant_probability)),
            moon_tidal_lock_probability: overrides.moon_tidal_lock_probability.unwrap_or_else(
                || blend_probability(|profile| profile.moon_tidal_lock_probability),
            ),
            ring_system_probability: overrides
                .ring_system_probability
                .unwrap_or(DEFAULT_RING_SYSTEM_PROBABILITY),
            force_innermost_gas_giant_ring: overrides.force_innermost_gas_giant_ring,
            star_count_probabilities,
        };

        if resolved.star_like_object_fixture.is_none()
            && resolved.star_count.min == 1
            && (overrides.star_mass_kg.is_some()
                || overrides.star_radius_multiplier.is_some()
                || overrides.star_luminosity_multiplier.is_some()
                || overrides.star_spin_period_s.is_some())
            && (star_like_object_weights.brown_dwarf > 0.0
                || star_like_object_weights.white_dwarf > 0.0
                || star_like_object_weights.neutron_star > 0.0
                || star_like_object_weights.black_hole > 0.0)
        {
            return Err(GenerationConfigError::IncompatibleStarLikeObjectOverrides);
        }

        validate_count("star", resolved.star_count, MAX_STARS)?;
        if resolved.star_count.min == 0 {
            return Err(GenerationConfigError::StarsRequired);
        }
        if resolved.star_like_object_fixture.is_some()
            && (overrides
                .star_count
                .is_some_and(|range| range != CountRange::new(1, 1))
                || overrides.star_mass_kg.is_some()
                || overrides.star_radius_multiplier.is_some()
                || overrides.star_luminosity_multiplier.is_some())
        {
            return Err(GenerationConfigError::InvalidStarLikeObjectFixture);
        }
        validate_count("planet", resolved.planet_count, MAX_PLANETS)?;
        validate_count(
            "minor moon per planet",
            resolved.minor_moons.count_per_planet,
            MAX_MINOR_MOONS_PER_PLANET,
        )?;
        if resolved.minor_moons.count_per_planet.min > 0 && resolved.planet_count.min == 0 {
            return Err(GenerationConfigError::PlanetsRequiredForMoons);
        }

        validate_value_range("planet orbit", resolved.planet_orbit_radius_m)?;
        validate_eccentricity_range("planet", resolved.planet_eccentricity)?;
        validate_inclination_range(resolved.planet_inclination_rad)?;
        validate_value_range("rocky planet radius", resolved.rocky_planet_radius_m)?;
        validate_value_range("rocky planet density", resolved.rocky_planet_density_kg_m3)?;
        validate_value_range("gas giant radius", resolved.gas_giant_radius_m)?;
        validate_value_range("gas giant density", resolved.gas_giant_density_kg_m3)?;
        validate_major_moon_settings(resolved.major_moons)?;
        validate_eccentricity_range("moon", resolved.moon_eccentricity)?;
        validate_value_range("binary separation", resolved.binary_separation_m)?;
        validate_value_range(
            "outer companion separation",
            resolved.outer_companion_separation_m,
        )?;
        validate_stellar_orbit_settings(resolved.stellar_orbits)?;
        validate_planetary_orbit_settings(resolved.planetary_orbits)?;
        validate_range_bounds(
            "circumstellar planet orbit",
            resolved.planetary_orbits.circumstellar_semi_major_axis_m,
            MIN_ORBIT_SEMI_MAJOR_AXIS_M,
            MAX_ORBIT_SEMI_MAJOR_AXIS_M,
        )?;
        validate_value_range("star spin period", resolved.star_spin_period_s)?;
        validate_value_range(
            "rocky planet spin period",
            resolved.rocky_planet_spin_period_s,
        )?;
        validate_value_range("gas giant spin period", resolved.gas_giant_spin_period_s)?;
        validate_value_range("moon spin period", resolved.moon_spin_period_s)?;
        validate_inclination_range(resolved.body_spin_tilt_rad)?;
        validate_probability("gas giant", resolved.gas_giant_probability)?;
        validate_probability("moon tidal lock", resolved.moon_tidal_lock_probability)?;
        validate_probability("ring system", resolved.ring_system_probability)?;
        for (name, value) in [
            (
                "minor moon high eccentricity",
                resolved.minor_moons.high_eccentricity_probability,
            ),
            (
                "minor moon ring-plane orbit",
                resolved.minor_moons.ring_plane_orbit_probability,
            ),
            (
                "minor moon regular tidal lock",
                resolved.minor_moons.regular_tidal_lock_probability,
            ),
            (
                "minor moon ring-plane tidal lock",
                resolved.minor_moons.ring_plane_tidal_lock_probability,
            ),
        ] {
            validate_probability(name, value)?;
        }
        for (name, value) in [
            (
                "rocky-host minor moon count rate",
                resolved.minor_moons.rocky_host_count_rate,
            ),
            (
                "gas-giant minor moon count rate",
                resolved.minor_moons.gas_giant_count_rate,
            ),
            (
                "ringed gas-giant minor moon count rate",
                resolved.minor_moons.ringed_gas_giant_count_rate,
            ),
        ] {
            if !value.is_finite() || !(0.0..=f64::from(MAX_MINOR_MOONS_PER_PLANET)).contains(&value)
            {
                return Err(GenerationConfigError::InvalidMinorMoonPopulationParameter { name });
            }
        }
        if !resolved.minor_moons.host_mass_count_exponent.is_finite()
            || !(0.0..=1.0).contains(&resolved.minor_moons.host_mass_count_exponent)
        {
            return Err(GenerationConfigError::InvalidMinorMoonPopulationParameter {
                name: "host_mass_count_exponent",
            });
        }
        if !resolved.minor_moons.size_distribution_exponent.is_finite()
            || !(1.0..=4.0).contains(&resolved.minor_moons.size_distribution_exponent)
        {
            return Err(GenerationConfigError::InvalidMinorMoonPopulationParameter {
                name: "size_distribution_exponent",
            });
        }
        validate_eccentricity_range("minor moon cold", resolved.minor_moons.cold_eccentricity)?;
        validate_eccentricity_range("minor moon high", resolved.minor_moons.high_eccentricity)?;
        if resolved.minor_moons.high_eccentricity.min <= resolved.minor_moons.cold_eccentricity.max
        {
            return Err(GenerationConfigError::MinorMoonHotEccentricityOverlapsColdRange);
        }
        if !resolved
            .minor_moons
            .orbital_plane_tilt_std_dev_rad
            .is_finite()
            || !(0.0..=30.0_f64.to_radians())
                .contains(&resolved.minor_moons.orbital_plane_tilt_std_dev_rad)
        {
            return Err(GenerationConfigError::InvalidMinorMoonPlaneTilt {
                name: "orbital_plane_tilt_std_dev_rad",
            });
        }
        validate_range_bounds(
            "minor moon high eccentricity",
            resolved.minor_moons.high_eccentricity,
            0.1,
            0.9,
        )?;
        if !resolved.minor_moons.ring_plane_tilt_std_dev_rad.is_finite()
            || !(0.0..=5.0_f64.to_radians())
                .contains(&resolved.minor_moons.ring_plane_tilt_std_dev_rad)
        {
            return Err(GenerationConfigError::InvalidMinorMoonPlaneTilt {
                name: "ring_plane_tilt_std_dev_rad",
            });
        }

        validate_range_bounds(
            "planet orbit",
            resolved.planet_orbit_radius_m,
            MIN_ORBIT_SEMI_MAJOR_AXIS_M,
            MAX_ORBIT_SEMI_MAJOR_AXIS_M,
        )?;
        for (name, range) in [
            ("rocky planet radius", resolved.rocky_planet_radius_m),
            ("gas giant radius", resolved.gas_giant_radius_m),
            ("minor moon radius", resolved.minor_moons.radius_m),
        ] {
            validate_range_bounds(name, range, MIN_BODY_RADIUS_M, MAX_BODY_RADIUS_M)?;
        }
        validate_range_bounds(
            "minor moon radius",
            resolved.minor_moons.radius_m,
            MIN_MINOR_MOON_RADIUS_M,
            MAX_MINOR_MOON_RADIUS_M,
        )?;
        for (name, range) in [
            ("rocky planet density", resolved.rocky_planet_density_kg_m3),
            ("gas giant density", resolved.gas_giant_density_kg_m3),
            ("minor moon density", resolved.minor_moons.density_kg_m3),
        ] {
            validate_range_bounds(name, range, f64::MIN_POSITIVE, MAX_GENERATED_DENSITY_KG_M3)?;
        }
        validate_range_bounds(
            "minor moon density",
            resolved.minor_moons.density_kg_m3,
            MIN_MINOR_MOON_DENSITY_KG_M3,
            MAX_MINOR_MOON_DENSITY_KG_M3,
        )?;
        for (name, range) in [
            ("binary separation", resolved.binary_separation_m),
            (
                "outer companion separation",
                resolved.outer_companion_separation_m,
            ),
        ] {
            validate_range_bounds(
                name,
                range,
                MIN_ORBIT_SEMI_MAJOR_AXIS_M,
                MAX_ORBIT_SEMI_MAJOR_AXIS_M,
            )?;
        }
        let minimum_spin_period_s = std::f64::consts::TAU / MAX_SPIN_RATE_RAD_S;
        for (name, range) in [
            ("star spin period", resolved.star_spin_period_s),
            (
                "rocky planet spin period",
                resolved.rocky_planet_spin_period_s,
            ),
            ("gas giant spin period", resolved.gas_giant_spin_period_s),
            ("moon spin period", resolved.moon_spin_period_s),
            ("minor moon spin period", resolved.minor_moons.spin_period_s),
        ] {
            validate_range_bounds(name, range, minimum_spin_period_s, f64::MAX)?;
        }

        if resolved.planet_count.max > 1 {
            let log_step = (resolved.planet_orbit_radius_m.max.ln()
                - resolved.planet_orbit_radius_m.min.ln())
                / (f64::from(resolved.planet_count.max) + 1.0);
            let smallest_jittered_gap = 0.8 * log_step;
            let required_axis_ratio = MIN_PLANET_SPACING_RATIO
                * (1.0 + resolved.planet_eccentricity.max)
                / (1.0 - resolved.planet_eccentricity.max);
            if !required_axis_ratio.is_finite() || smallest_jittered_gap < required_axis_ratio.ln()
            {
                return Err(GenerationConfigError::PlanetOrbitsCannotMeetSpacing);
            }
        }

        Ok(resolved)
    }
}

fn blend_major_moon_settings(
    profiles: [ProfileTendencies; 4],
    weights: [f64; 4],
) -> MajorMoonGenerationSettings {
    let blend_range = |select: fn(&MajorMoonGenerationSettings) -> ValueRange| {
        let ranges = profiles.map(|profile| select(&profile.major_moons));
        let min_log = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.min.ln())
            .sum::<f64>();
        let max_log = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.max.ln())
            .sum::<f64>();
        ValueRange::new(min_log.exp(), max_log.exp())
    };
    let blend_probability = |select: fn(&MajorMoonGenerationSettings) -> f64| {
        weights
            .iter()
            .zip(profiles.iter())
            .map(|(weight, profile)| weight * select(&profile.major_moons))
            .sum::<f64>()
    };
    MajorMoonGenerationSettings {
        rocky_host_occurrence_probability: blend_probability(|settings| {
            settings.rocky_host_occurrence_probability
        }),
        gas_giant_host_occurrence_probability: blend_probability(|settings| {
            settings.gas_giant_host_occurrence_probability
        }),
        rocky_mass_budget_fraction: blend_range(|settings| settings.rocky_mass_budget_fraction),
        gas_giant_mass_budget_fraction: blend_range(|settings| {
            settings.gas_giant_mass_budget_fraction
        }),
        rocky_moon_mass_kg: blend_range(|settings| settings.rocky_moon_mass_kg),
        gas_giant_moon_mass_kg: blend_range(|settings| settings.gas_giant_moon_mass_kg),
        icy_moon_probability: blend_probability(|settings| settings.icy_moon_probability),
        icy_density_kg_m3: blend_range(|settings| settings.icy_density_kg_m3),
        rocky_density_kg_m3: blend_range(|settings| settings.rocky_density_kg_m3),
    }
}
