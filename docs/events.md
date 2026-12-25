# Dates of interest

Select an asset and open **Events** in the toolbar. The list combines observations calculated from the local closes with independently dated calendar entries, filings and headlines. Selecting a row moves **Inspect date** to its date and brings it into view at the current zoom level. In the browser, **Earlier event** and **Later event** inspect consecutive matches. **Previous** and **Next** page through the list. In the desktop app they step through the matches. You can search by title, provider or detail, filter by event type and source, and enter dates as `YYYY-MM-DD`.

Enable **View → Event markers** to show the strip under the chart. Use **Events → Timeline markers** in the browser or **Markers** in the desktop app to choose the types shown. By default it shows unusual changes and calendar dates. Enable **Cycle landmark** for routine phase crossings, **SEC filing** for disclosures or **Headline** for news. Nearby marks share a dot and count at wide zooms. Click a dot to see its individual events and dates. **Show all dates** leaves that group.

**Nearby** shows external records within three calendar days on either side of the inspected date, including the source, date and time offset. A Sunday headline keeps its Sunday date. The inspector separately gives the most recent available quote and its observation date. Open **Source coverage** to see whether that source was imported, returned zero records, contains only examples, or could not be loaded. Timing alone cannot establish causation.

## Read a crossing in the bundled data

Choose **BTC-USD**, **FFT phase**, **512 sessions**, **3 cycles**, and **Benchmark → None**. In **Events**, choose **Cycle landmark** and search for `Return-cycle crest`. The forward crossings occur on 11 March 2022, 17 August 2023, 5 July 2024, 17 September 2025 and 8 September 2026. Select **17 August 2023**. The fitted return component passed its crest as its phase moved from approximately −0.73° to +0.16°. Switch the type to **Price move**, clear the search, and filter both date fields to that same day. The close fell 7.10%. Each observation has its own rule and evidence. [FFT analysis and worked examples](fft-phase.md)

## Calculated observations

Eye evaluates these rules in date order over the entire price history. Panning and changing the zoom preserve the dates. Changing the period, cycle count or benchmark recalculates the affected rules. Rules use observed closes and log returns. More than seven calendar days between successive observations starts a new run. A comparison pairs closing dates before differencing, so both returns span the same interval. Self-comparisons produce only single-asset price events.

| Event | First date marked | Evidence in the inspector |
| --- | --- | --- |
| Price move | The current log return is at least 3.5 robust standard deviations from the median of the **preceding** 60 returns. Consecutive qualifying days produce one entry. A zero or negligible median absolute deviation gives no score. | Previous and current close, simple percentage change, robust score and baseline dates. The scale is 1.4826 times the median absolute deviation. |
| Phase reversal | The selected asset’s fitted phase moves backward for at least three successive observations, covering at least 15° in total. The confirmation date is the first observation meeting both conditions. | Onset and confirmation dates, step count, angle traveled, current amplitude, relative strength and FFT settings. A weak component can change angle sharply. |
| Cycle landmark | The shortest signed angular step reaches or passes 0° or the ±180° boundary. Standalone events label a fitted return crest or trough. With a benchmark, the labels indicate in-phase or opposed components. | First observed date, forward or backward direction, angles on either side and amplitude or coherence. Wrapping at ±180° counts as one boundary crossing. |
| Correlation shift | With a benchmark selected, the absolute difference in Pearson correlation between two adjacent 30-return windows reaches 0.50. The first qualifying date marks each episode. | Both correlations and both date intervals. A flat window gives no estimate. |
| Coherence transition | The selected FFT pair moves from the low band (≤0.50) to the high band (≥0.80), or back. The first known band establishes a baseline. Values between the thresholds preserve it. | Entered band, coherence, benchmark and settings. An undefined phase or a long gap restarts tracking. |

The thresholds are fixed exploratory rules. The event dates use only observations available through that day. The price inputs are the same historical closing prices as the chart, so corporate actions or source revisions can affect the results.

## Calendars and publications

- **Civil calendar** places New Year’s Day on January 1 and Christmas on December 25 for every asset, including Bitcoin.
- **United States** marks full NYSE holiday closures on their observed dates, including the national days of mourning in December 2018 and January 2025 and Juneteenth beginning in 2022. [NYSE trading calendar](https://www.nyse.com/trade/hours-calendars)
- **Peru** places national public holidays on their local dates, including Holy Thursday, Good Friday and the two Fiestas Patrias dates. The additions for Ayacucho and Junín start in 2022, the Air Force holiday in 2023 and Flag Day in 2024. Local holidays and discretionary public-sector bridge days fall outside this calendar. [Peruvian government holiday archive](https://www.gob.pe/feriados/historicos)
- **SEC EDGAR** imports each mapped issuer’s 8-K and 6-K current reports and amendments, including archived submission pages. Item 2.02 identifies results disclosures. The timeline uses the New York date of acceptance and retains the original instant as UTC and the filing date. When an acceptance time is missing it uses the filing date and labels the missing time. The bundled snapshot includes one verified example per stock. The full import replaces those examples. [SEC submission APIs and bulk files](https://www.sec.gov/search-filings/edgar-application-programming-interfaces)
- **Benzinga via Massive** imports publisher-tagged stock and ETF headlines, original publication times, IDs and links. Articles appear on their New York publication date. Running the import requires a key with historical Benzinga access and permission to publish this metadata to the viewer’s audience. The bundled snapshot has no licensed headline history. [Benzinga news feed and field definitions](https://massive.com/knowledge-base/article/what-does-massives-benzinga-news-feed-contain)

## Refresh a snapshot

Run from the repository root with Python 3.9 or newer and the America/New_York time zone installed. The default reads `data/portfolio.csv` and `data/prices/` for the symbols and trailing ten-year date range. Pass `--data /path/to/snapshot` to select another directory.

```sh
# Regenerate calendar entries and the verified filing examples.
python3 scripts/refresh_events.py

# Set SEC_USER_AGENT to your organization/project and operator contact first.
python3 scripts/refresh_events.py --sec

# Alternatively, import an official SEC bulk download without a network connection.
python3 scripts/refresh_events.py --sec-zip /path/to/submissions.zip

# Set MASSIVE_API_KEY in the import environment when licensed for distribution.
python3 scripts/refresh_events.py --licensed-news
```

The importer rate-limits SEC requests, follows submission archives and news pagination, and deduplicates by SEC accession or Benzinga article ID within each asset. An immutable CSV holds each nonempty source/asset/year slice. The importer publishes `events/index.csv` atomically after all requested sources complete. An interrupted refresh leaves the previous index readable. Matching covered slices from providers omitted on a refresh are preserved. A successful empty slice is marked covered with a count of zero.

The web server serves the published CSVs under `/data/events/`. Native and browser clients load the index and request slices as you inspect dates, enable markers or search. Provider keys and raw articles stay out of the app and container. Restart the native viewer or reload the web page after publishing a snapshot. Existing price-only snapshots continue to support calculated events.

Run the checks with `cargo test --locked --workspace` and `python3 -m unittest discover -s scripts -p 'test_refresh_events.py'`.
