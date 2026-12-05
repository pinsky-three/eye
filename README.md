# Eye

Eye is a native Bevy viewer for a portfolio of stocks, ETFs, crypto and FX. Each colored layer traces one asset’s daily closing price on a shared calendar. At the default window size the chart opens on the latest six months. Scrolling moves that interval through ten years of daily observations. All layers share a percentage scale for the visible interval.

## Quick start

Install Git and the current stable Rust toolchain, which includes Cargo. [Rust installer](https://rustup.rs/)

Clone the repository and launch the viewer with the bundled prices.

```sh
git clone https://github.com/pinsky-three/eye.git
cd eye
cargo run --release --locked
```

The first build downloads and compiles the dependencies, then opens the chart in a desktop window. For later launches, run `cargo run --release --locked` from the same directory. The viewer reads its prices from local CSVs and works offline once built.

## Explore the chart

- Scroll the mouse wheel or swipe horizontally or vertically over the chart to travel through time. Scroll up for earlier dates. Drag the middle of the highlighted interval in the year rail to move faster, click the rail to jump, or choose **Latest** to return to the end.
- Use **+**, **−**, or a trackpad pinch to change the spacing between days. Drag either end of the highlighted interval to resize it from one side. Choose **10Y** to fit the entire available snapshot. The full-history view stays fitted when you resize the window. Drag the chart to orbit. **Reset view** restores the initial viewing angle and day spacing.
- Click an asset to identify its layer or choose **Solo asset** to isolate it. The layer, asset list and inspector use the last close on or before the first visible day as their baseline. A newly listed asset uses its first available close. Hover over an asset for its full-history change and coverage dates.
- Drag **Inspect date** within the visible interval to read the price. **Observation** shows the actual quote date, including on weekends or holidays. Scrolling keeps the inspector at the same relative position in the interval.

The ribbons fade at both ends of the plotted interval, following earlier and later recorded closes as you scroll. Beyond an asset’s history, the fade briefly holds its first or last closing price. The inspector and return calculations use the measured interval.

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
