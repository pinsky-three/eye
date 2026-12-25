#[cfg(target_arch = "wasm32")]
pub(crate) mod browser;
mod controls;
mod flat;

use crate::data::{Asset, Portfolio};
use crate::phase::{PERIODS, Phases, Settings, WINDOW_CYCLES};
use crate::scene::{Chart, DEPTH, FADE_WIDTH, HEIGHT, WIDTH, phase_y};
use crate::timeline::Timeline;
use bevy::prelude::*;
use bevy_egui::{
    EguiContexts,
    egui::{self, Align2, Color32, FontId, RichText, Stroke, pos2, vec2},
};
use chrono::{Datelike, Days, NaiveDate};

const PANEL: Color32 = Color32::from_rgb(20, 27, 33);
const INK: Color32 = Color32::from_rgb(232, 238, 237);
const MUTED: Color32 = Color32::from_rgb(154, 170, 179);
const LINE: Color32 = Color32::from_rgb(49, 62, 70);
const MINT: Color32 = Color32::from_rgb(164, 227, 195);

#[derive(Clone, Copy)]
enum RailDrag {
    Pan(f32),
    Start(f64),
    End(f64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Price,
    Phase,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Flat,
    Layers,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sheet {
    Assets,
    Benchmark,
    Settings,
}

#[derive(Clone, Copy)]
struct Panels {
    assets: bool,
    inspector: bool,
    events: bool,
    overview: bool,
}

impl Panels {
    fn new(visible: bool) -> Self {
        Self {
            assets: visible,
            inspector: visible,
            events: visible,
            overview: visible,
        }
    }
}

#[derive(Resource)]
pub struct View {
    pub selected: usize,
    pub mode: Mode,
    pub phase: Settings,
    pub solo: bool,
    all_layers: bool,
    pub dimension: Dimension,
    pub compact: bool,
    comparisons: Vec<usize>,
    panels: [Panels; 2],
    focus: bool,
    sheet: Option<Sheet>,
    touch_orbit: bool,
    pinching: bool,
    show_readout: bool,
    browser_events: bool,
    #[cfg(target_arch = "wasm32")]
    pub(crate) browse_archive: bool,
    pub timeline: Timeline,
    rail_grab: Option<RailDrag>,
    yaw: f32,
    pitch: f32,
}

impl View {
    pub fn new(data: &Portfolio, size: (u32, u32)) -> Self {
        let mut view = Self {
            mode: Mode::Price,
            phase: Settings::default(),
            selected: data
                .assets
                .iter()
                .position(|asset| asset.symbol == "VOO")
                .unwrap_or(0),
            timeline: Timeline::new(data.days()),
            rail_grab: None,
            dimension: Dimension::Flat,
            compact: false,
            comparisons: vec![],
            panels: [
                Panels {
                    assets: true,
                    overview: true,
                    ..Panels::new(false)
                },
                Panels::new(false),
            ],
            focus: false,
            sheet: None,
            touch_orbit: false,
            pinching: false,
            show_readout: false,
            browser_events: false,
            #[cfg(target_arch = "wasm32")]
            browse_archive: false,
            solo: false,
            all_layers: false,
            yaw: 0.,
            pitch: 0.,
        };
        view.compact = Self::compact_size(size.0 as f32, size.1 as f32);
        view.timeline.latest_days(90.);
        // Give the bundled portfolio an immediately comparable pair. Other snapshots
        // start with their selected asset unless they contain the same pair.
        if data.assets[view.selected].symbol == "VOO"
            && let Some(peer) = data.assets.iter().position(|asset| asset.symbol == "NVDA")
        {
            view.comparisons.push(peer);
        }
        view.reset_camera();
        view
    }

    fn compact_size(width: f32, height: f32) -> bool {
        width < 760. || height < 500.
    }

    pub fn visible(&self, i: usize) -> bool {
        if self.dimension == Dimension::Layers {
            if self.solo {
                return self.selected == i;
            }
            if self.all_layers {
                return true;
            }
        }
        self.selected == i || self.comparisons.contains(&i)
    }

    pub fn choose(&mut self, selected: usize) {
        if let Some(peer) = self.comparisons.iter_mut().find(|i| **i == selected) {
            *peer = self.selected;
        }
        self.selected = selected;
    }

    pub fn reveal(&mut self, day: i64) {
        self.timeline.reveal(day);
        self.show_readout = true;
    }

    fn toggle_peer(&mut self, i: usize) {
        if i == self.selected {
            return;
        }
        if let Some(pos) = self.comparisons.iter().position(|&peer| peer == i) {
            self.comparisons.remove(pos);
        } else {
            self.comparisons.push(i);
        }
        self.all_layers = false;
        self.solo = false;
    }

    fn latest(&mut self) {
        let end = self.timeline.total;
        self.timeline.go_to(end);
        self.timeline.inspect(end as i64 - 1);
    }

    fn reset_camera(&mut self) {
        self.yaw = -0.25;
        self.pitch = 0.48;
    }
}

fn tint(asset: &Asset) -> Color32 {
    Color32::from_rgb(asset.rgb[0], asset.rgb[1], asset.rgb[2])
}

fn pct(value: f64) -> String {
    format!("{value:+.2}%")
}

fn degrees(value: f32) -> String {
    format!("{value:+.1}°")
}

fn label(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.).color(MUTED)
}

fn panel() -> egui::Frame {
    egui::Frame::NONE
        .fill(PANEL)
        .inner_margin(egui::Margin::symmetric(18, 12))
}

pub fn configure(mut contexts: EguiContexts) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".into());
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        style.visuals.window_fill = PANEL;
        style.visuals.panel_fill = PANEL;
        style.visuals.window_stroke = Stroke::new(1_f32, LINE);
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, INK);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
        style.visuals.selection.bg_fill = Color32::from_rgb(51, 84, 75);
        style.visuals.selection.stroke = Stroke::new(1_f32, MINT);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(43, 57, 65);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(33, 44, 52);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, LINE);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(55, 71, 80);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 58, 66);
        style.visuals.slider_trailing_fill = true;
    });
    Ok(())
}

fn assets_panel(
    ctx: &egui::Context,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &mut View,
) {
    egui::SidePanel::right("assets")
        .resizable(false)
        .exact_width((ctx.content_rect().width() * 0.23).clamp(192., 278.))
        .frame(
            egui::Frame::NONE
                .fill(PANEL)
                .inner_margin(egui::Margin::symmetric(12, 16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Watchlist").size(19.).strong().color(INK));
                ui.label(label(data.assets.len().to_string()).monospace());
            });
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.label(label("Symbol"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(label(if view.mode == Mode::Phase {
                        "Inspected phase"
                    } else {
                        "At cursor · %"
                    }));
                });
            });
            ui.add_space(6.);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.;
                    for (i, asset) in data.assets.iter().enumerate() {
                        let (r, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 44.),
                            egui::Sense::click(),
                        );
                        if response.clicked() {
                            view.choose(i);
                        }
                        let selected = view.selected == i;
                        let painter = ui.painter_at(r);
                        if selected || response.hovered() {
                            painter.rect_filled(
                                r,
                                4.,
                                if selected {
                                    Color32::from_rgb(42, 54, 62)
                                } else {
                                    Color32::from_rgb(30, 40, 47)
                                },
                            );
                        } else {
                            painter.hline(r.x_range(), r.bottom(), Stroke::new(0.5_f32, LINE));
                        }
                        let x = r.left() + 18.;
                        painter.rect_filled(
                            egui::Rect::from_center_size(
                                pos2(x - 10., r.top() + 13.),
                                vec2(5., 9.),
                            ),
                            1.,
                            tint(asset),
                        );
                        painter.text(
                            pos2(x, r.top() + 4.),
                            Align2::LEFT_TOP,
                            &asset.symbol,
                            FontId::monospace(14.),
                            INK,
                        );
                        painter.text(
                            pos2(x, r.top() + 24.),
                            Align2::LEFT_TOP,
                            &asset.name,
                            FontId::proportional(12.),
                            MUTED,
                        );
                        let (value, color) = if view.mode == Mode::Phase {
                            let date = data.start + Days::new(view.timeline.inspected() as u64);
                            phases
                                .at(i, date)
                                .map(|(_, r)| (degrees(r.degrees), tint(asset)))
                        } else {
                            let date = data.start + Days::new(view.timeline.inspected() as u64);
                            chart.windows[i].zip(asset.as_of(date)).map(|(w, q)| {
                                let change = w.change(q.close);
                                (
                                    pct(change),
                                    if change < 0. {
                                        Color32::from_rgb(235, 164, 153)
                                    } else {
                                        MINT
                                    },
                                )
                            })
                        }
                        .unwrap_or_else(|| ("—".into(), MUTED));
                        painter.text(
                            pos2(r.right() - 6., r.top() + 5.),
                            Align2::RIGHT_TOP,
                            value,
                            FontId::monospace(12.),
                            color,
                        );
                        response.on_hover_ui(|ui| {
                            let first = asset.quotes[0];
                            let last = asset.quotes.last().unwrap();
                            ui.label(format!(
                                "{} – {}",
                                first.date.format("%d %b %Y"),
                                last.date.format("%d %b %Y")
                            ));
                            ui.label(format!(
                                "Full-history change  {}",
                                pct(asset.change(last.close))
                            ));
                        });
                    }
                });
        });
}

fn field(ui: &mut egui::Ui, name: &str, value: impl Into<String>) {
    ui.vertical(|ui| {
        ui.label(label(name));
        ui.label(RichText::new(value).monospace().size(16.).color(INK));
    });
}

fn inspection(
    ctx: &egui::Context,
    data: &Portfolio,
    chart: &Chart,
    phases: &Phases,
    view: &mut View,
) {
    egui::TopBottomPanel::bottom("inspect")
        .frame(panel())
        .show(ctx, |ui| {
            let asset = &data.assets[view.selected];
            ui.horizontal(|ui| {
                ui.label(label("Inspect date"));
                let width = (ui.available_width() - 115.).max(70.);
                ui.spacing_mut().slider_width = width;
                let mut day = view.timeline.inspected();
                if ui
                    .add(egui::Slider::new(&mut day, view.timeline.days()).show_value(false))
                    .changed()
                {
                    view.timeline.inspect(day);
                }
                let date = data.start + Days::new(day as u64);
                ui.label(
                    RichText::new(date.format("%d %b %Y").to_string())
                        .monospace()
                        .size(13.)
                        .color(INK),
                );
            });
            ui.add_space(10.);
            let date = data.start + Days::new(view.timeline.inspected() as u64);
            let window = chart.windows[view.selected];
            let quote = window.and_then(|_| asset.as_of(date));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.;
                ui.vertical(|ui| {
                    ui.label(label(&asset.category));
                    ui.label(
                        RichText::new(&asset.symbol)
                            .strong()
                            .monospace()
                            .size(17.)
                            .color(tint(asset)),
                    );
                });
                if view.mode == Mode::Phase {
                    let point = phases.at(view.selected, date);
                    let relative = view.phase.benchmark.is_some();
                    field(
                        ui,
                        if relative { "Relative phase" } else { "Phase" },
                        point.map_or_else(|| "—".into(), |(_, r)| degrees(r.degrees)),
                    );
                    field(
                        ui,
                        if relative { "Coherence" } else { "Amplitude" },
                        point.map_or_else(
                            || "—".into(),
                            |(_, r)| {
                                if relative {
                                    format!("{:.2}", r.level)
                                } else {
                                    format!("{:.3}%", r.level)
                                }
                            },
                        ),
                    );
                    field(
                        ui,
                        "Observation",
                        point.map_or_else(
                            || "No estimate".into(),
                            |(d, _)| d.format("%d %b %y").to_string(),
                        ),
                    );
                    return;
                }
                let digits = if asset.category == "FX" { 4 } else { 2 };
                field(
                    ui,
                    &format!("Close · {}", asset.currency),
                    quote.map_or_else(|| "—".into(), |q| format!("{:.*}", digits, q.close)),
                );
                field(
                    ui,
                    "Change",
                    quote
                        .zip(window)
                        .map_or_else(|| "—".into(), |(q, w)| pct(w.change(q.close))),
                );
                if ui.available_width() > 280. {
                    field(
                        ui,
                        "Opening close",
                        window
                            .map_or_else(|| "—".into(), |w| format!("{:.*}", digits, w.base.close)),
                    );
                }
                field(
                    ui,
                    "Observation",
                    quote.map_or_else(
                        || "No close yet".into(),
                        |q| q.date.format("%d %b %y").to_string(),
                    ),
                );
            });
        });
}

// The Bevy camera and its screen-space axis labels share one orthographic mapping.
struct PlotCamera {
    target: Vec3,
    direction: Vec3,
    right: Vec3,
    up: Vec3,
    center: egui::Pos2,
    pixels: f32,
    vertical_pixels: f32,
}

impl PlotCamera {
    fn fit(rect: egui::Rect, view: &View) -> Self {
        let (sy, cy) = view.yaw.sin_cos();
        let (sp, cp) = view.pitch.sin_cos();
        let right = Vec3::new(cy, 0., -sy);
        let direction = Vec3::new(sy * cp, sp, cy * cp);
        let up = direction.cross(right);
        let extent = Vec3::new(WIDTH + 2. * FADE_WIDTH, HEIGHT, DEPTH);
        let pixels = ((rect.width() - if view.compact { 64. } else { 110. }).max(1.)
            / right.abs().dot(extent))
        .min((rect.height() - 48.).max(1.) / up.abs().dot(extent));
        Self {
            target: Vec3::Y * (HEIGHT * 0.5),
            direction,
            right,
            up,
            center: rect.center() + vec2(if view.compact { 18. } else { 0. }, -4.),
            pixels,
            vertical_pixels: if rect.width() < 760. {
                ((rect.height() - 58.).max(1.) / up.abs().dot(extent)).min(pixels * 3.5)
            } else {
                pixels
            },
        }
    }

    fn point(&self, world: Vec3) -> egui::Pos2 {
        let delta = world - self.target;
        self.center
            + vec2(
                delta.dot(self.right) * self.pixels,
                -delta.dot(self.up) * self.vertical_pixels,
            )
    }

    fn apply(
        &self,
        screen: egui::Rect,
        transform: &mut Mut<Transform>,
        projection: &mut Mut<Projection>,
    ) {
        transform.set_if_neq(
            Transform::from_translation(self.target + self.direction * 40.)
                .looking_at(self.target, Vec3::Y)
                .with_scale(Vec3::new(1., self.pixels / self.vertical_pixels, 1.)),
        );
        let origin = Vec2::new(
            (self.center.x - screen.left()) / screen.width(),
            (screen.bottom() - self.center.y) / screen.height(),
        );
        let scale = screen.height() / self.pixels;
        if let Projection::Orthographic(ortho) = projection.bypass_change_detection()
            && (ortho.scale != scale || ortho.viewport_origin != origin)
        {
            ortho.scale = scale;
            ortho.viewport_origin = origin;
            projection.set_changed();
        }
    }
}

fn axes(
    painter: &egui::Painter,
    camera: &PlotCamera,
    data: &Portfolio,
    chart: &Chart,
    view: &View,
) {
    let time = &view.timeline;
    let font = FontId::monospace(11.);
    let mut last_date = None;
    let count = ((camera.pixels * WIDTH / 85.) as usize).clamp(1, 4);
    for step in 0..=count {
        let offset = ((time.left + time.span * step as f64 / count as f64 - 0.5).round() as i64)
            .clamp(*time.days().start(), *time.days().end());
        if last_date == Some(offset) {
            continue;
        }
        last_date = Some(offset);
        let date = data.start + Days::new(offset as u64);
        let p = camera.point(Vec3::new(
            WIDTH * (step as f32 / count as f32 - 0.5),
            -0.07,
            DEPTH / 2.,
        ));
        painter.line_segment([p, p + vec2(0., 5.)], Stroke::new(1_f32, LINE));
        painter.text(
            p + vec2(0., 8.),
            Align2::CENTER_TOP,
            date.format(if time.span > 365. { "%b %Y" } else { "%d %b" })
                .to_string(),
            font.clone(),
            MUTED,
        );
    }
    for step in 0..=4 {
        let tick = chart.low + chart.tick * step as f64;
        let text = match view.mode {
            Mode::Phase => format!("{}°", -180 + step * 90),
            Mode::Price => format!(
                "{}%",
                format!("{tick:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
            ),
        };
        let p = camera.point(Vec3::new(
            -WIDTH / 2. - FADE_WIDTH,
            HEIGHT * step as f32 / 4.,
            -DEPTH / 2.,
        ));
        painter.text(
            p - vec2(7., 0.),
            Align2::RIGHT_CENTER,
            text,
            font.clone(),
            MUTED,
        );
    }
}

fn marker(
    painter: &egui::Painter,
    camera: &PlotCamera,
    data: &Portfolio,
    chart: &Chart,
    view: &View,
    phases: &Phases,
    date: NaiveDate,
) {
    let asset = &data.assets[view.selected];
    let observation = match view.mode {
        Mode::Price => asset
            .as_of(date)
            .zip(chart.windows[view.selected])
            .map(|(q, w)| (q.date, chart.y(w.change(q.close)))),
        Mode::Phase => phases
            .at(view.selected, date)
            .map(|(d, r)| (d, phase_y(r.degrees))),
    };
    if let Some((date, y)) = observation {
        let x = view.timeline.fraction(data.day_center(date));
        if !(0.0..=1.0).contains(&x) {
            return;
        }
        let p = camera.point(Vec3::new(WIDTH * (x - 0.5), y, chart.lanes[view.selected]));
        let color = tint(asset);
        painter.circle_filled(p, 4.5, PANEL);
        painter.circle_stroke(p, 4., Stroke::new(1.7_f32, color));
        let mut label_pos = p + vec2(10., -12.);
        let galley = painter.layout_no_wrap(asset.symbol.clone(), FontId::monospace(12.), color);
        if label_pos.x + galley.size().x > painter.clip_rect().right() {
            label_pos.x = p.x - galley.size().x - 10.;
        }
        let bounds = egui::Rect::from_min_size(label_pos, galley.size());
        painter.rect_filled(bounds.expand2(vec2(4., 2.)), 2., PANEL);
        painter.galley(label_pos, galley, color);
    }
}

fn time_rail(ui: &mut egui::Ui, data: &Portfolio, view: &mut View) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), if view.compact { 44. } else { 37. }),
        egui::Sense::click_and_drag(),
    );
    let time = &mut view.timeline;
    let track = egui::Rect::from_min_size(rect.left_top() + vec2(0., 3.), vec2(rect.width(), 12.));
    let thumb_for = |t: &Timeline| {
        let width = (track.width() * (t.span / t.total) as f32)
            .max(18.)
            .min(track.width());
        let travel = track.width() - width;
        let max_left = t.total - t.span;
        let x = if max_left > 0. {
            travel * (t.left / max_left) as f32
        } else {
            0.
        };
        egui::Rect::from_min_size(track.left_top() + vec2(x, 0.), vec2(width, track.height()))
    };
    let thumb = thumb_for(time);
    let day_at = |x: f32| f64::from((x - track.left()) / track.width()) * time.total;
    let drag_at = |pointer: egui::Pos2| {
        let day = day_at(pointer.x);
        let hit = if view.compact {
            (thumb.width() / 3.).min(22.)
        } else {
            5.
        };
        if (view.compact || thumb.y_range().contains(pointer.y))
            && (pointer.x - thumb.left()).abs() <= hit
        {
            RailDrag::Start(time.left - day)
        } else if (view.compact || thumb.y_range().contains(pointer.y))
            && (pointer.x - thumb.right()).abs() <= hit
        {
            RailDrag::End(time.right() - day)
        } else {
            let grab = if thumb.x_range().contains(pointer.x) {
                pointer.x - thumb.left()
            } else {
                thumb.width() * 0.5
            };
            RailDrag::Pan(grab)
        }
    };
    let hover = response.hover_pos().map(drag_at);
    if (response.is_pointer_button_down_on() || response.clicked())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let drag = *view.rail_grab.get_or_insert_with(|| drag_at(pointer));
        match drag {
            RailDrag::Start(offset) => time.move_start(day_at(pointer.x) + offset),
            RailDrag::End(offset) => time.move_end(day_at(pointer.x) + offset),
            RailDrag::Pan(grab) => {
                let travel = track.width() - thumb.width();
                if travel > 0. {
                    time.go_to(
                        f64::from((pointer.x - track.left() - grab) / travel)
                            * (time.total - time.span),
                    );
                }
            }
        }
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        view.rail_grab = None;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(track, 2., Color32::from_rgb(39, 52, 61));
    let mut last_label = rect.left() - 55.;
    for year in data.start.year()..=data.end.year() {
        let january = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
        if january < data.start && data.start.year() < data.end.year() {
            continue;
        }
        let day = (january - data.start).num_days().max(0) as f64;
        let x = track.left() + track.width() * (day / time.total) as f32;
        painter.vline(x, track.top()..=track.bottom(), Stroke::new(1_f32, LINE));
        if x - last_label >= 38. && x < rect.right() - 26. {
            painter.text(
                pos2(x, track.bottom() + 4.),
                Align2::LEFT_TOP,
                year.to_string(),
                FontId::monospace(10.),
                MUTED,
            );
            last_label = x;
        }
    }
    let thumb = thumb_for(time);
    painter.rect_filled(thumb, 2., Color32::from_rgb(75, 120, 106));
    painter.rect_stroke(
        thumb,
        2.,
        Stroke::new(1_f32, MINT),
        egui::StrokeKind::Inside,
    );
    for x in [thumb.left() + 3., thumb.right() - 3.] {
        painter.vline(
            x,
            thumb.top() + 3.0..=thumb.bottom() - 3.,
            Stroke::new(1_f32, MINT),
        );
    }
    response
        .on_hover_cursor(match view.rail_grab.or(hover) {
            Some(RailDrag::Start(_) | RailDrag::End(_)) => egui::CursorIcon::ResizeHorizontal,
            _ => egui::CursorIcon::Grab,
        })
        .on_hover_text(
            "Drag the ends to resize the range, drag the middle to scroll, or click a year to jump",
        );
}

fn interact(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    axis: egui::Rangef,
    view: &mut View,
    blocked: bool,
) {
    let response = ui.interact(rect, ui.id().with("chart"), egui::Sense::click_and_drag());
    let width = axis.span().max(1.);
    view.timeline.fit_axis(f64::from(width));
    if blocked {
        view.pinching = false;
        return;
    }
    let fraction = |x: f32| f64::from(((x - axis.min) / width).clamp(0., 1.));
    if let Some(touch) = ui.input(|i| i.multi_touch()) {
        if rect.contains(touch.start_pos) {
            view.pinching = true;
            view.timeline.pan(-f64::from(touch.translation_delta.x));
            view.timeline
                .zoom_at(f64::from(touch.zoom_delta), fraction(touch.center_pos.x));
        }
        return;
    }
    let touching = ui.input(|i| i.any_touches());
    if view.pinching {
        if !touching {
            view.pinching = false;
        }
        return;
    }
    if response.dragged() {
        let delta = response.drag_delta();
        if view.dimension == Dimension::Layers && (!touching && !view.compact || view.touch_orbit) {
            view.yaw = (view.yaw - delta.x * 0.007).clamp(-1.2, 1.2);
            view.pitch = (view.pitch + delta.y * 0.006).clamp(0.08, 1.3);
        } else {
            view.timeline.pan(-f64::from(delta.x));
        }
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        let day = (view.timeline.left + fraction(p.x) * view.timeline.span).floor() as i64;
        view.timeline.inspect(day);
        view.show_readout = true;
    }
    if response.hovered() && !touching {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        let delta = if scroll.x.abs() > scroll.y.abs() {
            scroll.x
        } else {
            scroll.y
        };
        view.timeline.pan(-f64::from(delta));
        let f = response.hover_pos().map_or(0.5, |p| fraction(p.x));
        view.timeline.zoom_at(f64::from(zoom), f);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects dashboard system parameters"
)]
pub fn draw(
    mut contexts: EguiContexts,
    data: Res<Portfolio>,
    mut chart: ResMut<Chart>,
    mut phases: ResMut<Phases>,
    mut events: ResMut<crate::event_ui::EventPanel>,
    mut view: ResMut<View>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut flat: Local<flat::FlatChart>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let screen = ctx.content_rect();
    view.compact = View::compact_size(screen.width(), screen.height());
    let compact = view.compact;
    let touch = compact || ctx.input(|i| i.has_touch_screen());
    ctx.style_mut(|s| {
        s.spacing.interact_size = if touch {
            vec2(44., 44.)
        } else {
            vec2(40., 24.)
        };
        s.spacing.item_spacing = if compact { vec2(4., 2.) } else { vec2(8., 4.) };
    });
    let browser = cfg!(target_arch = "wasm32");
    if !browser {
        controls::header(ctx, &mut view, &mut events);
        controls::sheet(ctx, &data, &mut view);
    }
    let panels = if browser || view.focus {
        Panels::new(false)
    } else {
        view.panels[compact as usize]
    };
    if (view.mode == Mode::Phase || panels.events || events.is_open() || view.browser_events)
        && phases.settings != Some(view.phase)
    {
        phases.calculate(&data, view.phase);
    }
    let dates = view.timeline.dates(&data);
    let selected = view.selected;
    let mut scaled: Vec<_> = (0..data.assets.len())
        .filter(|&i| view.visible(i))
        .collect();
    if view.mode == Mode::Price {
        chart.update(&data, dates, &scaled);
    }
    if panels.assets {
        if compact {
            controls::asset_strip(ctx, &data, &mut view);
        } else {
            assets_panel(ctx, &data, &chart, &phases, &mut view);
        }
    }
    if panels.inspector && !compact {
        inspection(ctx, &data, &chart, &phases, &mut view);
    } else if !browser && compact && !view.focus && (view.show_readout || panels.inspector) {
        controls::readout(ctx, &data, &chart, &phases, &mut view, panels.inspector);
    }
    if panels.events || events.is_open() {
        events.show(ctx, &data, &phases, &mut view, panels.events);
    }
    if view.selected != selected {
        scaled.clear();
        scaled.extend((0..data.assets.len()).filter(|&i| view.visible(i)));
    }
    if !browser {
        controls::heading(ctx, &data, &chart, &phases, &mut view);
        controls::navigation(ctx, &data, &mut view, panels.overview);
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let plot = ui.available_rect_before_wrap();
            if plot.width() < 80. || plot.height() < 50. {
                return;
            }
            let flat_rect = flat::bounds(plot);
            let axis = if view.dimension == Dimension::Flat {
                flat_rect.x_range()
            } else {
                let frame = PlotCamera::fit(plot, &view);
                let z = chart.lanes[view.selected];
                egui::Rangef::new(
                    frame.point(Vec3::new(-WIDTH / 2., 0., z)).x,
                    frame.point(Vec3::new(WIDTH / 2., 0., z)).x,
                )
            };
            let blocked = view.sheet.is_some() || events.is_open();
            interact(ui, plot, axis, &mut view, blocked);
            let next = view.timeline.dates(&data);
            if next != dates {
                ctx.request_repaint();
            }
            let painter = ui.painter_at(plot);
            if view.mode == Mode::Price {
                chart.update(&data, next, &scaled);
            }
            if view.dimension == Dimension::Flat {
                flat.paint(&painter, flat_rect, &data, &chart, &phases, &view);
            } else {
                let frame = PlotCamera::fit(plot, &view);
                let (transform, projection) = &mut *camera;
                frame.apply(ctx.content_rect(), transform, projection);
                axes(&painter, &frame, &data, &chart, &view);
                marker(
                    &painter,
                    &frame,
                    &data,
                    &chart,
                    &view,
                    &phases,
                    data.start + Days::new(view.timeline.inspected() as u64),
                );
                let any = scaled.iter().any(|&i| match view.mode {
                    Mode::Price => chart.windows[i].is_some(),
                    Mode::Phase => {
                        let s = &phases.series[i];
                        s[s.partition_point(|p| p.date < next.0)
                            ..s.partition_point(|p| p.date <= next.1)]
                            .iter()
                            .any(|p| p.reading.is_some())
                    }
                });
                if !any {
                    let message = if view.mode == Mode::Phase {
                        format!(
                            "No estimate · {} returns needed",
                            view.phase.required_returns()
                        )
                    } else {
                        "No closes in this range".into()
                    };
                    painter.text(
                        plot.center(),
                        Align2::CENTER_CENTER,
                        message,
                        FontId::proportional(14.),
                        INK,
                    );
                }
            }
        });
    Ok(())
}
