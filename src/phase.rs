use crate::data::{Portfolio, Quote};
use bevy::prelude::Resource;
use chrono::NaiveDate;
use rustfft::{Fft, FftPlanner, num_complex::Complex64};
use std::{f64::consts::TAU, sync::Arc};

pub const PERIODS: [usize; 9] = [3, 8, 16, 32, 64, 128, 256, 512, 1024];
pub const WINDOW_CYCLES: std::ops::RangeInclusive<usize> = 2..=8;
const BLOCKS: usize = 4;
pub const MAX_GAP_DAYS: i64 = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub period: usize,
    pub cycles: usize,
    pub benchmark: Option<usize>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            period: 16,
            cycles: 3,
            benchmark: None,
        }
    }
}

impl Settings {
    fn window_len(self) -> usize {
        self.period * self.cycles
    }

    pub fn required_returns(self) -> usize {
        self.window_len() * if self.benchmark.is_some() { BLOCKS } else { 1 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub degrees: f32,
    // Amplitude in log-return percent, or magnitude-squared coherence for a pair.
    pub level: f32,
    pub strength: f32,
}

#[derive(Clone, Copy)]
pub struct Point {
    pub date: NaiveDate,
    pub reading: Option<Reading>,
}

#[derive(Resource, Default)]
pub struct Phases {
    pub settings: Option<Settings>,
    pub series: Vec<Vec<Point>>,
}

impl Phases {
    pub fn calculate(&mut self, data: &Portfolio, settings: Settings) {
        let mut analyzer = Analyzer::new(settings);
        let reference = settings.benchmark.map(|i| data.assets[i].quotes.as_slice());
        self.series = data
            .assets
            .iter()
            .map(|a| analyzer.series(&a.quotes, reference))
            .collect();
        self.settings = Some(settings);
    }

    pub fn at(&self, asset: usize, date: NaiveDate) -> Option<(NaiveDate, Reading)> {
        let series = &self.series[asset];
        if date > series.last()?.date {
            return None;
        }
        let end = series.partition_point(|p| p.date <= date);
        let point = series.get(end.checked_sub(1)?)?;
        if (date - point.date).num_days() > MAX_GAP_DAYS {
            return None;
        }
        Some((point.date, point.reading?))
    }
}

struct Analyzer {
    fft: Arc<dyn Fft<f64>>,
    bin_index: usize,
    taper: Vec<f64>,
    buffer: Vec<Complex64>,
    scratch: Vec<Complex64>,
    endpoint_rotation: Complex64,
}

#[derive(Clone, Copy)]
struct Bin {
    coefficient: Complex64,
    rms: f64,
}

impl Analyzer {
    fn new(settings: Settings) -> Self {
        let width = settings.window_len();
        let fft = FftPlanner::new().plan_fft_forward(width);
        let taper = (0..width)
            .map(|i| 0.5 - 0.5 * (TAU * i as f64 / width as f64).cos())
            .collect();
        Self {
            scratch: vec![Complex64::default(); fft.get_inplace_scratch_len()],
            fft,
            bin_index: settings.cycles,
            taper,
            buffer: vec![Complex64::default(); width],
            // A forward FFT gives the phase at the first sample. Advance to the
            // last observed return so a date keeps the same phase in every viewport.
            endpoint_rotation: Complex64::from_polar(1., -TAU / settings.period as f64),
        }
    }

    fn bins(&mut self, closes: impl Iterator<Item = f64>) -> Vec<Bin> {
        let logs: Vec<_> = closes.map(f64::ln).collect();
        let returns: Vec<_> = logs.windows(2).map(|p| p[1] - p[0]).collect();
        let width = self.fft.len();
        let weight = width as f64 / 2.; // Sum of the periodic Hann weights.
        returns
            .windows(width)
            .map(|window| {
                let mean = window.iter().sum::<f64>() / width as f64;
                let mut energy = 0.;
                for ((slot, &w), &r) in self.buffer.iter_mut().zip(&self.taper).zip(window) {
                    let centered = r - mean;
                    *slot = Complex64::from(w * centered);
                    energy += w * centered * centered;
                }
                self.fft
                    .process_with_scratch(&mut self.buffer, &mut self.scratch);
                Bin {
                    coefficient: self.buffer[self.bin_index]
                        * self.endpoint_rotation
                        * (2. / weight),
                    rms: (energy / weight).sqrt(),
                }
            })
            .collect()
    }

    fn series(&mut self, asset: &[Quote], benchmark: Option<&[Quote]>) -> Vec<Point> {
        // Intersect closes before differencing. A Friday-to-Monday benchmark
        // return and its asset return then cover the same calendar dates.
        let mut quotes = Vec::with_capacity(asset.len());
        for q in asset {
            let reference = if let Some(b) = benchmark {
                let Ok(i) = b.binary_search_by_key(&q.date, |r| r.date) else {
                    continue;
                };
                b[i].close
            } else {
                0.
            };
            quotes.push((q.date, q.close, reference));
        }
        let mut points = Vec::with_capacity(quotes.len());
        let width = self.fft.len();
        for run in quotes.chunk_by(|a, b| (b.0 - a.0).num_days() <= MAX_GAP_DAYS) {
            // One more shared close than returns is needed to fill all four blocks.
            if benchmark.is_some() && run.len() <= width * BLOCKS {
                points.extend(run.iter().map(|q| Point {
                    date: q.0,
                    reading: None,
                }));
                continue;
            }
            let bins = self.bins(run.iter().map(|q| q.1));
            let reference = benchmark.map(|_| self.bins(run.iter().map(|q| q.2)));
            for (i, &(date, _, _)) in run.iter().enumerate() {
                let reading = i.checked_sub(width).and_then(|j| match &reference {
                    Some(b) => relative(&bins, b, j, width),
                    None => single(bins[j]),
                });
                points.push(Point { date, reading });
            }
        }
        points
    }
}

fn single(bin: Bin) -> Option<Reading> {
    let amplitude = bin.coefficient.norm();
    if amplitude <= 1e-12 || bin.rms <= 1e-12 {
        return None;
    }
    Some(Reading {
        degrees: bin.coefficient.arg().to_degrees() as f32,
        level: (100. * amplitude) as f32,
        strength: (amplitude / (2_f64.sqrt() * bin.rms)).min(1.) as f32,
    })
}

fn relative(asset: &[Bin], reference: &[Bin], end: usize, width: usize) -> Option<Reading> {
    end.checked_sub((BLOCKS - 1) * width)?;
    let mut cross = Complex64::default();
    let (mut asset_power, mut reference_power) = (0., 0.);
    for block in 0..BLOCKS {
        let i = end - block * width;
        let a = asset[i].coefficient;
        let b = reference[i].coefficient;
        cross += b.conj() * a;
        asset_power += a.norm_sqr();
        reference_power += b.norm_sqr();
    }
    if asset_power <= 1e-24 || reference_power <= 1e-24 {
        return None;
    }
    let coherence = (cross.norm_sqr() / (asset_power * reference_power)).min(1.) as f32;
    if coherence <= f32::EPSILON {
        return None;
    }
    Some(Reading {
        degrees: cross.arg().to_degrees() as f32,
        level: coherence,
        strength: coherence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Days;

    fn oscillation(n: usize, period: usize, offset: f64) -> Vec<Quote> {
        let start = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
        let mut log_price = 5.;
        (0..=n)
            .map(|i| {
                if i > 0 {
                    let angle = TAU * (i as f64 + offset) / period as f64;
                    log_price += 0.01 * angle.cos();
                }
                Quote {
                    date: start + Days::new(i as u64),
                    close: log_price.exp(),
                }
            })
            .collect()
    }

    fn angle_error(measured: f32, expected: f32) -> f32 {
        ((measured - expected + 180.).rem_euclid(360.) - 180.).abs()
    }

    #[test]
    fn single_asset_phase_is_at_the_observation_and_uses_only_trailing_data() {
        for period in PERIODS {
            for cycles in WINDOW_CYCLES {
                let settings = Settings {
                    period,
                    cycles,
                    benchmark: None,
                };
                let first = period * cycles;
                let quotes = oscillation(first + 24, period, 0.3);
                let mut analyzer = Analyzer::new(settings);
                let full = analyzer.series(&quotes, None);
                let prefix = analyzer.series(&quotes[..=first + 16], None);
                for (i, p) in prefix.iter().enumerate() {
                    if i < first {
                        assert!(p.reading.is_none());
                        continue;
                    }
                    let r = p.reading.unwrap();
                    assert!(
                        angle_error(r.degrees, 360. * (i as f32 + 0.3) / period as f32) < 0.001
                    );
                    assert!((r.level - 1.).abs() < 0.0001);
                    assert!((r.strength - 1.).abs() < 0.0001);
                    assert_eq!(r.degrees, full[i].reading.unwrap().degrees);
                }
            }
        }
    }

    #[test]
    fn long_cycle_comparison_needs_four_complete_shared_windows() {
        let period = 128;
        let settings = Settings {
            period,
            cycles: 2,
            benchmark: Some(0),
        };
        let needed = period * 2 * 4;
        assert_eq!(settings.required_returns(), needed);
        let asset = oscillation(needed, period, period as f64 / 4.);
        let reference = oscillation(needed, period, 0.);
        let mut analyzer = Analyzer::new(settings);

        let short = analyzer.series(&asset, Some(&reference[..needed]));
        assert_eq!(short.len(), needed);
        assert!(short.iter().all(|p| p.reading.is_none()));

        let complete = analyzer.series(&asset, Some(&reference));
        assert!(complete[..needed].iter().all(|p| p.reading.is_none()));
        let reading = complete[needed].reading.unwrap();
        assert!(angle_error(reading.degrees, 90.) < 0.001);
        assert!((reading.level - 1.).abs() < 0.0001);
    }

    #[test]
    fn comparison_aligns_closes_then_recovers_a_known_lead() {
        let mut analyzer = Analyzer::new(Settings {
            period: 8,
            ..Default::default()
        });
        // An unmatched quote changes the adjacent one-day returns, but must
        // have no effect on the return between two shared close dates.
        let mut asset = oscillation(125, 8, 1.);
        let mut reference = oscillation(125, 8, 0.);
        for i in 0..asset.len() {
            asset[i].date += chrono::Duration::days(i as i64);
            reference[i].date = asset[i].date;
        }
        asset.insert(
            30,
            Quote {
                date: asset[29].date.succ_opt().unwrap(),
                close: 999.,
            },
        );
        let readings = analyzer.series(&asset, Some(&reference));
        assert_eq!(readings.len(), reference.len());
        assert!(readings[..96].iter().all(|p| p.reading.is_none()));
        for p in &readings[96..] {
            let r = p.reading.unwrap();
            assert!(angle_error(r.degrees, 45.) < 0.001);
            assert!((r.level - 1.).abs() < 0.0001);
        }
        let reverse = analyzer.series(&reference, Some(&asset));
        assert!(angle_error(reverse[96].reading.unwrap().degrees, -45.) < 0.001);
    }

    #[test]
    fn changing_relative_angles_reduce_coherence() {
        let bin = |degrees: f64| Bin {
            coefficient: Complex64::from_polar(1., degrees.to_radians()),
            rms: 1.,
        };
        let asset = [bin(0.), bin(0.), bin(90.), bin(180.)];
        let r = relative(&asset, &[bin(0.); 4], 3, 1).unwrap();
        assert!((r.level - 0.125).abs() < 0.0001);
        assert!(angle_error(r.degrees, 45.) < 0.001);
    }

    #[test]
    fn flat_returns_and_gaps_leave_gaps_in_the_estimates() {
        let mut quotes = oscillation(60, 8, 0.);
        for q in &mut quotes[30..] {
            q.date += chrono::Duration::days(14);
        }
        let mut analyzer = Analyzer::new(Settings {
            period: 8,
            ..Default::default()
        });
        let series = analyzer.series(&quotes, None);
        assert!(series[29].reading.is_some());
        assert!(series[30..54].iter().all(|p| p.reading.is_none()));
        assert!(series[54].reading.is_some());
        for q in &mut quotes {
            q.close = 100.;
        }
        assert!(
            analyzer
                .series(&quotes, None)
                .iter()
                .all(|p| p.reading.is_none())
        );
    }
}
