use super::StarfieldDistanceRangeM;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

pub(super) const STARFIELD_POPULATION_FIT_VERSION: u32 = 1;

const ANGULAR_LATITUDE_BANDS: usize = 18;
const ANGULAR_LONGITUDE_BANDS: usize = 12;
const ANGULAR_COUNTS: [[u32; ANGULAR_LONGITUDE_BANDS]; ANGULAR_LATITUDE_BANDS] = [
    [35, 27, 30, 30, 48, 33, 28, 24, 26, 34, 28, 30],
    [128, 118, 110, 87, 93, 82, 71, 77, 88, 114, 105, 114],
    [240, 212, 176, 185, 151, 161, 140, 173, 132, 190, 225, 243],
    [444, 365, 305, 244, 225, 245, 214, 222, 281, 349, 414, 433],
    [761, 667, 562, 415, 329, 301, 312, 397, 453, 673, 2130, 773],
    [
        1646, 1286, 911, 692, 571, 505, 564, 623, 719, 8495, 1263, 1582,
    ],
    [
        3914, 2866, 1939, 1323, 1142, 902, 1022, 1262, 1433, 2752, 2862, 3878,
    ],
    [
        17616, 8751, 5228, 3485, 2834, 2118, 2397, 3069, 3880, 5476, 9703, 16669,
    ],
    [
        58759, 30263, 14785, 11256, 6626, 4787, 5423, 7859, 10982, 24322, 39863, 52975,
    ],
    [
        39210, 23486, 20627, 8879, 6475, 5598, 5830, 7475, 9109, 19912, 28135, 39815,
    ],
    [
        11423, 8365, 5199, 3228, 2571, 2431, 2497, 2708, 3185, 4870, 8767, 11796,
    ],
    [
        3022, 2586, 1881, 1267, 1154, 1105, 1126, 1031, 1266, 1833, 2815, 3315,
    ],
    [
        1435, 1224, 937, 704, 558, 531, 523, 554, 666, 971, 1263, 1361,
    ],
    [745, 656, 524, 385, 338, 327, 315, 353, 399, 554, 644, 713],
    [395, 364, 328, 232, 219, 251, 204, 238, 258, 320, 417, 397],
    [206, 192, 178, 163, 140, 126, 136, 164, 186, 198, 209, 228],
    [92, 132, 111, 90, 92, 86, 83, 89, 94, 105, 130, 114],
    [21, 28, 36, 25, 21, 25, 31, 29, 31, 29, 34, 36],
];

// Counts for Gaia G bins [5,6), ... [19,20), [20,20.7), from the same aggregate sample.
const APPARENT_MAGNITUDE_COUNTS: [u32; 16] = [
    4, 11, 19, 73, 170, 438, 1_000, 2_369, 5_219, 10_967, 22_612, 43_489, 79_266, 140_795, 227_281,
    202_852,
];
const APPARENT_MAGNITUDE_MIN_G: f64 = 5.0;
const APPARENT_MAGNITUDE_MAX_G: f64 = 20.7;

// BP-RP bins [−1,−0.5), ... [5.5,6); extreme low-quality tails are omitted.
const BP_RP_COLOR_COUNTS: [u32; 14] = [
    140, 1_142, 5_685, 80_053, 261_978, 213_681, 113_493, 40_159, 12_433, 4_716, 1_698, 649, 298,
    195,
];
const BP_RP_COLOR_MIN: f64 = -1.0;
const BP_RP_COLOR_MAX: f64 = 6.0;

// Gaia DR3 distance_gspphot histogram in log10(parsecs), bins [10,100), ..., [10_000,100_000).
const DISTANCE_COUNTS: [u32; 4] = [57, 98_045, 161_653, 716];

#[derive(Clone, Copy)]
pub(super) struct UnitDirection {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub(super) fn sample_direction(rng: &mut ChaCha8Rng) -> UnitDirection {
    let flattened = sample_weighted_bin(rng, ANGULAR_COUNTS.iter().flatten().copied());
    let latitude_band = flattened / ANGULAR_LONGITUDE_BANDS;
    let longitude_band = flattened % ANGULAR_LONGITUDE_BANDS;
    let longitude_min_deg = longitude_band as f64 * 30.0;
    let longitude_deg = rng.random_range(longitude_min_deg..longitude_min_deg + 30.0);

    let latitude_min_deg = -90.0 + latitude_band as f64 * 10.0;
    let latitude_min_sin = latitude_min_deg.to_radians().sin();
    let latitude_max_sin = (latitude_min_deg + 10.0).to_radians().sin();
    let sin_latitude = rng.random_range(latitude_min_sin..=latitude_max_sin);
    let latitude_rad = sin_latitude.asin();
    let longitude_rad = longitude_deg.to_radians();
    let cos_latitude = latitude_rad.cos();

    UnitDirection {
        x: cos_latitude * longitude_rad.cos(),
        y: cos_latitude * longitude_rad.sin(),
        z: latitude_rad.sin(),
    }
}

/// Return the fitted Gaia source-count density per steradian relative to the all-sky mean.
/// Coordinates are Galactic longitude and latitude in degrees. The binned fit is bilinearly
/// interpolated between cell centers, with longitude wrapping at 0/360 degrees.
pub(super) fn angular_density_ratio(longitude_deg: f64, latitude_deg: f64) -> f64 {
    if !longitude_deg.is_finite() || !latitude_deg.is_finite() {
        return 0.0;
    }

    let longitude_coordinate = longitude_deg.rem_euclid(360.0) / 30.0 - 0.5;
    let longitude_floor = longitude_coordinate.floor();
    let longitude_fraction = longitude_coordinate - longitude_floor;
    let longitude_lower =
        (longitude_floor as isize).rem_euclid(ANGULAR_LONGITUDE_BANDS as isize) as usize;
    let longitude_upper = (longitude_lower + 1) % ANGULAR_LONGITUDE_BANDS;

    let latitude_coordinate = ((latitude_deg.clamp(-90.0, 90.0) + 90.0) / 10.0 - 0.5)
        .clamp(0.0, (ANGULAR_LATITUDE_BANDS - 1) as f64);
    let latitude_lower = latitude_coordinate.floor() as usize;
    let latitude_upper = (latitude_lower + 1).min(ANGULAR_LATITUDE_BANDS - 1);
    let latitude_fraction = latitude_coordinate - latitude_lower as f64;

    let lower_density = interpolate_longitude_density(
        latitude_lower,
        longitude_lower,
        longitude_upper,
        longitude_fraction,
    );
    let upper_density = interpolate_longitude_density(
        latitude_upper,
        longitude_lower,
        longitude_upper,
        longitude_fraction,
    );
    let density_per_steradian = lower_density + (upper_density - lower_density) * latitude_fraction;
    let total_count: u64 = ANGULAR_COUNTS
        .iter()
        .flatten()
        .map(|count| u64::from(*count))
        .sum();
    let all_sky_mean_per_steradian = total_count as f64 / (4.0 * std::f64::consts::PI);
    density_per_steradian / all_sky_mean_per_steradian
}

fn interpolate_longitude_density(
    latitude_band: usize,
    longitude_lower: usize,
    longitude_upper: usize,
    longitude_fraction: f64,
) -> f64 {
    let lower_density = angular_cell_density_per_steradian(latitude_band, longitude_lower);
    let upper_density = angular_cell_density_per_steradian(latitude_band, longitude_upper);
    lower_density + (upper_density - lower_density) * longitude_fraction
}

fn angular_cell_density_per_steradian(latitude_band: usize, longitude_band: usize) -> f64 {
    let latitude_min_rad = (-90.0 + latitude_band as f64 * 10.0).to_radians();
    let latitude_max_rad = latitude_min_rad + 10.0_f64.to_radians();
    let cell_solid_angle =
        30.0_f64.to_radians() * (latitude_max_rad.sin() - latitude_min_rad.sin());
    f64::from(ANGULAR_COUNTS[latitude_band][longitude_band]) / cell_solid_angle
}

pub(super) fn sample_apparent_magnitude_g(rng: &mut ChaCha8Rng) -> f64 {
    let (bin, fraction) =
        sample_weighted_bin_and_fraction(rng, APPARENT_MAGNITUDE_COUNTS.iter().copied());
    let minimum = APPARENT_MAGNITUDE_MIN_G + bin as f64;
    let maximum = (minimum + 1.0).min(APPARENT_MAGNITUDE_MAX_G);
    minimum + fraction * (maximum - minimum)
}

pub(super) fn sample_bp_rp_color(rng: &mut ChaCha8Rng) -> f64 {
    let (bin, fraction) = sample_weighted_bin_and_fraction(rng, BP_RP_COLOR_COUNTS.iter().copied());
    BP_RP_COLOR_MIN + bin as f64 * 0.5 + fraction * 0.5
}

pub(super) fn sample_background_distance_m(
    rng: &mut ChaCha8Rng,
    range: StarfieldDistanceRangeM,
) -> f64 {
    if range.min_m == range.max_m {
        return range.min_m;
    }
    let normalized_log_distance = sample_normalized_log_distance(rng);
    let minimum_log_m = range.min_m.log10();
    let maximum_log_m = range.max_m.log10();
    10.0_f64
        .powf(minimum_log_m + normalized_log_distance * (maximum_log_m - minimum_log_m))
        .clamp(range.min_m, range.max_m)
}

pub(super) fn contains_apparent_magnitude(value: f64) -> bool {
    value.is_finite() && (APPARENT_MAGNITUDE_MIN_G..=APPARENT_MAGNITUDE_MAX_G).contains(&value)
}

pub(super) fn contains_bp_rp_color(value: f64) -> bool {
    value.is_finite() && (BP_RP_COLOR_MIN..=BP_RP_COLOR_MAX).contains(&value)
}

fn sample_weighted_bin<I>(rng: &mut ChaCha8Rng, weights: I) -> usize
where
    I: Iterator<Item = u32> + Clone,
{
    let (bin, _) = sample_weighted_bin_and_fraction(rng, weights);
    bin
}

fn sample_weighted_bin_and_fraction<I>(rng: &mut ChaCha8Rng, weights: I) -> (usize, f64)
where
    I: Iterator<Item = u32> + Clone,
{
    let total: u64 = weights.clone().map(u64::from).sum();
    let target = rng.random_range(0.0_f64..total as f64);
    let mut cumulative = 0.0_f64;
    for (bin, weight) in weights.enumerate() {
        let next = cumulative + f64::from(weight);
        if target < next {
            return (bin, (target - cumulative) / f64::from(weight));
        }
        cumulative = next;
    }
    unreachable!("sample target is below the positive total population weight")
}

fn sample_normalized_log_distance(rng: &mut ChaCha8Rng) -> f64 {
    let (bin, fraction) = sample_weighted_bin_and_fraction(rng, DISTANCE_COUNTS.iter().copied());
    (bin as f64 + fraction) / DISTANCE_COUNTS.len() as f64
}
