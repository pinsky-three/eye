use super::*;
use std::sync::Arc;

#[derive(PartialEq)]
struct Key {
    plot: egui::Rect,
    density: f32,
    left: f64,
    span: f64,
    selected: usize,
    comparisons: Vec<usize>,
    metric: Mode,
    settings: Settings,
}

#[derive(Default)]
pub(crate) struct FlatChart {
    key: Option<Key>,
    lines: Arc<egui::Mesh>,
    low: f64,
    high: f64,
    tick: f64,
    empty: bool,
}

pub(super) fn bounds(rect: egui::Rect) -> egui::Rect {
    let gutter = if rect.width() < 480. { 49. } else { 62. };
    egui::Rect::from_min_max(rect.min + vec2(gutter, 12.), rect.max - vec2(14., 30.))
}

fn nice_step(raw: f64) -> f64 {
    let mag = 10_f64.powf(raw.log10().floor());
    [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|n| n * mag)
        .find(|n| *n >= raw)
        .unwrap_or(mag * 10.)
}

// Collapse dense price samples in a physical pixel column. Preserve the endpoints
// and both extrema in time order so short-lived peaks remain visible.
fn reduce_price_line(points: &mut Vec<egui::Pos2>, density: f32) {
    let mut read = 0;
    let mut write = 0;
    while read < points.len() {
        let column = (points[read].x * density).floor();
        let mut end = read + 1;
        let (mut low, mut high) = (read, read);
        while end < points.len() && (points[end].x * density).floor() == column {
            if points[end].y < points[low].y {
                low = end;
            }
            if points[end].y > points[high].y {
                high = end;
            }
            end += 1;
        }
        let mut previous = None;
        for index in [read, low.min(high), low.max(high), end - 1] {
            if previous != Some(index) {
                points[write] = points[index];
                write += 1;
                previous = Some(index);
            }
        }
        read = end;
    }
    points.truncate(write);
}

// One retained mesh holds every line segment, including per-vertex phase strength.
fn segment(mesh: &mut egui::Mesh, a: egui::Pos2, b: egui::Pos2, colors: [Color32; 2], width: f32) {
    let d = b - a;
    if d.length_sq() < 0.0001 {
        return;
    }
    let side = d.normalized().rot90() * (width / 2.);
    let first = mesh.vertices.len() as u32;
    for (p, color) in [(a, colors[0]), (b, colors[1])] {
        mesh.colored_vertex(p - side, color);
        mesh.colored_vertex(p + side, color);
    }
    mesh.add_triangle(first, first + 1, first + 2);
    mesh.add_triangle(first + 2, first + 1, first + 3);
}

impl FlatChart {
    fn rebuild(&mut self, data: &Portfolio, chart: &Chart, phases: &Phases, view: &View, key: Key) {
        let plot = key.plot;
        let (start, end) = view.timeline.dates(data);
        let series = view
            .comparisons
            .iter()
            .copied()
            .chain(std::iter::once(view.selected));
        let relative = !view.comparisons.is_empty();
        let value = |i: usize, close: f64| {
            if relative {
                chart.windows[i].map_or(0., |w| w.change(close))
            } else {
                close
            }
        };
        (self.low, self.high, self.tick) = (-180., 180., 90.);
        if view.mode == Mode::Price {
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for i in series.clone() {
                let quotes = &data.assets[i].quotes;
                if chart.windows[i].is_none() {
                    continue;
                }
                let a = quotes.partition_point(|q| q.date < start).saturating_sub(1);
                let b = (quotes.partition_point(|q| q.date <= end) + 1).min(quotes.len());
                for (j, q) in quotes[a..b].iter().enumerate() {
                    let x = data.day_center(q.date);
                    let edge = x.clamp(view.timeline.left, view.timeline.right());
                    let neighbor = if x < edge {
                        quotes.get(a + j + 1)
                    } else if x > edge {
                        (a + j).checked_sub(1).map(|n| &quotes[n])
                    } else {
                        None
                    };
                    // An off-screen close contributes only the interpolated value at the boundary.
                    let close = neighbor.map_or(q.close, |n| {
                        q.close
                            + (n.close - q.close)
                                * ((edge - x) / (data.day_center(n.date) - x)).clamp(0., 1.)
                    });
                    let v = value(i, close);
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            if !lo.is_finite() {
                lo = 0.;
                hi = 1.;
            }
            if hi == lo {
                let pad = (lo.abs() * 0.005).max(0.01);
                lo -= pad;
                hi += pad;
            }
            let divisions = (plot.height() / 72.).clamp(2., 6.) as f64;
            self.tick = nice_step((hi - lo) / divisions);
            let floor = if relative { -100. } else { 0. };
            self.low = ((lo / self.tick).floor() * self.tick).max(floor);
            self.high = (hi / self.tick).ceil() * self.tick;
        }
        let pos = |date, y| {
            pos2(
                plot.left() + plot.width() * view.timeline.fraction(data.day_center(date)),
                self.y(plot, y),
            )
        };
        let mut mesh = egui::Mesh::default();
        for i in series {
            let asset = &data.assets[i];
            let color = tint(asset);
            let width = if i == view.selected { 2.5 } else { 1.6 };
            if view.mode == Mode::Price {
                if chart.windows[i].is_none() {
                    continue;
                }
                let quotes = &asset.quotes;
                let a = quotes.partition_point(|q| q.date < start).saturating_sub(1);
                let b = (quotes.partition_point(|q| q.date <= end) + 1).min(quotes.len());
                let mut line: Vec<_> = quotes[a..b]
                    .iter()
                    .map(|q| pos(q.date, value(i, q.close)))
                    .collect();
                if line.len() as f32 > 4. * plot.width() * key.density {
                    reduce_price_line(&mut line, key.density);
                }
                if let [point] = line.as_slice() {
                    let p = *point;
                    line = vec![p - vec2(1., 0.), p + vec2(1., 0.)];
                }
                let path = egui::epaint::PathShape::line(line, Stroke::new(width, color));
                let mut tessellator =
                    egui::epaint::Tessellator::new(key.density, Default::default(), [1, 1], vec![]);
                tessellator.tessellate_path(&path, &mut mesh);
            } else {
                let points = &phases.series[i];
                let a = points.partition_point(|p| p.date < start).saturating_sub(1);
                let b = (points.partition_point(|p| p.date <= end) + 1).min(points.len());
                for (idx, p) in points[a..b].iter().enumerate() {
                    let Some(r) = p.reading else { continue };
                    let from = pos(p.date, f64::from(r.degrees));
                    if from.x > plot.right() {
                        break;
                    }
                    let tone = |s: f32| color.gamma_multiply(0.22 + 0.78 * s.clamp(0., 1.).sqrt());
                    let Some((q, s)) = points.get(a + idx + 1).and_then(|q| Some((q, q.reading?)))
                    else {
                        if from.x >= plot.left()
                            && (idx == 0 || points[a + idx - 1].reading.is_none())
                        {
                            segment(
                                &mut mesh,
                                from - vec2(1., 0.),
                                from + vec2(1., 0.),
                                [tone(r.strength); 2],
                                width,
                            );
                        }
                        continue;
                    };
                    let to = pos(q.date, f64::from(s.degrees));
                    if to.x < plot.left() {
                        continue;
                    }
                    if let Some((t, edge)) = crate::scene::wrap_crossing(r.degrees, s.degrees) {
                        let x = from.x + t * (to.x - from.x);
                        let color = tone(r.strength + t * (s.strength - r.strength));
                        segment(
                            &mut mesh,
                            from,
                            pos2(x, self.y(plot, edge.into())),
                            [tone(r.strength), color],
                            width,
                        );
                        segment(
                            &mut mesh,
                            pos2(x, self.y(plot, (-edge).into())),
                            to,
                            [color, tone(s.strength)],
                            width,
                        );
                    } else {
                        segment(
                            &mut mesh,
                            from,
                            to,
                            [tone(r.strength), tone(s.strength)],
                            width,
                        );
                    }
                }
            }
        }
        self.empty = mesh.vertices.is_empty();
        self.lines = Arc::new(mesh);
        self.key = Some(key);
    }

    fn y(&self, rect: egui::Rect, v: f64) -> f32 {
        rect.bottom() - ((v - self.low) / (self.high - self.low)) as f32 * rect.height()
    }

    pub(super) fn paint(
        &mut self,
        painter: &egui::Painter,
        plot: egui::Rect,
        data: &Portfolio,
        chart: &Chart,
        phases: &Phases,
        view: &View,
    ) {
        if !plot.is_positive() {
            return;
        }
        let t = &view.timeline;
        let key = Key {
            plot,
            density: painter.ctx().pixels_per_point(),
            left: t.left,
            span: t.span,
            selected: view.selected,
            comparisons: view.comparisons.clone(),
            metric: view.mode,
            settings: view.phase,
        };
        if self.key.as_ref() != Some(&key) {
            self.rebuild(data, chart, phases, view, key);
        }
        let font = FontId::monospace(12.);
        let first_tick = (self.low / self.tick).ceil() as i64;
        let last_tick = (self.high / self.tick).floor() as i64;
        for n in first_tick..=last_tick {
            let v = n as f64 * self.tick;
            let y = self.y(plot, v);
            let digits = (-(self.tick.log10()).floor() + 1.).clamp(0., 6.) as usize;
            let number = if view.mode == Mode::Phase {
                format!("{v:.0}°")
            } else if v.abs() >= 1_000_000. {
                format!("{:.1}M", v / 1_000_000.)
            } else if v.abs() >= 10_000. || (!view.comparisons.is_empty() && v.abs() >= 1_000.) {
                let k = v / 1_000.;
                if k.fract().abs() < 1e-6 {
                    format!("{k:.0}k")
                } else {
                    format!("{k:.1}k")
                }
            } else {
                format!("{v:.digits$}")
            };
            let number = if view.mode == Mode::Price && !view.comparisons.is_empty() {
                format!("{number}%")
            } else {
                number
            };
            let grid = if v.abs() < self.tick * 0.001 {
                MUTED.gamma_multiply(0.55)
            } else {
                LINE
            };
            painter.hline(plot.x_range(), y, Stroke::new(1_f32, grid));
            painter.text(
                pos2(plot.left() - 6., y),
                Align2::RIGHT_CENTER,
                number,
                font.clone(),
                MUTED,
            );
        }
        let ticks = (plot.width() / 96.).floor().clamp(1., 6.) as usize;
        let mut last = None;
        for n in 0..=ticks {
            let f = n as f64 / ticks as f64;
            let day = (t.left + t.span * f)
                .floor()
                .clamp(*t.days().start() as f64, *t.days().end() as f64)
                as u64;
            if last == Some(day) {
                continue;
            }
            last = Some(day);
            let x = plot.left() + plot.width() * f as f32;
            let align = if n == 0 {
                Align2::LEFT_TOP
            } else if n == ticks {
                Align2::RIGHT_TOP
            } else {
                Align2::CENTER_TOP
            };
            let date = data.start + Days::new(day);
            painter.text(
                pos2(x, plot.bottom() + 6.),
                align,
                date.format(if t.span > 365. { "%b %y" } else { "%d %b" })
                    .to_string(),
                font.clone(),
                MUTED,
            );
        }
        let clipped = painter.with_clip_rect(plot.intersect(painter.clip_rect()));
        clipped.add(egui::Shape::Mesh(self.lines.clone()));
        if self.empty {
            let message = if view.mode == Mode::Price {
                "No closes in this range".into()
            } else {
                format!(
                    "No estimate · {} returns needed",
                    view.phase.required_returns()
                )
            };
            painter.text(
                plot.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(14.),
                MUTED,
            );
        }
        let date = data.start + Days::new(t.inspected() as u64);
        let x = plot.left() + plot.width() * t.fraction(data.day_center(date));
        clipped.vline(
            x,
            plot.y_range(),
            Stroke::new(1_f32, MUTED.gamma_multiply(0.4)),
        );
        for i in view
            .comparisons
            .iter()
            .copied()
            .chain(std::iter::once(view.selected))
        {
            let asset = &data.assets[i];
            let sample = match view.mode {
                Mode::Phase => phases.at(i, date).map(|(d, r)| (d, r.degrees.into())),
                Mode::Price => asset.as_of(date).zip(chart.windows[i]).map(|(q, w)| {
                    (
                        q.date,
                        if view.comparisons.is_empty() {
                            q.close
                        } else {
                            w.change(q.close)
                        },
                    )
                }),
            };
            if let Some((day, v)) = sample {
                let p = pos2(
                    plot.left() + plot.width() * t.fraction(data.day_center(day)),
                    self.y(plot, v),
                );
                clipped.circle_filled(p, 3.7, PANEL);
                clipped.circle_stroke(p, 3.2, Stroke::new(1.7_f32, tint(asset)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Quote;

    #[test]
    fn dense_price_columns_keep_spikes_and_boundary_samples_in_order() {
        let mut line = vec![
            pos2(0., 1.),
            pos2(0.1, 8.),
            pos2(0.2, 5.),
            pos2(0.3, -2.),
            pos2(0.4, 4.),
            pos2(1., 7.),
        ];
        reduce_price_line(&mut line, 2.);
        assert_eq!(
            line,
            [
                pos2(0., 1.),
                pos2(0.1, 8.),
                pos2(0.3, -2.),
                pos2(0.4, 4.),
                pos2(1., 7.)
            ]
        );
    }

    #[test]
    fn phone_switches_between_quoted_prices_and_window_returns() {
        let start = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        let end = start + Days::new(1);
        let asset = |symbol: &str, base: f64, last: f64| Asset {
            symbol: symbol.into(),
            name: symbol.into(),
            category: "Stock".into(),
            currency: "USD".into(),
            rgb: [100, 200, 250],
            quotes: vec![
                Quote {
                    date: start,
                    close: base,
                },
                Quote {
                    date: end,
                    close: last,
                },
            ],
        };
        let data = Portfolio {
            assets: vec![asset("A", 100., 110.), asset("B", 5000., 4500.)],
            start,
            end,
        };
        let mut view = View::new(&data, (390, 844));
        let mut chart = Chart::new(&data);
        chart.update(&data, (start, end), &[0, 1]);
        let phases = Phases::default();
        let mut flat = FlatChart::default();
        let draw = |flat: &mut FlatChart, view: &View| {
            flat.rebuild(
                &data,
                &chart,
                &phases,
                view,
                Key {
                    plot: egui::Rect::from_min_size(pos2(0., 0.), vec2(300., 420.)),
                    density: 2.,
                    left: view.timeline.left,
                    span: view.timeline.span,
                    selected: view.selected,
                    comparisons: view.comparisons.clone(),
                    metric: view.mode,
                    settings: view.phase,
                },
            );
        };
        assert!(view.dimension == Dimension::Flat && view.mode == Mode::Price);
        draw(&mut flat, &view);
        assert!(flat.low >= 95. && flat.high <= 115. && !flat.empty);
        view.toggle_peer(1);
        draw(&mut flat, &view);
        assert!(flat.low <= -9.99 && flat.high >= 9.99 && flat.high < 20.);
        assert_eq!(controls::unit(&data, &view), "Window change (%)");
        view.choose(1);
        assert_eq!(view.comparisons, [0]);
        assert!(view.visible(0) && view.visible(1));
        view.toggle_peer(0);
        draw(&mut flat, &view);
        assert!(view.comparisons.is_empty() && flat.low >= 4000. && flat.high >= 5000.);
        assert_eq!(controls::unit(&data, &view), "USD");
        assert!(View::new(&data, (1280, 800)).dimension == Dimension::Flat);

        let mut long_range = data;
        long_range.assets[0].quotes[1].close = 10_000.;
        view.toggle_peer(0);
        let mut chart = Chart::new(&long_range);
        chart.update(&long_range, (start, end), &[0, 1]);
        let key = flat.key.take().unwrap();
        flat.rebuild(&long_range, &chart, &phases, &view, key);
        assert_eq!(flat.low, -100.);
        assert!(flat.high >= 9900.);
    }
}
