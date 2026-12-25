//! Browser controls send small commands. The chart owns the calendar and all analysis.
use super::*;
use crate::{event_ui::EventPanel, events::Kind};
use bevy::winit::{EventLoopProxyWrapper, WinitUserEvent};
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    Select(usize),
    Peer(usize),
    Benchmark(Option<usize>),
    Phase(bool),
    Layers(bool),
    Period(usize),
    Cycles(usize),
    Range(u32),
    Zoom(f64),
    Latest,
    Reset,
    Inspect(NaiveDate),
    PanTo(f64),
    Start(f64),
    End(f64),
    Orbit(bool),
    Visibility(String),
    Events(String),
    DismissReading,
}

thread_local! {
    static COMMANDS: RefCell<Vec<Command>> = const {RefCell::new(Vec::new())};
    static WAKE: RefCell<Option<Box<dyn Fn()>>> = const {RefCell::new(None)};
    static LISTENER: RefCell<Option<js_sys::Function>> = const {RefCell::new(None)};
}

pub(crate) fn connect_wakeup(proxy: Res<EventLoopProxyWrapper>) {
    let proxy = (**proxy).clone();
    WAKE.with_borrow_mut(|slot| {
        *slot = Some(Box::new(move || {
            let _ = proxy.send_event(WinitUserEvent::WakeUp);
        }))
    });
}

#[wasm_bindgen]
pub fn on_chart_update(listener: js_sys::Function) {
    LISTENER.with_borrow_mut(|slot| *slot = Some(listener));
}

#[wasm_bindgen]
pub fn chart_command(message: &str) -> Result<(), JsError> {
    let command = serde_json::from_str(message)
        .map_err(|e| JsError::new(&format!("Invalid chart command: {e}")))?;
    COMMANDS.with_borrow_mut(|q| q.push(command));
    WAKE.with_borrow(|wake| {
        if let Some(wake) = wake {
            wake()
        }
    });
    Ok(())
}

pub(crate) fn apply(mut view: ResMut<View>, data: Res<Portfolio>) {
    let n = data.assets.len();
    COMMANDS.with_borrow_mut(|queue| {
        for c in queue.drain(..) {
            match c {
                Command::Select(i) if i < n => view.choose(i),
                Command::Peer(i) if i < n => view.toggle_peer(i),
                Command::Benchmark(b) if b.is_none_or(|i| i < n) => view.phase.benchmark = b,
                Command::Phase(on) => view.mode = if on { Mode::Phase } else { Mode::Price },
                Command::Layers(on) => {
                    view.dimension = if on {
                        Dimension::Layers
                    } else {
                        Dimension::Flat
                    }
                }
                Command::Period(p) if PERIODS.contains(&p) => view.phase.period = p,
                Command::Cycles(c) if WINDOW_CYCLES.contains(&c) => view.phase.cycles = c,
                Command::Range(0) => view.timeline.fit_history(),
                Command::Range(days) => view.timeline.latest_days(f64::from(days)),
                Command::Zoom(f) if f > 0. && f.is_finite() => view.timeline.zoom(f),
                Command::Latest => view.latest(),
                Command::Reset => {
                    view.reset_camera();
                    view.timeline.reset_spacing();
                }
                Command::Inspect(d) => {
                    view.reveal((d.clamp(data.start, data.end) - data.start).num_days())
                }
                Command::PanTo(x) if x.is_finite() => view.timeline.go_to(x),
                Command::Start(x) if x.is_finite() => view.timeline.move_start(x),
                Command::End(x) if x.is_finite() => view.timeline.move_end(x),
                Command::Orbit(on) => view.touch_orbit = on,
                Command::Visibility(s) => {
                    view.solo = s == "solo";
                    view.all_layers = s == "all";
                }
                Command::Events(mode) => {
                    view.browser_events = mode != "off";
                    view.browse_archive = mode == "browse";
                }
                Command::DismissReading => view.show_readout = false,
                _ => {}
            }
        }
    });
}

fn send(topic: &str, value: serde_json::Value) {
    LISTENER.with_borrow(|slot| {
        if let Some(listener) = slot
            && let Err(error) =
                listener.call2(&JsValue::NULL, &topic.into(), &value.to_string().into())
        {
            bevy::log::error!("Dashboard update failed: {error:?}");
        }
    });
}

#[derive(PartialEq)]
pub(crate) struct SnapshotKey {
    mode: Mode,
    dimension: Dimension,
    settings: Settings,
    selected: usize,
    peers: Vec<usize>,
    solo: bool,
    all: bool,
    orbit: bool,
    readout: bool,
    left: f64,
    span: f64,
    day: i64,
}
#[derive(Default)]
pub(crate) struct Published {
    chart: Option<SnapshotKey>,
    events: Option<(usize, Settings, usize, bool)>,
    coverage: Option<(i64, usize, usize, bool)>,
}

pub(crate) fn publish(
    data: Res<Portfolio>,
    chart: Res<Chart>,
    phases: Res<Phases>,
    view: Res<View>,
    mut panel: ResMut<EventPanel>,
    mut cache: Local<Published>,
    mut contexts: EguiContexts,
) -> Result {
    let day = view.timeline.inspected();
    let date = data.start + Days::new(day as u64);
    let key = SnapshotKey {
        mode: view.mode,
        dimension: view.dimension,
        settings: view.phase,
        selected: view.selected,
        peers: view.comparisons.clone(),
        solo: view.solo,
        all: view.all_layers,
        orbit: view.touch_orbit,
        readout: view.show_readout,
        left: view.timeline.left,
        span: view.timeline.span,
        day,
    };
    let a = &data.assets[view.selected];
    let (from, to) = view.timeline.dates(&data);
    if cache.chart.as_ref() != Some(&key) {
        let rows:Vec<_>=data.assets.iter().enumerate().map(|(i,a)| {
            let q=a.as_of(date);
            let phase=if view.mode==Mode::Phase {phases.at(i,date)}else{None};
            json!({"close":q.map(|q|q.close),"quoteDate":q.map(|q|q.date),
                "change":q.zip(chart.windows[i]).map(|(q,w)|w.change(q.close)),
                "angle":phase.map(|(_,r)|r.degrees),"level":phase.map(|(_,r)|r.level),"phaseDate":phase.map(|(d,_)|d)})
        }).collect();
        let gap = view
            .phase
            .benchmark
            .filter(|_| view.mode == Mode::Price)
            .and_then(|i| controls::return_gap(a, &data.assets[i], from, date));
        send(
            "chart",
            json!({"selected":view.selected,"peers":view.comparisons,"phase":view.mode==Mode::Phase,
            "layers":view.dimension==Dimension::Layers,"benchmark":view.phase.benchmark,"cycles":view.phase.cycles,
            "period":view.phase.period,"required":view.phase.required_returns(),"gap":gap,"readout":view.show_readout,
            "visibility":if view.solo {"solo"}else if view.all_layers {"all"}else{"compared"},"orbit":view.touch_orbit,
            "left":view.timeline.left,"span":view.timeline.span,"total":view.timeline.total,"from":from,"to":to,"date":date,"rows":rows}),
        );
        cache.chart = Some(key);
    }
    if view.browser_events {
        let (archive, calculated) = panel.browser_archive(&data, &phases, &view);
        let pending = archive.pending();
        if pending {
            contexts
                .ctx_mut()?
                .request_repaint_after(std::time::Duration::from_millis(80));
        }
        let event_key = (view.selected, view.phase, archive.revision, pending);
        if cache.events != Some(event_key) {
            let rows: Vec<_> = calculated.iter().chain(archive.loaded(&a.symbol)).collect();
            send("events", json!({"rows":rows,"pending":pending}));
            cache.events = Some(event_key);
        }
        let coverage_key = (day, archive.revision, view.selected, pending);
        if cache.coverage != Some(coverage_key) {
            cache.coverage = Some(coverage_key);
            let coverage: Vec<_> = [Kind::Calendar, Kind::Filing, Kind::Headline]
                .iter()
                .map(|&k| format!("{} · {}", k.label(), archive.coverage(&a.symbol, date, k)))
                .collect();
            send("coverage", json!(coverage));
        }
    } else {
        cache.events = None;
        cache.coverage = None;
    }
    Ok(())
}
