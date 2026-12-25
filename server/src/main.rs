use axum::{Router, routing::get};
use std::{net::SocketAddr, path::PathBuf};
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address: SocketAddr = std::env::var("EYE_BIND")
        .unwrap_or_else(|_| match std::env::var("PORT") {
            Ok(port) => format!("0.0.0.0:{port}"),
            Err(_) => "127.0.0.1:3000".into(),
        })
        .parse()?;
    let bundles = std::env::var_os("EYE_WASM_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "target/eye-web".into());
    let data = std::env::var_os("EYE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "data".into());
    for backend in ["webgpu", "webgl2"] {
        for file in ["eye.js", "eye_bg.wasm"] {
            let path = bundles.join(backend).join(file);
            if !path.is_file() {
                return Err(format!(
                    "Missing {}. Run scripts/build-web.sh first.",
                    path.display()
                )
                .into());
            }
        }
    }
    let controls = bundles.join("ui");
    for file in [
        "index.html",
        "viewer.js",
        "dashboard.js",
        "model.js",
        "event-list.js",
        "timeline.js",
        "dashboard.css",
        "inter.ttf",
    ] {
        if !controls.join(file).is_file() {
            return Err(
                format!("Missing browser control asset {file}. Run scripts/build-web.sh.").into(),
            );
        }
    }
    if !data.join("portfolio.csv").is_file() || !data.join("prices").is_dir() {
        return Err(format!(
            "Expected portfolio.csv and prices/ under {}",
            data.display()
        )
        .into());
    }
    let app = Router::new()
        .route("/healthz", get(|| async { "ok\n" }))
        .route_service("/", ServeFile::new(controls.join("index.html")))
        .route_service("/viewer.js", ServeFile::new(controls.join("viewer.js")))
        .nest_service("/ui", ServeDir::new(controls))
        .nest_service("/wasm", ServeDir::new(bundles).precompressed_gzip())
        .nest_service("/data", ServeDir::new(data));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("Eye is listening on http://{}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate => {}
    }
}
