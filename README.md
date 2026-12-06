# Eye

Eye is a Bevy viewer for stocks, ETFs, crypto and FX that runs on the desktop and in a browser. Each colored layer shows one asset on a shared calendar. The viewer opens on the FFT phase of each asset’s own returns. Choose **Price** for closing-price history, shown as a percentage change over the visible interval. Both views share the same scrolling timeline and inspector.

## Quick start

Install Git and the current stable Rust toolchain, which includes Cargo. [Rust installer](https://rustup.rs/)

Clone the repository and launch the viewer with the bundled prices.

```sh
git clone https://github.com/pinsky-three/eye.git
cd eye
cargo run --release --locked
```

The first build downloads and compiles the dependencies, then opens the chart in a desktop window. For later launches, run `cargo run --release --locked` from the same directory. The viewer reads its prices from local CSVs and works offline once built.

## Run in a browser

From the repository root, install the WebAssembly target and the CLI version matching `Cargo.lock`, build the two browser bundles, and start the Axum server.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.128
./scripts/build-web.sh
cargo run --locked -p eye-server
```

Open the [local viewer](http://127.0.0.1:3000/). The chart, FFT analysis, timeline and inspector all run in the browser. Axum serves the page, the renderer bundle, the portfolio manifest and one CSV per listed asset. The font and ribbon shader are compiled into each bundle. Changing the CSVs takes effect on page reload. Rebuild the bundles after changing the viewer code. The build script accepts an alternate CLI path in `WASM_BINDGEN`.

The page checks for a WebGPU adapter before downloading a renderer. With no adapter it selects WebGL2. If the WebGPU device fails during startup, the page reloads once in WebGL2 mode. The server serves compressed bundles to browsers that support gzip. To exercise the fallback directly, open the [WebGL2 viewer](http://127.0.0.1:3000/?renderer=webgl2). For WebGPU outside localhost, serve over HTTPS. [Bevy’s browser renderer notes](https://github.com/bevyengine/bevy/blob/v0.18.1/examples/README.md#webgl2-and-webgpu) · [WebGPU browser requirements](https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API)

The server defaults to loopback on port 3000. Set `PORT` to listen on all interfaces on that port, or set `EYE_BIND` to override the full listen address. Configure `EYE_DATA_DIR` to serve a different snapshot and `EYE_WASM_DIR` to relocate the generated bundles (default `target/eye-web`). The HTML and bootstrap JavaScript are included in the server binary.

## Run with Docker

From the repository root, build the image and start the browser viewer. Docker builds the Axum server and both WebAssembly renderers from source. The first build also compiles Bevy.

```sh
docker build -t eye:local .
docker run --rm --read-only -p 127.0.0.1:8080:8080 eye:local
```

Open the [container viewer](http://127.0.0.1:8080/). The image includes the bundled CSV snapshot and runs without a server GPU. For hosting settings, health checks and a private Cloud Run example, see the [container deployment guide](docs/deployment.md).

## Explore the chart

- In **FFT phase**, choose a **Period** of 3, 8, 16, 32, 64, 128, 256, 512 or 1,024 observed sessions. Set **Window** to 2–8 cycles to choose how much history to use. Leave **Benchmark** at **None** to explore each asset independently, or select a symbol to compare every layer with it. Changing these settings keeps the date range and inspection date.
- Scroll the mouse wheel or swipe horizontally or vertically over the chart to travel through time. Scroll up for earlier dates. Drag the middle of the highlighted interval in the year rail to move faster, click the rail to jump, or choose **Latest** to return to the end.
- Use **+**, **−**, or a trackpad pinch to change the spacing between days. Drag either end of the highlighted interval to resize it from one side. Choose **10Y** to fit the entire available snapshot. The full-history view stays fitted when you resize the window. Drag the chart to orbit. **Reset view** restores the initial viewing angle and day spacing.
- Click an asset to identify its layer or choose **Solo asset** to isolate it. In **Price**, the baseline is the last close on or before the first visible day. A newly listed asset uses its first available close. Hover over an asset for its full-history price change and coverage dates.
- Drag **Inspect date** to read the selected layer. **Observation** shows the date of the underlying sample. Scrolling keeps the inspector at the same relative position in the interval.

Both views fade at the edges of the plotted interval. The price view briefly holds the first or last close beyond an asset’s history. The phase view draws the fade only where phase estimates exist.

## Dates of interest

Click **Events** below the chart to find price moves, phase reversals or benchmark correlation changes for the selected asset. Use **Markers** to add routine crossings, disclosures or headlines to the timeline. **Nearby** shows calendar dates and publications within three days of the inspected date. The bundled event archive includes US and Peruvian calendars and eight SEC filing examples. [Rules, Bitcoin walkthrough and historical import commands](docs/events.md)

## Reading FFT phase

At the defaults of 16 sessions and 3 cycles, Eye estimates the phase from the latest 48 observed daily log returns. A crest in the fitted return component is 0°. A trough is ±180°, where the ribbon wraps to the opposite edge. The inspector shows the component’s amplitude in log-return percent. Opacity scales with its amplitude relative to the window’s return variation.

In benchmark mode, Eye first matches closing dates and then calculates both returns over those same intervals. It averages the cross-spectrum across four non-overlapping windows. Positive phase means the asset’s component is ahead of the benchmark within that cycle. Coherence ranges from 0 to 1 and controls opacity. A 16-session comparison with 3 cycles per window needs 192 matched returns. The daily CSVs record dates only, so different market closing times can affect the comparison.

A cycle uses each asset’s observed sessions, including weekends for Bitcoin. Comparisons count shared sessions. A gap longer than seven calendar days restarts the calculation. Blank readings indicate insufficient observations or an undefined angle. Use the 3-session period for the shortest histories. The viewer caches the active analysis and its meshes so panning and zooming reuse the same dated estimates.

Follow a dollar through an eight-session toy cycle, then reproduce the VOO and PEN=X benchmark readings from the bundled CSVs. The guide includes the price, daily return, phase and coherence equations. The interactive example opens locally in a browser. [FFT phase guide](docs/fft-phase.md) · [Interactive toy market](docs/reading-a-phase-cycle.html)

To compare window lengths, select **BTC-USD**, turn on **Solo asset**, set **Period** to **512 sessions** and inspect **25 Sep 2023**. Switch **Window** between 2, 3 and 4 cycles to see how much the phase depends on the lookback. [Worked Bitcoin example](docs/fft-phase.md#choosing-how-many-cycles-to-use)

## Bundled snapshot

The 11 symbols visible in the reference images have 24,005 daily closes from December 5, 2016 through December 4, 2026. The snapshot uses the last completed UTC day as of December 5, 2026. ANT starts November 19, 2026 and CBRS starts May 14, 2026. Bitcoin includes weekends. PEN=X is quoted in PEN per USD.

Prices come from Yahoo Finance’s daily chart response (`interval=1d`, `indicators.quote[0].close`). Dates use the exchange time zone. The CSVs retain up to six decimal places, omit missing closes and exclude the open December 5 Bitcoin session. The display measures price change and excludes cash dividends, portfolio weights and position sizes. [Example source response for VOO](https://query1.finance.yahoo.com/v8/finance/chart/VOO?period1=1480896000&period2=1796428800&interval=1d)

## Use another snapshot

Edit [the asset list](data/portfolio.csv) and the matching files in [data/prices](data/prices), then restart. An alternate snapshot directory can be passed as the first argument.

```sh
cargo run --release --locked -- /path/to/snapshot
```

A snapshot contains a `portfolio.csv` with the columns `symbol,name,category,currency,color` and a `prices/<symbol>.csv` for every asset. Colors are six-digit sRGB hex values. Here are two rows from VOO.

```csv
date,close
2026-12-03,679.47998
2026-12-04,669.369995
```

The viewer takes the trailing ten calendar years ending on the latest quote across the snapshot. It sorts rows by date and reports duplicate dates, invalid prices and assets with no data in that window. Gaps and short histories retain their calendar positions. Line segments connect consecutive available observations.

## Rendering

At startup, Eye uploads each asset’s daily samples in indexed ribbon meshes covering roughly 90 days apiece. Adjacent meshes share one quote at their seam. While scrolling, Bevy draws the chunks intersecting the measured interval and its two short fades. A shader positions the ridge from the original close and tapers its opacity to zero at both edges. Scroll and zoom reuse the GPU geometry.

The chart looks up visible dates with binary search and updates the opening close and common vertical scale when the visible days change. Depth order stays fixed while panning. Bevy uses an event-driven window loop so input can wake the viewer while it is idle.
