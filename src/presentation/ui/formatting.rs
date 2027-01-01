use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, EARTH_MASS_KG, EARTH_RADIUS_M,
    GRAVITATIONAL_CONSTANT, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M,
    approximate_stellar_classification, effective_temperature_k,
};

const METERS_PER_LIGHT_YEAR: f64 = 9.460_730_472_580_8e15;
const STANDARD_GRAVITY_M_S2: f64 = 9.806_65;

pub(crate) fn format_mission_time(elapsed_seconds: f64) -> String {
    if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
        return "T+ --:--:--".to_owned();
    }
    if elapsed_seconds >= u64::MAX as f64 {
        return format!("T+ {elapsed_seconds:.3e} s");
    }

    let whole = elapsed_seconds.floor() as u64;
    let years = whole / 31_557_600;
    let rem_year = whole % 31_557_600;
    let days = rem_year / 86_400;
    let hours = (rem_year % 86_400) / 3_600;
    let minutes = (rem_year % 3_600) / 60;
    let seconds = rem_year % 60;

    if years > 0 {
        format!("T+ {years}y {days:03}d {hours:02}:{minutes:02}")
    } else if days > 0 {
        format!("T+ {days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("T+ {hours:02}:{minutes:02}:{seconds:02}")
    }
}

pub(crate) fn format_simulation_rate(time_scale: f64, paused: bool) -> String {
    if paused {
        return "PAUSED".to_owned();
    }
    let scale = time_scale.round() as u64;
    match scale {
        1 => "1 s/s".to_owned(),
        3 => "3 s/s".to_owned(),
        60 => "1 m/s".to_owned(),
        3_600 => "1 h/s".to_owned(),
        21_600 => "6 h/s".to_owned(),
        43_200 => "12 h/s".to_owned(),
        86_400 => "1 d/s".to_owned(),
        604_800 => "1 w/s".to_owned(),
        _ if time_scale.fract() == 0.0 => format!("{time_scale:.0}x"),
        _ => format!("{time_scale:.2}x"),
    }
}

pub(crate) fn format_mass(mass_kg: f64, kind: BodyKind) -> String {
    if !mass_kg.is_finite() {
        return "--".to_owned();
    }
    if kind.is_system_center() {
        let solar = mass_kg / SOLAR_MASS_KG;
        if solar >= 0.01 {
            return format!("{solar:.2} Msun");
        }
    }
    let earth = mass_kg / EARTH_MASS_KG;
    if earth >= 100.0 {
        format!("{earth:.0} Mearth")
    } else if earth >= 0.01 {
        format!("{earth:.2} Mearth")
    } else {
        format!("{mass_kg:.2e} kg")
    }
}

pub(crate) fn format_radius(radius_m: f64, kind: BodyKind) -> String {
    if !radius_m.is_finite() {
        return "--".to_owned();
    }
    if matches!(kind, BodyKind::Star | BodyKind::BrownDwarf) {
        let solar = radius_m / SOLAR_RADIUS_M;
        if solar >= 0.05 {
            return format!("{solar:.2} Rsun");
        }
    }
    let earth = radius_m / EARTH_RADIUS_M;
    if earth >= 0.25 && !matches!(kind, BodyKind::NeutronStar | BodyKind::BlackHole) {
        format!("{earth:.2} Rearth")
    } else if radius_m >= 1_000.0 {
        let km = radius_m / 1_000.0;
        if km >= 100.0 {
            format!("{km:.0} km")
        } else {
            format!("{km:.1} km")
        }
    } else {
        format!("{radius_m:.0} m")
    }
}

pub(crate) fn format_distance_m(distance_m: f64) -> String {
    if !distance_m.is_finite() {
        return "--".to_owned();
    }
    let au = distance_m / ASTRONOMICAL_UNIT_M;
    if au >= 0.05 {
        if au >= 10.0 {
            format!("{au:.1} AU")
        } else {
            format!("{au:.2} AU")
        }
    } else {
        let km = distance_m / 1_000.0;
        if km >= 1_000_000.0 {
            format!("{:.2} Mkm", km / 1_000_000.0)
        } else {
            format!("{km:.0} km")
        }
    }
}

pub(crate) fn format_interstellar_distance_m(distance_m: f64) -> String {
    if !distance_m.is_finite() {
        return "--".to_owned();
    }
    let ly = distance_m / METERS_PER_LIGHT_YEAR;
    if ly < 0.05 {
        "ORIGIN".to_owned()
    } else {
        format!("{ly:.1} ly")
    }
}

pub(crate) fn format_period_s(period_s: f64) -> String {
    if !period_s.is_finite() || period_s <= 0.0 {
        return "--".to_owned();
    }
    let years = period_s / 31_557_600.0;
    if years >= 1.5 {
        return format!("{years:.2} yr");
    }
    let days = period_s / 86_400.0;
    if days >= 1.5 {
        return format!("{days:.1} d");
    }
    let hours = period_s / 3_600.0;
    if hours >= 1.0 {
        return format!("{hours:.1} h");
    }
    let minutes = period_s / 60.0;
    format!("{minutes:.1} m")
}

pub(crate) fn format_surface_gravity(gravity_m_s2: f64) -> String {
    if !gravity_m_s2.is_finite() {
        return "--".to_owned();
    }
    let g = gravity_m_s2 / STANDARD_GRAVITY_M_S2;
    if g >= 100.0 {
        format!("{g:.1e} g")
    } else if g >= 0.01 {
        format!("{g:.2} g")
    } else {
        format!("{gravity_m_s2:.3} m/s2")
    }
}

pub(crate) fn format_density_g_cm3(mass_kg: f64, radius_m: f64) -> String {
    if !mass_kg.is_finite() || !radius_m.is_finite() || radius_m <= 0.0 {
        return "--".to_owned();
    }
    let volume_m3 = (4.0 / 3.0) * std::f64::consts::PI * radius_m.powi(3);
    let g_cm3 = (mass_kg / volume_m3) / 1_000.0;
    if g_cm3 >= 1_000.0 {
        format!("{g_cm3:.2e} g/cm3")
    } else {
        format!("{g_cm3:.2} g/cm3")
    }
}

pub(crate) fn format_luminosity(luminosity_w: f64) -> String {
    if !luminosity_w.is_finite() || luminosity_w <= 0.0 {
        return "--".to_owned();
    }
    let lsun = luminosity_w / SOLAR_LUMINOSITY_W;
    if lsun >= 100.0 {
        format!("{lsun:.0} Lsun")
    } else if lsun >= 0.01 {
        format!("{lsun:.2} Lsun")
    } else {
        format!("{lsun:.2e} Lsun")
    }
}

pub(crate) fn format_body_classification(record: &BodyRecord) -> String {
    if record.kind == BodyKind::Star
        && let Some(luminosity_w) = record.luminosity_w
        && let Some(class) =
            approximate_stellar_classification(record.mass_kg, record.radius_m, luminosity_w)
    {
        return format!("STAR  {class}");
    }
    super::theme::body_kind_display_label(record.kind).to_owned()
}

pub(crate) fn format_effective_temperature(record: &BodyRecord) -> Option<String> {
    if !record.kind.has_intrinsic_luminosity() {
        return None;
    }
    let luminosity_w = record.luminosity_w?;
    let temp_k = effective_temperature_k(luminosity_w, record.radius_m)?;
    if temp_k >= 100_000.0 {
        Some(format!("{:.2e} K", temp_k))
    } else {
        Some(format!("{:.0} K", temp_k))
    }
}

pub(crate) fn format_spin_period(angular_speed_rad_s: f64) -> String {
    if !angular_speed_rad_s.is_finite() || angular_speed_rad_s.abs() < 1.0e-12 {
        return "Tidal / Static".to_owned();
    }
    let period_s = std::f64::consts::TAU / angular_speed_rad_s.abs();
    let dir = if angular_speed_rad_s < 0.0 {
        " (R)"
    } else {
        ""
    };
    format!("{}{dir}", format_period_s(period_s))
}

pub(crate) fn estimate_orbit_period_s(
    semi_major_axis_m: f64,
    host_mass_kg: f64,
    body_mass_kg: f64,
) -> Option<f64> {
    let total_mass = host_mass_kg + body_mass_kg;
    if !semi_major_axis_m.is_finite() || semi_major_axis_m <= 0.0 || total_mass <= 0.0 {
        return None;
    }
    let mean_motion = (GRAVITATIONAL_CONSTANT * total_mass / semi_major_axis_m.powi(3)).sqrt();
    if mean_motion > 0.0 && mean_motion.is_finite() {
        Some(std::f64::consts::TAU / mean_motion)
    } else {
        None
    }
}
