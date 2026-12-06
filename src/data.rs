use bevy::prelude::Resource;
use chrono::{Days, Months, NaiveDate};
use serde::Deserialize;
use std::{collections::HashSet, path::Path};

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Quote {
    pub date: NaiveDate,
    pub close: f64,
}

#[derive(Deserialize)]
struct Entry {
    symbol: String,
    name: String,
    category: String,
    currency: String,
    color: String,
}

pub struct Asset {
    pub symbol: String,
    pub name: String,
    pub category: String,
    pub currency: String,
    pub rgb: [u8; 3],
    pub quotes: Vec<Quote>,
}

impl Asset {
    pub fn change(&self, close: f64) -> f64 {
        (close / self.quotes[0].close - 1.0) * 100.0
    }

    pub fn as_of(&self, date: NaiveDate) -> Option<Quote> {
        let count = self.quotes.partition_point(|quote| quote.date <= date);
        count.checked_sub(1).map(|index| self.quotes[index])
    }
}

#[derive(Resource)]
pub struct Portfolio {
    pub assets: Vec<Asset>,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

fn parse_csv<T: serde::de::DeserializeOwned>(path: &Path, bytes: &[u8]) -> Result<Vec<T>, String> {
    csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(bytes)
        .deserialize()
        .collect::<Result<_, _>>()
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn parse_manifest(path: &Path, bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let entries: Vec<Entry> = parse_csv(path, bytes)?;
    let mut symbols = HashSet::new();
    for entry in &entries {
        let symbol = &entry.symbol;
        if symbol.is_empty()
            || !symbol
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-=.^_".contains(&c))
            || !symbols.insert(symbol)
        {
            return Err(format!(
                "Invalid or duplicate symbol in portfolio.csv: {symbol:?}"
            ));
        }
    }
    Ok(entries)
}

impl Portfolio {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
        let manifest = dir.join("portfolio.csv");
        let entries = parse_manifest(&manifest, &read(&manifest)?)?;
        let mut series = Vec::with_capacity(entries.len());
        for entry in entries {
            let path = dir.join("prices").join(format!("{}.csv", entry.symbol));
            let quotes = parse_csv(&path, &read(&path)?)?;
            series.push((entry, quotes));
        }
        Self::from_series(series)
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn fetch() -> Result<Self, String> {
        let path = "/data/portfolio.csv";
        let manifest = crate::web::fetch_text(path).await?;
        let entries = parse_manifest(Path::new(path), manifest.as_bytes())?;
        let requests = entries.into_iter().map(|entry| async move {
            let path = format!("/data/prices/{}.csv", entry.symbol);
            let csv = crate::web::fetch_text(&path).await?;
            let quotes = parse_csv(Path::new(&path), csv.as_bytes())?;
            Ok::<_, String>((entry, quotes))
        });
        Self::from_series(futures_util::future::try_join_all(requests).await?)
    }

    fn from_series(series: Vec<(Entry, Vec<Quote>)>) -> Result<Self, String> {
        let mut assets = Vec::with_capacity(series.len());
        for (entry, mut quotes) in series {
            let symbol = entry.symbol;
            let hex = entry.color.trim_start_matches('#');
            let value = u32::from_str_radix(hex, 16)
                .ok()
                .filter(|_| hex.len() == 6)
                .ok_or_else(|| format!("{symbol}: expected a six-digit RGB color"))?;
            quotes.sort_by_key(|quote| quote.date);
            if quotes.is_empty() {
                return Err(format!("{symbol}: price file is empty"));
            }
            if let Some(quote) = quotes
                .iter()
                .find(|quote| !quote.close.is_finite() || quote.close <= 0.0)
            {
                return Err(format!("{symbol}: invalid close on {}", quote.date));
            }
            if let Some(pair) = quotes.windows(2).find(|pair| pair[0].date == pair[1].date) {
                return Err(format!("{symbol}: duplicate quote on {}", pair[0].date));
            }
            assets.push(Asset {
                symbol,
                name: entry.name,
                category: entry.category,
                currency: entry.currency,
                rgb: [(value >> 16) as u8, (value >> 8) as u8, value as u8],
                quotes,
            });
        }
        let end = assets
            .iter()
            .filter_map(|asset| asset.quotes.last())
            .map(|quote| quote.date)
            .max()
            .ok_or("portfolio.csv contains no assets")?;
        let cutoff = end
            .checked_sub_months(Months::new(120))
            .and_then(|date| date.checked_add_days(Days::new(1)))
            .ok_or("Snapshot date is outside the supported calendar")?;
        for asset in &mut assets {
            asset.quotes.retain(|quote| quote.date >= cutoff);
            if asset.quotes.is_empty() {
                return Err(format!(
                    "{}: no quotes in the trailing ten years ending {end}",
                    asset.symbol
                ));
            }
        }
        let start = assets
            .iter()
            .map(|asset| asset.quotes[0].date)
            .min()
            .unwrap();
        Ok(Self { assets, start, end })
    }

    pub fn day_center(&self, date: NaiveDate) -> f64 {
        (date - self.start).num_days() as f64 + 0.5
    }

    pub fn days(&self) -> i64 {
        (self.end - self.start).num_days()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("prices")).unwrap();
        fs::write(dir.path().join("portfolio.csv"),
            "symbol,name,category,currency,color\nA,First,Stock,USD,C4DB77\nB,Second,Crypto,USD,F3BF6C\n").unwrap();
        fs::write(
            dir.path().join("prices/A.csv"),
            "date,close\n2026-12-04,120\n2016-12-04,5\n2016-12-05,100\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("prices/B.csv"),
            "date,close\n2026-05-16,80\n2026-05-17,84\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn mixed_histories_share_the_calendar_and_have_independent_baselines() {
        let dir = fixture();
        let data = Portfolio::load(dir.path()).unwrap();
        let a = &data.assets[0];
        let b = &data.assets[1];
        assert_eq!(data.start, "2016-12-05".parse::<NaiveDate>().unwrap());
        assert_eq!(a.quotes.len(), 2);
        assert!(b.as_of(data.start).is_none());
        assert_eq!(b.change(b.quotes[0].close), 0.);
        assert!((b.change(b.quotes[1].close) - 5.).abs() < 1e-9);
        // The inspector reports the last observed date when an asset has a gap.
        assert_eq!(a.as_of(b.quotes[1].date).unwrap().date, data.start);
    }

    #[test]
    fn visible_returns_use_the_opening_quote_and_respect_listing_dates() {
        let dir = fixture();
        let data = Portfolio::load(dir.path()).unwrap();
        let mut chart = crate::scene::Chart::new(&data);
        chart.update(&data, (data.start, data.start), &[]);
        assert!(chart.windows[1].is_none());
        assert!(
            chart.tick < 1.,
            "A close ten years later must not set today's vertical scale"
        );
        let new_asset = &data.assets[1];
        let first = new_asset.quotes[0];
        let last = new_asset.quotes[1];
        chart.update(&data, (first.date.pred_opt().unwrap(), last.date), &[]);
        let w = chart.windows[1].unwrap();
        assert_eq!(w.base.date, first.date);
        assert!((w.change(w.last.close) - 5.).abs() < 1e-9);
        chart.update(&data, (last.date, last.date), &[]);
        assert_eq!(chart.windows[1].unwrap().base.close, last.close);
    }

    #[test]
    fn decade_axis_fits_large_gains_and_bounds_the_possible_loss() {
        let dir = fixture();
        fs::write(
            dir.path().join("prices/A.csv"),
            "date,close\n2016-12-05,100\n2020-01-02,50\n2026-12-04,16500\n",
        )
        .unwrap();
        let data = Portfolio::load(dir.path()).unwrap();
        let mut chart = crate::scene::Chart::new(&data);
        chart.update(&data, (data.start, data.end), &[]);
        assert_eq!(chart.low, -100.);
        assert!(chart.low + 4. * chart.tick >= 16400.);
    }

    #[test]
    fn invalid_quotes_report_the_symbol_and_date() {
        let dir = fixture();
        let path = dir.path().join("prices/B.csv");
        for (rows, expected) in [
            ("2026-05-16,1\n2026-05-16,2", "duplicate quote"),
            ("2026-05-16,NaN", "invalid close"),
            ("2026-05-16,0", "invalid close"),
        ] {
            fs::write(&path, format!("date,close\n{rows}\n")).unwrap();
            assert_eq!(
                Portfolio::load(dir.path()).err().unwrap(),
                format!("B: {expected} on 2026-05-16")
            );
        }
    }
}
