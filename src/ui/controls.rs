use super::*;

const CANVAS: Color32 = Color32::from_rgb(15, 21, 27);

fn frame(x: i8, y: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(CANVAS)
        .inner_margin(egui::Margin::symmetric(x, y))
}

fn button(ui: &mut egui::Ui, text: &str, active: bool) -> bool {
    ui.add(
        egui::Button::new(text)
            .selected(active)
            .min_size(ui.spacing().interact_size),
    )
    .clicked()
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

fn asset_button(ui: &mut egui::Ui, data: &Portfolio, view: &mut View) {
    let a = &data.assets[view.selected];
    if ui
        .button(RichText::new(format!("{}  ›", a.symbol)).color(tint(a)))
        .clicked()
    {
        view.sheet = Some(Sheet::Assets);
    }
}

pub(super) fn header(ctx: &egui::Context, data: &Portfolio, view: &mut View) {
    let one_row = !view.compact || ctx.content_rect().width() >= 640.;
    egui::TopBottomPanel::top("toolbar")
        .frame(frame(12, 4))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(21., 20.), egui::Sense::hover());
                let c = r.center();
                for (dy, alpha) in [(-4., 1.), (0., 0.75), (4., 0.55)] {
                    let p = c + vec2(0., dy);
                    ui.painter().add(egui::Shape::line(
                        vec![
                            p - vec2(9., 0.),
                            p - vec2(0., 4.),
                            p + vec2(9., 0.),
                            p + vec2(0., 4.),
                            p - vec2(9., 0.),
                        ],
                        Stroke::new(1.3_f32, MINT.gamma_multiply(alpha)),
                    ));
                }
                ui.label(RichText::new("Eye").size(21.).color(MINT).strong());
                ui.separator();
                ui.label(RichText::new("Portfolio").size(17.).color(INK));
                if one_row && !view.focus {
                    if view.compact {
                        asset_button(ui, data, view);
                    }
                    metrics(ui, view);
                    ui.separator();
                    dimensions(ui, view);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(
                        ui,
                        if view.focus { "Exit focus" } else { "Focus" },
                        view.focus,
                    ) {
                        view.focus = !view.focus;
                        view.sheet = None;
                    }
                    if !view.focus && ui.button("Settings").clicked() {
                        view.sheet = Some(Sheet::Settings);
                    }
                    if !view.compact && !view.focus && ui.button("Assets").clicked() {
                        view.sheet = Some(Sheet::Assets);
                    }
                });
            });
            if !one_row && !view.focus {
                ui.horizontal(|ui| {
                    asset_button(ui, data, view);
                    metrics(ui, view);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (d, name) in [(Dimension::Layers, "3D"), (Dimension::Flat, "2D")] {
                            if button(ui, name, view.dimension == d) {
                                view.dimension = d;
                            }
                        }
                    });
                });
            }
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

pub(super) fn heading(
    ctx: &egui::Context,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &mut View,
) {
    let asset = &data.assets[view.selected];
    let (start, end) = view.timeline.dates(data);
    egui::TopBottomPanel::top("chart_title")
        .frame(frame(if view.compact { 12 } else { 18 }, 5))
        .show_separator_line(false)
        .show(ctx, |ui| {
            if view.compact {
                ui.spacing_mut().interact_size.y = 20.;
            }
            let metric = if view.mode == Mode::Phase {
                "FFT phase"
            } else {
                "Price history"
            };
            if !view.compact {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(metric).strong().size(26.).color(INK));
                    if !view.focus
                        && view.dimension == Dimension::Layers
                        && button(ui, "Solo asset", view.solo)
                    {
                        view.solo = !view.solo;
                    }
                });
            }
            if view.compact && ctx.content_rect().height() >= 500. {
                let day = data.start + Days::new(view.timeline.inspected() as u64);
                let value = match view.mode {
                    Mode::Phase => phases
                        .at(view.selected, day)
                        .map(|(_, r)| degrees(r.degrees)),
                    Mode::Price => {
                        asset
                            .as_of(day)
                            .zip(chart.windows[view.selected])
                            .map(|(q, w)| {
                                if view.dimension == Dimension::Flat && view.comparisons.is_empty()
                                {
                                    format!(
                                        "{:.*}",
                                        if asset.category == "FX" { 4 } else { 2 },
                                        q.close
                                    )
                                } else {
                                    pct(w.change(q.close))
                                }
                            })
                    }
                };
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(value.as_deref().unwrap_or("—"))
                            .size(28.)
                            .strong()
                            .color(INK),
                    );
                    ui.label(label(unit(data, view)));
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&asset.symbol).color(tint(asset)).strong());
                if view.compact || view.dimension == Dimension::Flat {
                    for &i in &view.comparisons {
                        ui.label(
                            RichText::new(&data.assets[i].symbol).color(tint(&data.assets[i])),
                        );
                    }
                }
                if !view.compact || ctx.content_rect().height() < 500. {
                    ui.label(label(unit(data, view)));
                }
                if view.mode == Mode::Phase {
                    ui.label(label(format!(
                        "{} sessions × {}",
                        view.phase.period, view.phase.cycles
                    )));
                }
                ui.label(label(format!(
                    "{} – {}",
                    start.format("%d %b %y"),
                    end.format("%d %b %y")
                )));
            });
            if !view.compact && view.mode == Mode::Phase {
                ui.label(label(if view.phase.benchmark.is_some() {
                    "Positive = asset leads   ·   Opacity = coherence"
                } else {
                    "0° = crest   ·   Opacity = relative amplitude"
                }));
            }
        });
}

pub(super) fn navigation(ctx: &egui::Context, data: &Portfolio, view: &mut View, overview: bool) {
    egui::TopBottomPanel::bottom("navigation")
        .frame(frame(12, 3))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if button(ui, "−", false) {
                    view.timeline.zoom(1. / 1.4);
                }
                if button(ui, "+", false) {
                    view.timeline.zoom(1.4);
                }
                if button(ui, "10Y", view.timeline.span == view.timeline.total) {
                    view.timeline.fit_history();
                }
                if button(ui, "Latest", false) {
                    view.latest();
                }
                if view.dimension == Dimension::Layers
                    && (view.compact || ctx.input(|i| i.has_touch_screen()))
                    && button(ui, "Orbit", view.touch_orbit)
                {
                    view.touch_orbit = !view.touch_orbit;
                }
                if !view.compact {
                    if ui.button("Reset view").clicked() {
                        view.reset_camera();
                        view.timeline.reset_spacing();
                    }
                    if ui.available_width() > 190. {
                        ui.label(label(if view.dimension == Dimension::Flat {
                            "Drag to pan"
                        } else {
                            "Scroll through time · Drag to orbit"
                        }));
                    }
                }
            });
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
            ui.spacing_mut().interact_size.y = 20.;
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

fn ui_row_height(ctx: &egui::Context) -> f32 {
    let spacing = &ctx.style().spacing;
    spacing.interact_size.y + spacing.item_spacing.y
}

pub(super) fn sheet(ctx: &egui::Context, data: &Portfolio, view: &mut View) {
    let Some(sheet) = view.sheet else { return };
    let screen = ctx.content_rect();
    let id = egui::Id::new("chart_sheet");
    let width = screen.width().min(448.) - 2.;
    let rows = match sheet {
        Sheet::Settings if view.mode == Mode::Phase => 9,
        Sheet::Settings => 5,
        Sheet::Assets => data.assets.len(),
    };
    let row_height = ui_row_height(ctx);
    let height = (rows as f32 * row_height + 90.).min(screen.height() * 0.80);
    let position = pos2(
        screen.center().x - width / 2.,
        if view.compact {
            screen.bottom() - height
        } else {
            screen.center().y - height / 2.
        },
    );
    let res = egui::Modal::new(id)
        .area(
            egui::Area::new(id)
                .kind(egui::UiKind::Modal)
                .sense(egui::Sense::hover())
                .order(egui::Order::Foreground)
                .fixed_pos(position)
                .default_size(vec2(width, height)),
        )
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(PANEL)
                .inner_margin(12),
        )
        .show(ctx, |ui| {
            ui.set_width(width - 26.);
            ui.set_min_height(height - 26.);
            ui.horizontal(|ui| {
                ui.heading(match sheet {
                    Sheet::Assets => "Assets",
                    Sheet::Settings => "Chart settings",
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Done", false) {
                        ui.close();
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height((height - row_height - 40.).max(60.))
                .show(ui, |ui| match sheet {
                    Sheet::Assets => {
                        let compare = view.compact || view.dimension == Dimension::Flat;
                        for (i, a) in data.assets.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let reserve = if compare { 82. } else { 0. };
                                let title_width = (ui.available_width() - reserve).max(44.);
                                let (row, response) = ui.allocate_exact_size(
                                    vec2(title_width, 44.),
                                    egui::Sense::click(),
                                );
                                if response.clicked() {
                                    view.choose(i);
                                }
                                let p = ui.painter_at(row);
                                if i == view.selected || response.hovered() {
                                    p.rect_filled(row, 3., Color32::from_rgb(42, 54, 62));
                                }
                                p.text(
                                    row.left_top() + vec2(7., 3.),
                                    Align2::LEFT_TOP,
                                    &a.symbol,
                                    FontId::monospace(14.),
                                    tint(a),
                                );
                                p.text(
                                    row.left_top() + vec2(7., 23.),
                                    Align2::LEFT_TOP,
                                    &a.name,
                                    FontId::proportional(12.),
                                    MUTED,
                                );
                                if compare && i != view.selected {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let active = view.comparisons.contains(&i);
                                            let b = egui::Button::new(if active {
                                                "Remove"
                                            } else {
                                                "Compare"
                                            })
                                            .selected(active);
                                            if ui
                                                .add_enabled(
                                                    active || view.comparisons.len() < 2,
                                                    b,
                                                )
                                                .clicked()
                                            {
                                                if active {
                                                    view.comparisons.retain(|j| *j != i);
                                                } else {
                                                    view.comparisons.push(i);
                                                }
                                            }
                                        },
                                    );
                                }
                            });
                        }
                    }
                    Sheet::Settings => {
                        if view.mode == Mode::Phase {
                            ui.label(label("FFT analysis"));
                            egui::ComboBox::from_id_salt("period")
                                .selected_text(format!("{} sessions", view.phase.period))
                                .show_ui(ui, |ui| {
                                    for n in PERIODS {
                                        ui.selectable_value(
                                            &mut view.phase.period,
                                            n,
                                            format!("{n} sessions"),
                                        );
                                    }
                                });
                            egui::ComboBox::from_id_salt("cycles")
                                .selected_text(format!("{} cycles", view.phase.cycles))
                                .show_ui(ui, |ui| {
                                    for n in WINDOW_CYCLES {
                                        ui.selectable_value(
                                            &mut view.phase.cycles,
                                            n,
                                            format!("{n} cycles"),
                                        );
                                    }
                                });
                            egui::ComboBox::from_id_salt("benchmark")
                                .selected_text(format!(
                                    "Benchmark · {}",
                                    view.phase
                                        .benchmark
                                        .map_or("None", |i| &data.assets[i].symbol)
                                ))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut view.phase.benchmark, None, "None");
                                    for (i, a) in data.assets.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut view.phase.benchmark,
                                            Some(i),
                                            &a.symbol,
                                        );
                                    }
                                });
                            ui.label(label(format!(
                                "{} prior returns per estimate",
                                view.phase.required_returns()
                            )));
                            ui.separator();
                        }
                        ui.label(label("Visible panels"));
                        let p = &mut view.panels[view.compact as usize];
                        ui.checkbox(&mut p.assets, "Assets");
                        ui.checkbox(&mut p.inspector, "Inspector");
                        ui.checkbox(&mut p.events, "Events");
                        ui.checkbox(&mut p.overview, "Timeline overview");
                    }
                });
        });
    if res.should_close() {
        view.sheet = None;
    }
}
