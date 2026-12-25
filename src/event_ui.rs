use crate::{
    data::Portfolio,
    event_archive::Archive,
    events::{self, Event, Kind},
    phase::{Phases, Settings},
    ui::View,
};
use bevy::prelude::Resource;
use bevy_egui::egui::{self, Color32, RichText, Stroke, pos2, vec2};
use chrono::{Days, NaiveDate};
use std::path::PathBuf;

const TYPES: [Kind; 8] = [
    Kind::Price,
    Kind::Reversal,
    Kind::Correlation,
    Kind::Coherence,
    Kind::Landmark,
    Kind::Calendar,
    Kind::Filing,
    Kind::Headline,
];

fn color(kind: Kind) -> Color32 {
    match kind {
        Kind::Calendar => Color32::from_rgb(136, 174, 230),
        Kind::Filing | Kind::Headline => Color32::from_rgb(211, 165, 228),
        Kind::Landmark => Color32::from_rgb(116, 197, 174),
        _ => Color32::from_rgb(239, 186, 109),
    }
}

#[derive(Default, PartialEq, Clone)]
struct Filter {
    text: String,
    kind: Option<Kind>,
    source: Option<String>,
    from: String,
    through: String,
}

impl Filter {
    fn dates(&self, data: &Portfolio) -> Option<(NaiveDate, NaiveDate)> {
        let parse = |s: &str, default| {
            if s.is_empty() {
                Some(default)
            } else {
                s.parse::<NaiveDate>().ok()
            }
        };
        parse(&self.from, data.start)
            .zip(parse(&self.through, data.end))
            .filter(|(a, b)| a <= b)
    }
}

struct Cluster {
    first: usize,
    last: usize,
    count: usize,
}

#[derive(Resource)]
pub struct EventPanel {
    archive: Archive,
    calculated: Vec<Event>,
    rows: Vec<Event>,
    asset_settings: Option<(usize, Settings)>,
    revision: Option<usize>,
    open: bool,
    marks: [bool; 8],
    filter: Filter,
    applied: Option<Filter>,
    results: Vec<usize>,
    group: Option<(NaiveDate, NaiveDate)>,
    strip_layout: Option<(f64, f64, f32, [bool; 8], bool)>,
    clusters: Vec<Cluster>,
    selected_id: Option<String>,
}

impl EventPanel {
    pub(super) fn open_browser(&mut self) {
        self.group = None;
        self.applied = None;
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn new(root: PathBuf) -> Self {
        Self {
            archive: Archive::new(root),
            calculated: vec![],
            rows: vec![],
            asset_settings: None,
            revision: None,
            open: false,
            marks: [true, true, true, true, false, true, false, false],
            filter: Filter::default(),
            applied: None,
            results: vec![],
            group: None,
            strip_layout: None,
            clusters: vec![],
            selected_id: None,
        }
    }

    fn calculate_selected(&mut self, data: &Portfolio, phases: &Phases, view: &View) {
        let key = (view.selected, view.phase);
        if self.asset_settings != Some(key) {
            self.calculated = events::calculate(
                data,
                view.selected,
                view.phase,
                &phases.series[view.selected],
            );
            self.asset_settings = Some(key);
            self.revision = None;
            self.group = None;
            self.selected_id = None;
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn browser_archive(
        &mut self,
        data: &Portfolio,
        phases: &Phases,
        view: &View,
    ) -> (&Archive, &[Event]) {
        self.calculate_selected(data, phases, view);
        self.archive.poll();
        let (from, to) = if view.browse_archive {
            (data.start, data.end)
        } else {
            view.timeline.dates(data)
        };
        self.archive.ensure(
            &data.assets[view.selected].symbol,
            from,
            to,
            &[Kind::Calendar, Kind::Filing, Kind::Headline],
        );
        (&self.archive, &self.calculated)
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        data: &Portfolio,
        phases: &Phases,
        view: &mut View,
        show_strip: bool,
    ) {
        self.archive.poll();
        let touch = view.compact || ctx.input(|i| i.has_touch_screen());
        let asset = &data.assets[view.selected];
        let inspected = data.start + Days::new(view.timeline.inspected() as u64);
        let (left, right) = view.timeline.dates(data);
        self.calculate_selected(data, phases, view);
        let sources = [Kind::Calendar, Kind::Filing, Kind::Headline];
        self.archive.ensure(
            &asset.symbol,
            inspected - Days::new(3),
            inspected + Days::new(3),
            &sources,
        );
        if self.open
            && let Some((a, b)) = self.filter.dates(data)
        {
            let (a, b) = self.group.unwrap_or((a, b));
            let kinds = self.filter.kind.as_slice();
            self.archive.ensure(
                &asset.symbol,
                a,
                b,
                if kinds.is_empty() { &sources } else { kinds },
            );
        }
        {
            let kinds: Vec<_> = TYPES
                .into_iter()
                .zip(self.marks)
                .filter_map(|(k, on)| on.then_some(k))
                .collect();
            self.archive.ensure(&asset.symbol, left, right, &kinds);
        }
        if self.archive.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        if self.revision != Some(self.archive.revision) {
            self.rows.clone_from(&self.calculated);
            self.rows
                .extend(self.archive.loaded(&asset.symbol).cloned());
            self.rows
                .sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
            self.revision = Some(self.archive.revision);
            self.strip_layout = None;
            self.applied = None;
        }
        if !show_strip {
            if self.open {
                self.window(ctx, data, view);
            }
            return;
        }
        egui::TopBottomPanel::bottom("event-strip").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Events")
                    .on_hover_text("Search dated observations for this asset")
                    .clicked()
                {
                    self.open_browser();
                }
                ui.menu_button("Markers", |ui| {
                    for (kind, enabled) in TYPES.iter().zip(self.marks.iter_mut()) {
                        if ui.checkbox(enabled, kind.label()).changed() {
                            self.applied = None;
                        }
                    }
                });
                let nearby = self.nearby(inspected);
                ui.menu_button(
                    format!(
                        "Nearby ({})",
                        nearby.iter().filter(|e| e.kind.is_context()).count()
                    ),
                    |ui| {
                        ui.set_max_width(400.);
                        self.context(ui, &asset.symbol, inspected);
                    },
                );
                let (rect, response) = ui.allocate_exact_size(
                    vec2(ui.available_width().max(16.), if touch { 44. } else { 22. }),
                    egui::Sense::click(),
                );
                let painter = ui.painter_at(rect);
                let line = rect.center().y;
                painter.hline(rect.x_range(), line, Stroke::new(1_f32, Color32::DARK_GRAY));
                let x = |date: NaiveDate| {
                    rect.left()
                        + view
                            .timeline
                            .fraction((date - data.start).num_days() as f64 + 0.5)
                            * rect.width()
                };
                let layout = (
                    view.timeline.left,
                    view.timeline.span,
                    rect.width(),
                    self.marks,
                    touch,
                );
                if self.strip_layout != Some(layout) {
                    self.clusters.clear();
                    let first = self.rows.partition_point(|e| e.date < left);
                    let stop = self.rows.partition_point(|e| e.date <= right);
                    for i in first..stop {
                        let e = &self.rows[i];
                        if !self.marks[TYPES.iter().position(|k| *k == e.kind).unwrap()] {
                            continue;
                        }
                        if let Some(c) = self.clusters.last_mut()
                            && x(e.date) - x(self.rows[c.first].date)
                                < if touch { 44. } else { 14. }
                        {
                            c.last = i;
                            c.count += 1;
                        } else {
                            self.clusters.push(Cluster {
                                first: i,
                                last: i,
                                count: 1,
                            });
                        }
                    }
                    self.strip_layout = Some(layout);
                }
                painter.vline(
                    x(inspected),
                    rect.y_range(),
                    Stroke::new(1_f32, Color32::WHITE),
                );
                let mut picked = None;
                for cluster in &self.clusters {
                    let e = &self.rows[cluster.first];
                    let px = x(e.date);
                    let n = cluster.count;
                    painter.circle_filled(pos2(px, line), 3.5, color(e.kind));
                    if n > 1 {
                        painter.text(
                            pos2(px + 2., line - 1.),
                            egui::Align2::LEFT_BOTTOM,
                            n.to_string(),
                            egui::FontId::monospace(8.),
                            color(e.kind),
                        );
                    }
                    if let Some(p) = response
                        .interact_pointer_pos()
                        .or_else(|| response.hover_pos())
                        && (p.x - px).abs() <= if touch { 22. } else { 7. }
                    {
                        response.clone().on_hover_text(format!(
                            "{} · {}{}",
                            e.date,
                            e.title,
                            if n > 1 {
                                format!(" (+{})", n - 1)
                            } else {
                                String::new()
                            }
                        ));
                        if response.clicked() {
                            self.filter = Filter::default();
                            self.group = Some((e.date, self.rows[cluster.last].date));
                            self.applied = None;
                            self.open = true;
                            self.selected_id = Some(e.id.clone());
                            picked = Some(e.date);
                        }
                    }
                }
                if let Some(date) = picked {
                    view.reveal((date - data.start).num_days());
                }
            });
        });
        if self.open {
            self.window(ctx, data, view);
        }
    }

    fn select_row(&mut self, data: &Portfolio, view: &mut View, day: NaiveDate, id: String) {
        view.reveal((day - data.start).num_days());
        self.selected_id = Some(id);
    }

    fn window(&mut self, ctx: &egui::Context, data: &Portfolio, view: &mut View) {
        let mut open = true;
        let mut window = egui::Window::new("Dates of interest")
            .open(&mut open)
            .default_width((ctx.content_rect().width() - 24.).clamp(100., 560.))
            .min_width((ctx.content_rect().width() - 24.).clamp(100., 360.))
            .max_width((ctx.content_rect().width() - 16.).max(100.))
            .max_height((ctx.content_rect().height() - 70.).max(100.))
            .vscroll(true);
        if view.compact {
            let screen = ctx.content_rect();
            window = window
                .fixed_pos(screen.min + vec2(4., 4.))
                .collapsible(false)
                .resizable(false)
                .fixed_size(vec2(
                    (screen.width() - 24.).max(100.),
                    (screen.height() - 80.).max(100.),
                ));
        }
        let mut done = false;
        let touch = view.compact || ctx.input(|i| i.has_touch_screen());
        let input_height = if touch { 44. } else { 0. };
        window.show(ctx, |ui| {
            if view.compact && ui.button("Back to chart").clicked() {
                done = true;
            }
            let selected = view.selected;
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("event-symbol")
                    .selected_text(&data.assets[selected].symbol)
                    .show_ui(ui, |ui| {
                        for (i, a) in data.assets.iter().enumerate() {
                            if ui.selectable_label(view.selected == i, &a.symbol).clicked() {
                                view.choose(i);
                            }
                        }
                    });
                egui::ComboBox::from_id_salt("event-type")
                    .selected_text(self.filter.kind.map_or("All types", Kind::label))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter.kind, None, "All types");
                        for k in TYPES {
                            ui.selectable_value(&mut self.filter.kind, Some(k), k.label());
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter.text)
                        .hint_text("Search title, source or detail")
                        .desired_width(205.)
                        .min_size(vec2(0., input_height)),
                );
            });
            if view.selected != selected {
                ctx.request_repaint();
                return;
            }
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("event-source")
                    .selected_text(self.filter.source.as_deref().unwrap_or("All sources"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter.source, None, "All sources");
                        for source in [
                            "Calculated",
                            "Civil calendar",
                            "NYSE",
                            "Perú",
                            "SEC EDGAR",
                            "Benzinga via Massive",
                        ] {
                            ui.selectable_value(
                                &mut self.filter.source,
                                Some(source.into()),
                                source,
                            );
                        }
                    });
                ui.label("From");
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter.from)
                        .hint_text("YYYY-MM-DD")
                        .desired_width(86.)
                        .min_size(vec2(0., input_height)),
                );
                ui.label("Through");
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter.through)
                        .hint_text("YYYY-MM-DD")
                        .desired_width(86.)
                        .min_size(vec2(0., input_height)),
                );
                if self.group.is_some() && ui.small_button("Show all dates").clicked() {
                    self.group = None;
                    self.applied = None;
                }
            });
            let range = self.filter.dates(data);
            if range.is_none() {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    "Enter a valid date range in YYYY-MM-DD format.",
                );
            }
            if self.applied.as_ref() != Some(&self.filter) {
                let needle = self.filter.text.trim().to_lowercase();
                self.results = self
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        range.is_some_and(|(a, b)| a <= e.date && e.date <= b)
                            && self.group.is_none_or(|(a, b)| {
                                a <= e.date
                                    && e.date <= b
                                    && self.marks[TYPES.iter().position(|k| *k == e.kind).unwrap()]
                            })
                            && self.filter.kind.is_none_or(|k| e.kind == k)
                            && self.filter.source.as_ref().is_none_or(|s| s == &e.source)
                            && (needle.is_empty()
                                || [&e.title, &e.detail, &e.source, &e.id]
                                    .iter()
                                    .any(|t| t.to_lowercase().contains(&needle)))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.applied = Some(self.filter.clone());
            }
            let inspected = data.start + Days::new(view.timeline.inspected() as u64);
            let current = self.selected_id.as_ref().and_then(|id| {
                self.results
                    .iter()
                    .position(|i| self.rows[*i].date == inspected && &self.rows[*i].id == id)
            });
            let mut pick = None;
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} {}",
                    self.results.len(),
                    if self.results.len() == 1 {
                        "event"
                    } else {
                        "events"
                    }
                ));
                let before = current
                    .unwrap_or_else(|| {
                        self.results
                            .partition_point(|i| self.rows[*i].date < inspected)
                    })
                    .checked_sub(1);
                let after = current.map_or_else(
                    || {
                        self.results
                            .partition_point(|i| self.rows[*i].date <= inspected)
                    },
                    |i| i + 1,
                );
                if ui
                    .add_enabled(before.is_some(), egui::Button::new("Previous"))
                    .clicked()
                {
                    pick = before;
                }
                if ui
                    .add_enabled(after < self.results.len(), egui::Button::new("Next"))
                    .clicked()
                {
                    pick = Some(after);
                }
                if self.archive.pending() {
                    ui.spinner();
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("event-results")
                .max_height(150.)
                .show_rows(
                    ui,
                    if touch { 44. } else { 24. },
                    self.results.len(),
                    |ui, range| {
                        for n in range {
                            let e = &self.rows[self.results[n]];
                            let row = ui.horizontal(|ui| {
                                ui.monospace(e.date.to_string());
                                ui.colored_label(color(e.kind), e.kind.label());
                                if ui
                                    .add(
                                        egui::Button::selectable(
                                            current == Some(n),
                                            if e.kind == Kind::Calendar {
                                                format!("{} · {}", e.title, e.source)
                                            } else {
                                                e.title.clone()
                                            },
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&e.title)
                                    .clicked()
                                {
                                    pick = Some(n);
                                }
                            });
                            if row.response.interact(egui::Sense::click()).clicked() {
                                pick = Some(n);
                            }
                        }
                    },
                );
            if let Some(n) = pick {
                let e = &self.rows[self.results[n]];
                self.select_row(data, view, e.date, e.id.clone());
            }
            ui.separator();
            let day = data.start + Days::new(view.timeline.inspected() as u64);
            let asset = &data.assets[selected];
            let quote = asset.as_of(day);
            ui.label(RichText::new(format!("{}   {}", asset.symbol, day)).strong());
            if let Some(q) = quote {
                ui.small(format!(
                    "Last recorded close {:.4} {} on {}",
                    q.close, asset.currency, q.date
                ));
            }
            if let Some(e) = self
                .rows
                .iter()
                .find(|e| e.date == day && self.selected_id.as_ref() == Some(&e.id))
            {
                ui.label(RichText::new(&e.title).color(color(e.kind)));
                ui.label(&e.detail);
                source_link(ui, e);
            }
            ui.separator();
            self.context(ui, &asset.symbol, day);
        });
        self.open = open && !done;
    }
    fn nearby(&self, day: NaiveDate) -> &[Event] {
        &self.rows[self.rows.partition_point(|e| e.date < day - Days::new(3))
            ..self.rows.partition_point(|e| e.date <= day + Days::new(3))]
    }

    fn context(&self, ui: &mut egui::Ui, symbol: &str, day: NaiveDate) {
        ui.label("Nearby calendar, filings and news · ±3 calendar days");
        let mut nearby: Vec<_> = self
            .nearby(day)
            .iter()
            .filter(|e| e.kind.is_context())
            .collect();
        nearby.sort_by_key(|e| {
            (
                (e.date - day).num_days().abs(),
                match e.kind {
                    Kind::Headline => 0,
                    Kind::Filing => 1,
                    _ => 2,
                },
                e.date,
            )
        });
        egui::ScrollArea::vertical()
            .id_salt("nearby-events")
            .max_height(100.)
            .show(ui, |ui| {
                if nearby.is_empty() {
                    ui.weak("No nearby records loaded.");
                }
                for e in nearby {
                    let d = (e.date - day).num_days();
                    let offset = if d < 0 {
                        format!("{}d before", -d)
                    } else if d > 0 {
                        format!("{d}d after")
                    } else {
                        "same day".into()
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(format!("{} · {offset}", e.date));
                        ui.label(&e.title).on_hover_text(&e.detail);
                        source_link(ui, e);
                    });
                }
            });
        ui.collapsing("Source coverage", |ui| {
            for k in [Kind::Calendar, Kind::Filing, Kind::Headline] {
                ui.small(format!(
                    "{} · {}",
                    k.label(),
                    self.archive.coverage(symbol, day, k)
                ));
            }
        });
    }
}

fn source_link(ui: &mut egui::Ui, event: &Event) {
    if event.url.starts_with("https://") {
        if ui.link(&event.source).on_hover_text(&event.url).clicked() {
            #[cfg(target_arch = "wasm32")]
            if let Some(w) = web_sys::window() {
                let _ = w.open_with_url_and_target_and_features(
                    &event.url,
                    "_blank",
                    "noopener,noreferrer",
                );
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let opener = if cfg!(target_os = "macos") {
                    "open"
                } else if cfg!(target_os = "windows") {
                    "explorer"
                } else {
                    "xdg-open"
                };
                let _ = std::process::Command::new(opener).arg(&event.url).spawn();
            }
        }
    } else {
        ui.weak(&event.source);
    }
}
