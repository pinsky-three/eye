mod data;
mod event_archive;
mod event_ui;
mod events;
mod phase;
mod scene;
mod timeline;
mod ui;
#[cfg(target_arch = "wasm32")]
mod web;

use bevy::{
    asset::AssetEventSystems, prelude::*, window::WindowResizeConstraints, winit::WinitSettings,
};
use bevy_egui::{EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass};
use data::Portfolio;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> AppExit {
    use std::path::PathBuf;
    let mut args = std::env::args_os().skip(1);
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"));
    if args.next().is_some() {
        eprintln!("Usage: eye [data-directory]");
        return AppExit::error();
    }
    let portfolio = match Portfolio::load(&dir) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("Could not load portfolio: {error}");
            return AppExit::error();
        }
    };
    run(portfolio, dir)
}

// The page loads the snapshot before starting the browser event loop.
#[cfg(target_arch = "wasm32")]
fn main() {}

fn run(portfolio: Portfolio, data_root: std::path::PathBuf) -> AppExit {
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Eye — Portfolio".into(),
            resolution: (1260, 800).into(),
            #[cfg(target_arch = "wasm32")]
            canvas: Some("#eye".into()),
            #[cfg(target_arch = "wasm32")]
            fit_canvas_to_parent: true,
            desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
            resize_constraints: WindowResizeConstraints {
                min_width: 840.,
                min_height: 550.,
                ..default()
            },
            ..default()
        }),
        ..default()
    });
    // Submit this interaction's camera and UI together on the host thread.
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    let mut app = App::new();
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Last, web::notify_ready.run_if(run_once));
    app.insert_resource(ui::View::new(&portfolio))
        .insert_resource(event_ui::EventPanel::new(data_root))
        .insert_resource(scene::Chart::new(&portfolio))
        .init_resource::<phase::Phases>()
        .insert_resource(portfolio)
        .insert_resource(ClearColor(Color::srgb_u8(15, 21, 27)))
        .insert_resource(WinitSettings::desktop_app())
        .add_plugins(plugins)
        .add_plugins((EguiPlugin::default(), scene::RibbonPlugin))
        .add_systems(Startup, scene::setup)
        .add_systems(
            EguiPrimaryContextPass,
            (ui::configure.run_if(run_once), ui::draw).chain(),
        )
        .add_systems(
            PostUpdate,
            // Register new meshes before Bevy gathers material changes and
            // visible entities for this frame's render extraction.
            (scene::phase_layers, scene::scroll_layers)
                .chain()
                .after(EguiPostUpdateSet::EndPass)
                .before(AssetEventSystems)
                .before(TransformSystems::Propagate),
        )
        .run()
}
