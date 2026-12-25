use super::*;
use crate::event_ui::EventPanel;

const CANVAS: Color32 = Color32::from_rgb(15, 21, 27);
const HOVER: Color32 = Color32::from_rgb(35, 46, 52);

fn frame(x: i8, y: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(CANVAS)
        .inner_margin(egui::Margin::symmetric(x, y))
}

// Tabs use their label width for the selection mark, but keep a full touch target.
fn button(ui: &mut egui::Ui, text: &str, active: bool) -> bool {
    let height = ui.spacing().interact_size.y;
    let b =
        egui::Button::new(
            RichText::new(text)
                .size(14.)
                .color(if active { INK } else { MUTED }),
        )
        .frame(false)
        .min_size(vec2(44., height));
    let r = ui.add(b);
    if active {
        let width = ui
            .painter()
            .layout_no_wrap(text.into(), FontId::proportional(14.), INK)
            .size()
            .x;
        let y = r.rect.bottom() - 2.;
        ui.painter().hline(
            r.rect.center().x - width / 2. ..=r.rect.center().x + width / 2.,
            y,
            Stroke::new(1.5_f32, MINT),
        );
    }
    r.clicked()
}

fn dimensions(ui: &mut egui::Ui, view: &mut View) {
    for (d, name) in [(Dimension::Flat, "2D"), (Dimension::Layers, "3D")] {
        if button(ui, name, view.dimension == d) {
            view.dimension = d;
        }
    }
}

fn metrics(ui: &mut egui::Ui, view: &mut View) {
    for (m, name) in [(Mode::Price, "Price"), (Mode::Phase, "FFT phase")] {
        if button(ui, name, view.mode == m) {
            view.mode = m;
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Compare,
    Benchmark,
    Events,
    View,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Compare => "Compare",
            Self::Benchmark => "Benchmark",
            Self::Events => "Events",
            Self::View => "View",
        }
    }

    fn control(
        self,
        ui: &mut egui::Ui,
        view: &mut View,
        events: &mut EventPanel,
        stacked: bool,
        width: f32,
    ) {
        let label = self.label();
        let (r, response) = ui.allocate_exact_size(
            vec2(
                width,
                if stacked {
                    54.
                } else {
                    ui.spacing().interact_size.y.max(34.)
                },
            ),
            egui::Sense::click(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        let p = ui.painter();
        if response.hovered() || response.has_focus() {
            p.rect_filled(r, 4., HOVER);
        }
        let origin = if stacked {
            pos2(r.center().x - 8., r.top() + 9.)
        } else {
            pos2(r.left() + 5., r.center().y - 8.)
        };
        let stroke = Stroke::new(1.5_f32, SUBTLE_INK);
        let mark = |x, y, xx, yy| {
            p.line_segment([origin + vec2(x, y), origin + vec2(xx, yy)], stroke);
        };
        match self {
            Self::Compare => {
                mark(1., 12., 6., 6.);
                mark(6., 6., 10., 9.);
                mark(10., 9., 15., 3.);
                mark(1., 15., 15., 15.);
            }
            Self::Benchmark => {
                mark(3., 1., 3., 16.);
                mark(3., 2., 14., 2.);
                mark(14., 2., 11., 6.);
                mark(11., 6., 14., 9.);
                mark(14., 9., 3., 9.);
            }
            Self::Events => {
                mark(2., 4., 14., 4.);
                mark(14., 4., 14., 14.);
                mark(14., 14., 2., 14.);
                mark(2., 14., 2., 4.);
                mark(5., 1., 5., 6.);
                mark(11., 1., 11., 6.);
                mark(4., 9., 12., 9.);
            }
            Self::View => {
                for (y, x) in [(3., 6.), (8., 11.), (13., 4.)] {
                    mark(1., y, 15., y);
                    p.circle_filled(origin + vec2(x, y), 2.3, SUBTLE_INK);
                }
            }
        }
        let (pos, align, size) = if stacked {
            (
                pos2(r.center().x, r.bottom() - 6.),
                Align2::CENTER_BOTTOM,
                12.,
            )
        } else {
            (pos2(origin.x + 22., r.center().y), Align2::LEFT_CENTER, 14.)
        };
        p.text(pos, align, label, FontId::proportional(size), INK);
        if response.clicked() {
            match self {
                Action::Compare => view.sheet = Some(Sheet::Assets),
                Action::Benchmark => view.sheet = Some(Sheet::Benchmark),
                Action::View => view.sheet = Some(Sheet::Settings),
                Action::Events => {
                    events.open_browser();
                }
            }
        }
    }
}
const SUBTLE_INK: Color32 = Color32::from_rgb(171, 191, 192);
const ACTIONS: [Action; 4] = [
    Action::Compare,
    Action::Benchmark,
    Action::Events,
    Action::View,
];

fn brand(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(23., 22.), egui::Sense::hover());
    let c = r.center();
    for (dy, alpha) in [(-4., 1.), (0., 0.75), (4., 0.55)] {
        let v = c + vec2(0., dy);
        ui.painter().add(egui::Shape::line(
            vec![
                v - vec2(9., 0.),
                v - vec2(0., 4.),
                v + vec2(9., 0.),
                v + vec2(0., 4.),
                v - vec2(9., 0.),
            ],
            Stroke::new(1.3_f32, MINT.gamma_multiply(alpha)),
        ));
    }
    ui.label(RichText::new("Eye").size(22.).color(INK));
}

fn cover_rail(width: f32, height: f32) -> bool {
    width >= 366. && height >= 330. && width / height >= 0.59
}

pub(super) fn header(ctx: &egui::Context, view: &mut View, events: &mut EventPanel) {
    let screen = ctx.content_rect();
    if view.compact && !view.focus {
        if cover_rail(screen.width(), screen.height()) {
            egui::SidePanel::right("tool_rail")
                .resizable(false)
                .exact_width(70.)
                .frame(egui::Frame::NONE.fill(PANEL))
                .show(ctx, |ui| {
                    let with_ranges = screen.height() >= 530.;
                    let reserved = if with_ranges { 220. } else { 0. };
                    ui.add_space(((ui.available_height() - 4. * 58. - reserved) * 0.50).max(4.));
                    for op in ACTIONS {
                        op.control(ui, view, events, true, 70.);
                    }
                    if with_ranges {
                        ui.add_space((ui.available_height() - reserved).max(6.));
                        ui.separator();
                        ui.vertical_centered(|ui| {
                            ui.label(label("Range"));
                            range_buttons(ui, view);
                        });
                    }
                });
        } else {
            egui::TopBottomPanel::bottom("tool_dock")
                .frame(egui::Frame::NONE.fill(PANEL))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        let w = ui.available_width() / 4.;
                        for op in ACTIONS {
                            op.control(ui, view, events, true, w);
                        }
                    });
                });
        }
    }
    egui::TopBottomPanel::top("workspace")
        .frame(frame(12, 2))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                brand(ui);
                if !view.compact {
                    ui.add_space(7.);
                    ui.label(RichText::new("Portfolio").size(16.).color(MUTED));
                }
                if view.focus {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "Exit focus", false) {
                            view.focus = false;
                        }
                    });
                    return;
                }
                if view.compact {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, "FFT phase", view.mode == Mode::Phase) {
                            view.mode = Mode::Phase;
                        }
                        if button(ui, "Price", view.mode == Mode::Price) {
                            view.mode = Mode::Price;
                        }
                    });
                } else {
                    ui.add_space(12.);
                    metrics(ui, view);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (op, w) in [
                            (Action::View, 60.),
                            (Action::Events, 74.),
                            (Action::Benchmark, 100.),
                            (Action::Compare, 89.),
                        ] {
                            op.control(ui, view, events, false, w);
                        }
                    });
                }
            });
        });
}

pub(super) fn unit(data: &Portfolio, view: &View) -> String {
    let asset = &data.assets[view.selected];
    match view.mode {
        Mode::Price if view.dimension == Dimension::Flat && view.comparisons.is_empty() => {
            if asset.symbol == "PEN=X" {
                "PEN per USD".into()
            } else {
                asset.currency.clone()
            }
        }
        Mode::Price => "Window change (%)".into(),
        Mode::Phase => view.phase.benchmark.map_or_else(
            || "Cycle phase (°)".into(),
            |i| format!("Phase vs {} (°)", data.assets[i].symbol),
        ),
    }
}

// Use matched closing dates for both endpoints, including across market calendars.
fn matched_close(a: &Asset, b: &Asset, limit: NaiveDate) -> Option<(NaiveDate, f64, f64)> {
    let mut end = limit;
    loop {
        let x = a.as_of(end)?;
        let y = b.as_of(end)?;
        if x.date == y.date {
            return Some((x.date, x.close, y.close));
        }
        end = x.date.min(y.date);
    }
}
pub(super) fn return_gap(a: &Asset, b: &Asset, start: NaiveDate, day: NaiveDate) -> Option<f64> {
    // A later listing first needs a shared close inside the selected window.
    let first = start
        .max(a.quotes.first()?.date)
        .max(b.quotes.first()?.date);
    let base = matched_close(a, b, start).or_else(|| {
        let from = a.quotes.partition_point(|q| q.date < first);
        a.quotes[from..]
            .iter()
            .take_while(|q| q.date <= day)
            .find_map(|q| {
                let j = b.quotes.binary_search_by_key(&q.date, |p| p.date).ok()?;
                Some((q.date, q.close, b.quotes[j].close))
            })
    })?;
    let (observed, x, y) = matched_close(a, b, day)?;
    (observed >= start && observed >= base.0).then(|| 100. * (x / base.1 - y / base.2))
}

fn cursor_value(
    i: usize,
    date: NaiveDate,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &View,
) -> Option<String> {
    if view.mode == Mode::Phase {
        return phases.at(i, date).map(|(_, r)| degrees(r.degrees));
    }
    let asset = &data.assets[i];
    let close = asset.as_of(date)?.close;
    if view.dimension == Dimension::Flat && view.comparisons.is_empty() {
        let precision = if asset.category == "FX" { 4 } else { 2 };
        Some(format!("{close:.precision$}"))
    } else {
        Some(pct(chart.windows[i]?.change(close)))
    }
}

pub(super) fn heading(
    ctx: &egui::Context,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &mut View,
) {
    let asset = &data.assets[view.selected];
    let (start, end) = view.timeline.dates(data);
    let date = data.start + Days::new(view.timeline.inspected() as u64);
    let value = cursor_value(view.selected, date, data, chart, phases, view);
    let metric = match view.mode {
        Mode::Phase if view.phase.benchmark.is_some() => "relative phase".into(),
        Mode::Phase => "cycle phase".into(),
        Mode::Price if view.dimension == Dimension::Flat && view.comparisons.is_empty() => {
            unit(data, view)
        }
        Mode::Price => "window return".into(),
    };
    let title = egui::TopBottomPanel::top("chart_title")
        .frame(frame(if view.compact { 14 } else { 20 }, 6))
        .show_separator_line(false);
    title.show(ctx, |ui| {
        let target_height = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = 18.;
        let size = if ctx.content_rect().height() < 470. {
            19.
        } else {
            26.
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(&asset.symbol)
                    .size(size)
                    .strong()
                    .color(tint(asset)),
            );
            ui.label(
                RichText::new(value.as_deref().unwrap_or("—"))
                    .size(size)
                    .color(INK),
            );
            ui.label(label(metric));
            if !view.compact {
                ui.label(label(&asset.name));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = 16.;
            ui.label(label(format!("As of {}", date.format("%d %b %Y"))));
            if !view.compact {
                ui.separator();
                ui.label(label(format!(
                    "{} – {}",
                    start.format("%d %b %y"),
                    end.format("%d %b %y")
                )));
            }
            if view.compact && view.mode == Mode::Price {
                ui.label(label(format!("· {} days", (end - start).num_days() + 1)));
            }
            if view.mode == Mode::Phase {
                ui.label(label(format!(
                    "· {} sessions × {}",
                    view.phase.period, view.phase.cycles
                )));
            }
            if let Some(i) = view.phase.benchmark {
                let bench = &data.assets[i];
                let caption = if view.mode == Mode::Price {
                    let spread = return_gap(asset, bench, start, date)
                        .map_or_else(|| "—".into(), |v| format!("{v:+.2}"));
                    format!("{spread} pp vs {}", bench.symbol)
                } else {
                    format!("vs {}", bench.symbol)
                };
                ui.label(RichText::new(caption).size(12.).color(MINT));
            }
        });
        if view.dimension == Dimension::Layers && view.all_layers {
            ui.label(label(format!("{} portfolio layers", data.assets.len())));
        } else if !view.comparisons.is_empty()
            && !(view.dimension == Dimension::Layers && view.solo)
        {
            let mut picked = None;
            let legend = egui::ScrollArea::horizontal()
                .id_salt("chart_key")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            legend.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.;
                    for i in std::iter::once(view.selected).chain(view.comparisons.iter().copied())
                    {
                        let a = &data.assets[i];
                        let value = cursor_value(i, date, data, chart, phases, view)
                            .unwrap_or_else(|| "—".into());
                        let label = RichText::new(format!("● {}  {value}", a.symbol))
                            .size(13.)
                            .color(tint(a));
                        if ui
                            .add(
                                egui::Button::new(label)
                                    .frame(false)
                                    .min_size(vec2(44., target_height)),
                            )
                            .clicked()
                        {
                            picked = Some(i);
                        }
                    }
                });
            });
            if let Some(i) = picked {
                view.choose(i);
            }
        }
    });
}
fn range_buttons(ui: &mut egui::Ui, view: &mut View) {
    for (days, name) in [(30., "1M"), (90., "3M"), (365., "1Y")] {
        if button(ui, name, (view.timeline.span - days).abs() < 0.5) {
            view.timeline.latest_days(days);
        }
    }
    if button(ui, "10Y", view.timeline.span == view.timeline.total) {
        view.timeline.fit_history();
    }
}
fn zoom_controls(ui: &mut egui::Ui, view: &mut View) {
    if button(ui, "−", false) {
        view.timeline.zoom(1. / 1.4);
    }
    if button(ui, "+", false) {
        view.timeline.zoom(1.4);
    }
    if button(ui, "Latest", false) {
        view.latest();
    }
    if view.dimension == Dimension::Layers
        && (view.compact || ui.input(|i| i.has_touch_screen()))
        && button(ui, "Orbit", view.touch_orbit)
    {
        view.touch_orbit = !view.touch_orbit;
    }
}
pub(super) fn navigation(ctx: &egui::Context, data: &Portfolio, view: &mut View, overview: bool) {
    let screen = ctx.content_rect();
    let presets =
        !view.compact || (screen.height() >= 530. && !cover_rail(screen.width(), screen.height()));
    if view.focus || !presets && !overview {
        return;
    }
    egui::TopBottomPanel::bottom("navigation")
        .frame(frame(14, 4))
        .show(ctx, |ui| {
            if presets {
                ui.horizontal_wrapped(|ui| {
                    range_buttons(ui, view);
                    if view.compact {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if button(ui, "Latest", false) {
                                view.latest();
                            }
                        });
                    } else {
                        ui.separator();
                        zoom_controls(ui, view);
                    }
                });
            }
            if overview {
                time_rail(ui, data, view);
            }
        });
}

pub(super) fn readout(
    ctx: &egui::Context,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &mut View,
    expanded: bool,
) {
    let date = data.start + Days::new(view.timeline.inspected() as u64);
    let a = &data.assets[view.selected];
    let value = if view.mode == Mode::Phase {
        phases.at(view.selected, date).map(|(day, r)| {
            let level = if view.phase.benchmark.is_some() {
                format!("Coherence {:.2}", r.level)
            } else {
                format!("Amplitude {:.3}%", r.level)
            };
            (day, format!("{}   {level}", degrees(r.degrees)))
        })
    } else {
        a.as_of(date)
            .zip(chart.windows[view.selected])
            .map(|(q, w)| {
                let digits = if a.category == "FX" { 4 } else { 2 };
                (
                    q.date,
                    format!(
                        "{:.*} {}   {}",
                        digits,
                        q.close,
                        a.currency,
                        pct(w.change(q.close))
                    ),
                )
            })
    };
    egui::TopBottomPanel::bottom("reading")
        .frame(frame(12, 6))
        .show(ctx, |ui| {
            if expanded {
                let mut day = view.timeline.inspected();
                ui.horizontal(|ui| {
                    ui.label(label("Inspect date"));
                    ui.spacing_mut().slider_width = (ui.available_width() - 12.).max(44.);
                    if ui
                        .add(egui::Slider::new(&mut day, view.timeline.days()).show_value(false))
                        .changed()
                    {
                        view.timeline.inspect(day);
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(label(date.format("%d %b %Y").to_string()));
                if let Some((day, value)) = value {
                    ui.label(RichText::new(value).monospace().color(tint(a)));
                    if day != date {
                        ui.label(label(format!("Observed {}", day.format("%d %b"))));
                    }
                } else {
                    ui.label(label("No observation"));
                }
                if !expanded && button(ui, "Hide", false) {
                    view.show_readout = false;
                }
            });
        });
}

pub(super) fn asset_strip(ctx: &egui::Context, data: &Portfolio, view: &mut View) {
    egui::TopBottomPanel::top("asset_strip")
        .frame(frame(12, 0))
        .show(ctx, |ui| {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, a) in data.assets.iter().enumerate() {
                        if button(ui, &a.symbol, i == view.selected) {
                            view.choose(i);
                        }
                    }
                });
            });
        });
}

fn asset_choices(ui: &mut egui::Ui, data: &Portfolio, view: &mut View, benchmark: bool) {
    if benchmark {
        if ui
            .selectable_label(view.phase.benchmark.is_none(), "None")
            .clicked()
        {
            view.phase.benchmark = None;
            ui.close();
        }
    } else {
        ui.label(label("Tap a ticker to inspect it. Add peers to the chart."));
    }
    for (i, asset) in data.assets.iter().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                let active = if benchmark {
                    view.phase.benchmark == Some(i)
                } else {
                    i == view.selected
                };
                let reserve = if benchmark { 0. } else { 82. };
                let title_width = (ui.available_width() - reserve).max(44.);
                let (row, response) =
                    ui.allocate_exact_size(vec2(title_width, 46.), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &asset.symbol)
                });
                let painter = ui.painter_at(row);
                if active || response.hovered() || response.has_focus() {
                    painter.rect_filled(row, 3., HOVER);
                }
                painter.text(
                    row.left_top() + vec2(8., 4.),
                    Align2::LEFT_TOP,
                    &asset.symbol,
                    FontId::monospace(15.),
                    tint(asset),
                );
                painter.text(
                    row.left_top() + vec2(8., 25.),
                    Align2::LEFT_TOP,
                    &asset.name,
                    FontId::proportional(12.),
                    MUTED,
                );
                if response.clicked() {
                    if benchmark {
                        view.phase.benchmark = Some(i);
                        ui.close();
                    } else {
                        view.choose(i);
                    }
                }
                if !benchmark {
                    if i == view.selected {
                        ui.label(label("Inspecting"));
                    } else {
                        let added = view.comparisons.contains(&i);
                        if button(ui, if added { "Remove" } else { "Add" }, added) {
                            view.toggle_peer(i);
                        }
                    }
                }
            })
        });
    }
}

fn view_options(ui: &mut egui::Ui, view: &mut View) {
    ui.horizontal(|ui| {
        ui.label(label("Projection"));
        dimensions(ui, view);
    });
    if view.dimension == Dimension::Layers {
        ui.horizontal_wrapped(|ui| {
            for (name, solo, all) in [
                ("Compared", false, false),
                ("Portfolio", false, true),
                ("Solo", true, false),
            ] {
                if button(ui, name, view.solo == solo && view.all_layers == all) {
                    view.solo = solo;
                    view.all_layers = all;
                }
            }
        });
    }
    if view.mode == Mode::Phase {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("period")
                .selected_text(format!("{} sessions", view.phase.period))
                .show_ui(ui, |ui| {
                    for n in PERIODS {
                        ui.selectable_value(&mut view.phase.period, n, format!("{n} sessions"));
                    }
                });
            egui::ComboBox::from_id_salt("cycles")
                .selected_text(format!("{} cycles", view.phase.cycles))
                .show_ui(ui, |ui| {
                    for n in WINDOW_CYCLES {
                        ui.selectable_value(&mut view.phase.cycles, n, format!("{n} cycles"));
                    }
                });
        });
        ui.label(label(format!(
            "{} prior returns per phase estimate",
            view.phase.required_returns()
        )));
    }
    if view.compact {
        ui.separator();
        ui.label(label("Date range"));
        ui.horizontal_wrapped(|ui| range_buttons(ui, view));
        ui.horizontal_wrapped(|ui| zoom_controls(ui, view));
    }
    ui.separator();
    ui.label(label("Visible panels"));
    let p = &mut view.panels[view.compact as usize];
    egui::Grid::new("panel_options")
        .num_columns(2)
        .show(ui, |ui| {
            ui.checkbox(&mut p.assets, "Watchlist");
            if ui.checkbox(&mut p.inspector, "Inspector").changed() {
                view.show_readout = false;
            }
            ui.end_row();
            ui.checkbox(&mut p.events, "Event markers");
            ui.checkbox(&mut p.overview, "Timeline overview");
            ui.end_row();
        });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button("Focus chart").clicked() {
            view.focus = true;
            ui.close();
        }
        if button(ui, "Reset view", false) {
            view.reset_camera();
            view.timeline.reset_spacing();
            ui.close();
        }
    });
}

pub(super) fn sheet(ctx: &egui::Context, data: &Portfolio, view: &mut View) {
    let Some(sheet) = view.sheet else { return };
    let screen = ctx.content_rect();
    let width = (screen.width() - 8.).min(448.);
    let height = (screen.height() * 0.83).min(match sheet {
        Sheet::Settings => {
            if view.compact {
                560.
            } else {
                440.
            }
        }
        _ => 668.,
    });
    let (pivot, position) = if view.compact {
        (Align2::CENTER_BOTTOM, screen.center_bottom() - vec2(0., 4.))
    } else {
        (Align2::CENTER_CENTER, screen.center())
    };
    let id = egui::Id::new("chart_sheet");
    let res = egui::Modal::new(id)
        .area(
            egui::Area::new(id)
                .kind(egui::UiKind::Modal)
                .sense(egui::Sense::hover())
                .order(egui::Order::Foreground)
                .pivot(pivot)
                .fixed_pos(position)
                .default_size(vec2(width, height)),
        )
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(PANEL)
                .inner_margin(14),
        )
        .show(ctx, |ui| {
            ui.set_width(width - 30.);
            ui.horizontal(|ui| {
                ui.heading(match sheet {
                    Sheet::Assets => "Compare assets",
                    Sheet::Benchmark => "Benchmark",
                    Sheet::Settings => "Chart view",
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Done", false) {
                        ui.close();
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(sheet as u8)
                .max_height((height - 42. - ui.spacing().interact_size.y).max(52.))
                .show(ui, |ui| match sheet {
                    Sheet::Settings => view_options(ui, view),
                    Sheet::Assets | Sheet::Benchmark => {
                        asset_choices(ui, data, view, sheet == Sheet::Benchmark)
                    }
                });
        });
    if res.should_close() {
        view.sheet = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Quote;

    #[test]
    fn benchmark_gap_uses_shared_start_and_end_closes() {
        let start = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        let day = |offset| start + Days::new(offset);
        let asset = |closes: &[(u64, f64)]| Asset {
            symbol: "A".into(),
            name: "Asset".into(),
            category: "Stock".into(),
            currency: "USD".into(),
            rgb: [0; 3],
            quotes: closes
                .iter()
                .map(|&(offset, close)| Quote {
                    date: day(offset),
                    close,
                })
                .collect(),
        };
        let a = asset(&[(1, 50.), (2, 90.), (3, 55.), (4, 80.)]);
        let b = asset(&[(0, 20.), (1, 10.), (3, 12.), (5, 15.)]);
        for first in [0, 1, 2] {
            let gap = return_gap(&a, &b, day(first), day(4)).unwrap();
            assert!((gap + 10.).abs() < 1e-10);
        }
        assert!(return_gap(&a, &b, day(0), day(0)).is_none());
        assert!(return_gap(&a, &asset(&[(5, 20.)]), day(0), day(5)).is_none());
    }
}
