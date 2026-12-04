use super::*;

#[test]
fn storm_color_stays_in_warm_cool_and_neutral_families() {
    let warm = derive_gas_storm_color([0.82, 0.72, 0.48], [0.90, 0.58, 0.32], 0.0);
    assert!(warm[0] > warm[1] && warm[1] > warm[2]);

    let cool = derive_gas_storm_color([0.20, 0.30, 0.65], [0.28, 0.42, 0.75], 0.0);
    assert!(cool[2] > cool[0]);
    assert!(cool[2] > 0.50);

    let cool_major = reinforce_cool_major_storm(
        [0.125, 0.408, 0.420],
        [0.153, 0.247, 0.408],
        [0.314, 0.431, 0.573],
        true,
    );
    assert!(srgb_to_hsv(cool_major)[2] >= 0.58);
    let neutral = reinforce_cool_major_storm(
        [0.208, 0.216, 0.227],
        [0.51, 0.53, 0.56],
        [0.34, 0.36, 0.39],
        true,
    );
    assert_eq!(neutral, [0.208, 0.216, 0.227]);

    let gray = derive_gas_storm_color([0.55, 0.56, 0.58], [0.43, 0.44, 0.46], 0.0);
    assert!((gray[0] - gray[1]).abs() < 0.001);
    assert!((gray[1] - gray[2]).abs() < 0.001);
}
