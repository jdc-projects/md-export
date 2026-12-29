//! Makes colours for the series of a chart, which people who are colour-blind can tell apart too.

use crate::colours::Rgb;

/// More would be too close to each other.
const MOST: usize = 8;
/// Closer ones look like one colour, as parts of the way from black to white.
const APART: f64 = 0.06;
/// To add to those of a design, on a light page and a dark one. All are clear on the page.
const OTHERS: [[u32; 2]; 8] = [
    [0x25_6f_d1, 0x4c_9a_f0],
    [0xd4_5a_12, 0xf0_84_3c],
    [0x00_8a_7c, 0x22_b8_a6],
    [0xa8_78_00, 0xe0_ab_1e],
    [0xc9_3c_86, 0xee_7f_b4],
    [0x2f_7d_1f, 0x5f_b8_4a],
    [0x6a_4c_e2, 0x9d_8c_f2],
    [0xc6_2f_36, 0xf0_6b_6b],
];
/// Duller or closer to those, for when there are too few.
const MORE: [[u32; 2]; 6] = [
    [0x5b_66_75, 0x9a_a5_b4],
    [0x0e_3d_7e, 0xa8_cd_fa],
    [0x5f_90_d0, 0x4d_76_b3],
    [0x86_8b_1c, 0xd8_e0_7a],
    [0x7a_3b_12, 0xe8_c0_98],
    [0x6b_1f_5c, 0xe3_b5_dc],
];

/// How people see who lack one kind of cone, by Machado, Oliveira and Fernandes (2009).
const SIGHTS: [[[f64; 3]; 3]; 3] = [
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    [
        [0.152_286, 1.052_583, -0.204_868],
        [0.114_503, 0.786_281, 0.099_216],
        [-0.003_882, -0.048_116, 1.051_998],
    ],
    [
        [0.367_322, 0.860_646, -0.227_968],
        [0.280_085, 0.672_501, 0.047_413],
        [-0.011_820, 0.042_940, 0.968_881],
    ],
];
/// From light to what the eye makes of it, and from there to Oklab.
const CONES: [[f64; 3]; 3] = [
    [0.412_221_470_8, 0.536_332_536_3, 0.051_445_994_6],
    [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
    [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
];
const OKLAB: [[f64; 3]; 3] = [
    [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
    [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
    [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
];

fn through(matrix: &[[f64; 3]; 3], from: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row.iter().zip(from).map(|(by, part)| by * part).sum())
}

/// How far apart two colours look to whoever sees the least between them.
fn distance(one: Rgb, other: Rgb) -> f64 {
    let seen = |colour: Rgb, sight| {
        let light = through(sight, colour.light()).map(|part| part.clamp(0.0, 1.0));
        through(&OKLAB, through(&CONES, light).map(f64::cbrt))
    };
    let distances = SIGHTS.iter().map(|sight| {
        let parts = seen(one, sight).into_iter().zip(seen(other, sight));
        parts.map(|(one, other)| (one - other).powi(2)).sum::<f64>()
    });
    distances.fold(f64::INFINITY, f64::min).sqrt()
}

/// The same on a light page or a dark one, whichever is less.
fn apart(one: [Rgb; 2], other: [Rgb; 2]) -> f64 {
    distance(one[0], other[0]).min(distance(one[1], other[1]))
}

/// Those that are `chosen`, then what `wanted` and [`OTHERS`] have that differs most from all before it.
pub(crate) fn fill(chosen: Vec<[Rgb; 2]>, wanted: Vec<[Rgb; 2]>) -> Vec<[Rgb; 2]> {
    let mut series = chosen;
    let nearest = |series: &[[Rgb; 2]], colour: [Rgb; 2]| {
        let distances = series.iter().map(|other| apart(colour, *other));
        distances.fold(f64::INFINITY, f64::min)
    };
    for colour in wanted {
        if nearest(&series, colour) >= 2.0 * APART {
            series.push(colour);
        }
    }
    for others in [&OTHERS[..], &MORE] {
        let next = |series: &[[Rgb; 2]]| {
            let others = others.iter().map(|pair| pair.map(Rgb::from_number));
            let distances = others.map(|colour| (nearest(series, colour), colour));
            let (distance, colour) =
                distances.max_by(|(one, _), (other, _)| one.total_cmp(other))?;
            (distance >= APART && series.len() < MOST).then_some(colour)
        };
        while let Some(colour) = next(&series) {
            series.push(colour);
        }
    }
    series
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_colours_that_all_can_tell_apart() {
        for main in [
            0x4f_46_e5, 0x00_70_3c, 0x1e_3a_5f, 0x0f_76_6e, 0, 0xe3_06_13, 0xd9_53_1e,
        ] {
            let main = [Rgb::from_number(main); 2];
            let series = fill(vec![main], vec![]);
            assert!(series.len() >= 7, "{series:?}");
            for (place, colour) in series.iter().enumerate() {
                let is_apart = |other: &[Rgb; 2]| apart(*colour, *other) >= APART;
                assert!(series[..place].iter().all(is_apart), "{colour:?}");
            }
        }
    }

    #[test]
    fn its_own_are_clear_on_the_page() {
        for [light, dark] in OTHERS.into_iter().chain(MORE) {
            for (colour, page) in [(light, 0xff_ff_ff), (dark, 0x0d_11_17)] {
                let contrast = Rgb::from_number(colour).contrast(Rgb::from_number(page));
                assert!(contrast >= 3.0, "{colour:06x}: {contrast}");
            }
        }
    }
}
