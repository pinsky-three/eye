//! Dated observations computed exclusively from the trailing snapshot.
use crate::{
    data::{Portfolio, Quote},
    phase::{MAX_GAP_DAYS, Point, Reading, Settings},
};
use chrono::NaiveDate;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum Kind {
    Price,
    Reversal,
    Correlation,
    Coherence,
    Landmark,
    Calendar,
    Filing,
    Headline,
}

impl Kind {
    pub fn is_context(self) -> bool {
        matches!(self, Self::Calendar | Self::Filing | Self::Headline)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Price => "Price move",
            Self::Reversal => "Phase reversal",
            Self::Correlation => "Correlation shift",
            Self::Coherence => "Coherence",
            Self::Landmark => "Cycle landmark",
            Self::Calendar => "Calendar",
            Self::Filing => "SEC filing",
            Self::Headline => "Headline",
        }
    }
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Event {
    pub date: NaiveDate,
    pub kind: Kind,
    pub title: String,
    pub detail: String,
    pub source: String,
    pub url: String,
    pub id: String,
}

impl Event {
    fn signal(date: NaiveDate, kind: Kind, title: &str, detail: String) -> Self {
        Self {
            date,
            kind,
            title: title.into(),
            detail,
            source: "Calculated".into(),
            url: String::new(),
            id: format!("{date}/{kind:?}/{title}"),
        }
    }
}

pub fn calculate(
    data: &Portfolio,
    selected: usize,
    settings: Settings,
    phase: &[Point],
) -> Vec<Event> {
    let asset = &data.assets[selected];
    let mut events = Vec::new();
    price_events(&asset.quotes, &mut events);
    if settings.benchmark != Some(selected) {
        phase_events(phase, settings, &mut events);
        if let Some(other) = settings.benchmark {
            correlation_events(&asset.quotes, &data.assets[other].quotes, &mut events);
            for e in events.iter_mut().filter(|e| e.kind != Kind::Price) {
                e.detail
                    .push_str(&format!(" · Benchmark {}", data.assets[other].symbol));
            }
        }
    }
    events.sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
    events
}

fn median(values: &mut [f64; 60]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    (values[29] + values[30]) / 2.
}

fn price_events(quotes: &[Quote], events: &mut Vec<Event>) {
    for run in quotes.chunk_by(|a, b| (b.date - a.date).num_days() <= MAX_GAP_DAYS) {
        let returns: Vec<_> = run
            .windows(2)
            .map(|p| (p[1].close / p[0].close).ln())
            .collect();
        let mut active = false;
        for (i, w) in returns.windows(61).enumerate() {
            let mut previous: [f64; 60] = w[..60].try_into().unwrap();
            let center = median(&mut previous);
            let scale = 1.4826 * median(&mut previous.map(|r| (r - center).abs()));
            let z = (w[60] - center) / scale;
            let flagged = scale > 1e-12 && z.abs() >= 3.5;
            if flagged && !active {
                events.push(Event::signal(run[i+61].date, Kind::Price,
                    if z > 0. {"Unusually high return"} else {"Unusually low return"},
                    format!("Close {:.4} → {:.4} ({:+.2}%) · robust z {z:+.2} · first |z| ≥ 3.5 against 60 earlier returns ({} to {})",
                        run[i+60].close, run[i+61].close, w[60].exp_m1()*100., run[i].date, run[i+60].date)));
            }
            active = flagged;
        }
    }
}

fn pearson(pairs: &[(f64, f64)]) -> Option<f64> {
    let n = pairs.len() as f64;
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut xx, mut yy, mut xy) = (0., 0., 0.);
    for &(x, y) in pairs {
        xx += (x - mx).powi(2);
        yy += (y - my).powi(2);
        xy += (x - mx) * (y - my);
    }
    (xx > 1e-22 && yy > 1e-22).then(|| (xy / (xx * yy).sqrt()).clamp(-1., 1.))
}

fn correlation_events(quotes: &[Quote], other: &[Quote], events: &mut Vec<Event>) {
    let shared: Vec<_> = quotes
        .iter()
        .filter_map(|q| {
            let i = other.binary_search_by_key(&q.date, |b| b.date).ok()?;
            Some((q.date, q.close, other[i].close))
        })
        .collect();
    for run in shared.chunk_by(|a, b| (b.0 - a.0).num_days() <= MAX_GAP_DAYS) {
        let pairs: Vec<_> = run
            .windows(2)
            .map(|w| ((w[1].1 / w[0].1).ln(), (w[1].2 / w[0].2).ln()))
            .collect();
        let mut active = false;
        for (i, w) in pairs.windows(60).enumerate() {
            let comparison = pearson(&w[..30])
                .zip(pearson(&w[30..]))
                .filter(|(a, b)| (b - a).abs() >= 0.5);
            if let Some((a, b)) = comparison
                && !active
            {
                events.push(Event::signal(run[i+60].0, Kind::Correlation, "Rolling correlation shifted",
                    format!("Pearson ρ {a:+.2} ({} to {}) → {b:+.2} ({} to {}) · two adjacent 30-return windows on shared closes · |Δρ| ≥ 0.50",
                    run[i].0, run[i+30].0, run[i+30].0, run[i+60].0)));
            }
            active = comparison.is_some();
        }
    }
}

fn phase_events(points: &[Point], settings: Settings, events: &mut Vec<Event>) {
    let relative = settings.benchmark.is_some();
    for run in points.chunk_by(|a, b| {
        a.reading.is_some() && b.reading.is_some() && (b.date - a.date).num_days() <= MAX_GAP_DAYS
    }) {
        let Some(first) = run[0].reading else {
            continue;
        };
        let mut high = coherence_band(first);
        let (mut steps, mut backwards, mut flagged) = (0, 0., false);
        for (i, w) in run.windows(2).enumerate() {
            let (prev, r) = (w[0].reading.unwrap(), w[1].reading.unwrap());
            let date = w[1].date;
            let delta = (r.degrees - prev.degrees + 180.).rem_euclid(360.) - 180.;
            let end = prev.degrees + delta;
            let info = || {
                format!(
                    "{} sessions × {} cycles · phase {:+.1}° → {:+.1}° · {}",
                    settings.period,
                    settings.cycles,
                    prev.degrees,
                    r.degrees,
                    if relative {
                        format!("coherence {:.3}", r.level)
                    } else {
                        format!(
                            "amplitude {:.4}% · relative strength {:.3}",
                            r.level, r.strength
                        )
                    }
                )
            };
            // A shortest arc can touch a boundary on arrival, never again on departure.
            for boundary in [-180., 0., 180.] {
                if (prev.degrees < boundary && end >= boundary)
                    || (prev.degrees > boundary && end <= boundary)
                {
                    let title = match (relative, boundary == 0.) {
                        (false, true) => "Return-cycle crest",
                        (false, false) => "Return-cycle trough",
                        (true, true) => "Cycles in phase",
                        (true, false) => "Cycles opposed",
                    };
                    let direction = if delta > 0. { "forward" } else { "backward" };
                    events.push(Event::signal(
                        date,
                        Kind::Landmark,
                        title,
                        format!(
                            "First observation across {boundary:.0}° ({direction}) · {}",
                            info()
                        ),
                    ));
                }
            }
            if !relative {
                if delta < 0. {
                    steps += 1;
                    backwards -= delta;
                    if steps >= 3 && backwards >= 15. && !flagged {
                        let onset = run[i + 1 - steps].date;
                        events.push(Event::signal(date, Kind::Reversal, "Phase reversed",
                            format!("Began {onset} · confirmed {date} after {steps} backwards steps totaling {backwards:.1}° (minimum 3 steps and 15°) · {}",info())));
                        flagged = true;
                    }
                } else {
                    (steps, backwards, flagged) = (0, 0., false);
                }
            } else if let Some(next) = coherence_band(r) {
                if high.is_some_and(|old| old != next) {
                    events.push(Event::signal(
                        date,
                        Kind::Coherence,
                        if next {
                            "Coherence entered high band"
                        } else {
                            "Coherence entered low band"
                        },
                        format!(
                            "High ≥ 0.80 · low ≤ 0.50 · first arrival from opposite band · {}",
                            info()
                        ),
                    ));
                }
                high = Some(next);
            }
        }
    }
}

fn coherence_band(r: Reading) -> Option<bool> {
    if r.level >= 0.8 {
        Some(true)
    } else if r.level <= 0.5 {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phase::Phases;
    use chrono::Days;

    fn day(n: usize) -> NaiveDate {
        NaiveDate::from_ymd_opt(2020, 1, 1).unwrap() + Days::new(n as u64)
    }
    fn points(degrees: &[f32]) -> Vec<Point> {
        degrees
            .iter()
            .enumerate()
            .map(|(i, &degrees)| Point {
                date: day(i),
                reading: Some(Reading {
                    degrees,
                    level: 0.3,
                    strength: 0.1,
                }),
            })
            .collect()
    }

    #[test]
    fn wrap_is_a_trough_and_a_reversal_uses_its_confirmation_date() {
        let mut events = vec![];
        phase_events(
            &points(&[177., -179., 179., 173., 165., 159., -170., -1., 0., 2.]),
            Settings::default(),
            &mut events,
        );
        let hits: Vec<_> = events.iter().filter(|e| e.kind == Kind::Reversal).collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].date, day(4));
        assert!(hits[0].detail.contains(&format!("Began {}", day(1))));
        assert_eq!(
            events
                .iter()
                .filter(|e| e.title == "Return-cycle crest")
                .map(|e| e.date)
                .collect::<Vec<_>>(),
            vec![day(8)]
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| e.title == "Return-cycle trough")
                .count(),
            3
        );
    }

    #[test]
    fn coherence_requires_opposite_bands_and_resets_after_missing_data() {
        let levels = [0.55, 0.81, 0.78, 0.82, 0.49, 0.53, 0.45, 0.8, 0., 0.4];
        let mut series = points(&[0.; 10]);
        for (p, l) in series.iter_mut().zip(levels) {
            p.reading.as_mut().unwrap().level = l;
        }
        series[8].reading = None;
        let mut events = vec![];
        phase_events(
            &series,
            Settings {
                benchmark: Some(1),
                ..Settings::default()
            },
            &mut events,
        );
        assert_eq!(
            events.iter().map(|e| e.date).collect::<Vec<_>>(),
            vec![day(4), day(7)]
        );
    }

    #[test]
    fn correlation_uses_shared_close_intervals_and_suppresses_repeat_flags() {
        let (mut asset, mut bench) = (vec![], vec![]);
        let (mut x, mut y) = (1., 1.);
        for i in 0..=67 {
            let r = if i % 2 == 0 { 0.01_f64 } else { -0.01_f64 };
            x *= r.exp();
            y *= (if i <= 30 { r } else { -r }).exp();
            asset.push(Quote {
                date: day(2 * i),
                close: x,
            });
            bench.push(Quote {
                date: day(2 * i),
                close: y,
            });
            // This unmatched quote must not affect the comparison.
            asset.push(Quote {
                date: day(2 * i + 1),
                close: 777.,
            });
        }
        let mut events = vec![];
        correlation_events(&asset, &bench, &mut events);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].date, day(120));
        assert!(events[0].detail.contains("−1.00") || events[0].detail.contains("-1.00"));
        for b in &mut bench {
            b.close = 1.;
        }
        events.clear();
        correlation_events(&asset, &bench, &mut events);
        assert!(events.is_empty());
    }

    #[test]
    fn price_uses_prior_returns_and_resets_after_gap() {
        let mut quotes = vec![Quote {
            date: day(0),
            close: 1.,
        }];
        for i in 1..=65 {
            let r = if i == 61 || i == 62 || i == 65 {
                0.2
            } else {
                0.001 * (i % 5) as f64
            };
            quotes.push(Quote {
                date: day(if i == 65 { i + 8 } else { i }),
                close: quotes[i - 1].close * r.exp(),
            });
        }
        let mut events = vec![];
        price_events(&quotes, &mut events);
        assert_eq!(
            events.iter().map(|e| e.date).collect::<Vec<_>>(),
            vec![day(61)]
        );
        for q in &mut quotes {
            q.close = 1.;
        }
        events.clear();
        price_events(&quotes, &mut events);
        assert!(events.is_empty());
    }

    #[test]
    fn bundled_bitcoin_landmarks_match_the_documented_crossings() {
        use std::path::Path;
        let mut data =
            Portfolio::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("data")).unwrap();
        data.assets.retain(|a| a.symbol == "BTC-USD");
        let settings = Settings {
            period: 512,
            cycles: 3,
            benchmark: None,
        };
        let mut phases = Phases::default();
        phases.calculate(&data, settings);
        let events = calculate(&data, 0, settings, &phases.series[0]);
        assert_eq!(
            events
                .iter()
                .filter(|e| e.title == "Return-cycle crest" && e.detail.contains("(forward)"))
                .map(|e| e.date.to_string())
                .collect::<Vec<_>>(),
            [
                "2022-03-11",
                "2023-08-17",
                "2024-07-05",
                "2025-09-17",
                "2026-09-08"
            ]
        );
        assert!(events.iter().any(|e| e.kind == Kind::Price
            && e.date.to_string() == "2023-08-17"
            && e.detail.contains("-7.10%")));
        let self_pair = calculate(
            &data,
            0,
            Settings {
                benchmark: Some(0),
                ..settings
            },
            &phases.series[0],
        );
        assert!(self_pair.iter().all(|e| e.kind == Kind::Price));
    }
}
