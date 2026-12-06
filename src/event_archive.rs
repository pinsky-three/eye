//! Optional archive. Request immutable shards by symbol, source and date range.
use crate::events::{Event, Kind};
use chrono::NaiveDate;
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, mpsc},
};

#[derive(Deserialize)]
struct Entry {
    scope: String,
    kind: Kind,
    start: NaiveDate,
    end: NaiveDate,
    status: String,
    count: usize,
    file: String,
}

enum State {
    Pending,
    Ready(Vec<Event>),
    Failed(String),
}

type Reply = (String, Result<String, String>);

pub struct Archive {
    #[cfg(not(target_arch = "wasm32"))]
    root: PathBuf,
    index: Vec<Entry>,
    index_error: Option<String>,
    indexed: bool,
    files: HashMap<String, State>,
    sender: mpsc::Sender<Reply>,
    receiver: Mutex<mpsc::Receiver<Reply>>,
    pub revision: usize,
}

fn parse<T: serde::de::DeserializeOwned>(body: &str) -> Result<Vec<T>, String> {
    csv::Reader::from_reader(body.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())
}

impl Archive {
    pub fn new(_data: PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel();
        let archive = Self {
            #[cfg(not(target_arch = "wasm32"))]
            root: _data.join("events"),
            index: Vec::new(),
            index_error: None,
            indexed: false,
            revision: 0,
            files: HashMap::new(),
            sender,
            receiver: Mutex::new(receiver),
        };
        archive.request("index.csv".into());
        archive
    }

    fn request(&self, name: String) {
        let sender = self.sender.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let root = self.root.clone();
            std::thread::spawn(move || {
                let result = std::fs::read_to_string(root.join(&name)).map_err(|e| e.to_string());
                let _ = sender.send((name, result));
            });
        }
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let result = crate::web::fetch_text(&format!("/data/events/{name}")).await;
            let _ = sender.send((name, result));
        });
    }

    pub fn poll(&mut self) {
        for (name, result) in self.receiver.get_mut().unwrap().try_iter() {
            self.revision += 1;
            if name == "index.csv" {
                self.indexed = true;
                match result.and_then(|s| parse::<Entry>(&s)).and_then(|entries| {
                    if entries.iter().all(|e| {
                        e.start <= e.end
                            && if e.count == 0 {
                                e.file.is_empty()
                            } else {
                                e.file.strip_suffix(".csv").is_some_and(|s| {
                                    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
                                })
                            }
                    }) {
                        Ok(entries)
                    } else {
                        Err("Invalid event index".into())
                    }
                }) {
                    Ok(entries) => self.index = entries,
                    Err(e) => self.index_error = Some(e),
                }
            } else {
                let parsed = result
                    .and_then(|s| parse::<Event>(&s))
                    .and_then(|mut events| {
                        let e = self
                            .index
                            .iter()
                            .find(|e| e.file == name)
                            .ok_or("Missing index entry")?;
                        if events.len() != e.count
                            || events
                                .iter()
                                .any(|r| r.kind != e.kind || r.date < e.start || r.date > e.end)
                        {
                            return Err("Shard disagrees with its index".into());
                        }
                        events.sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
                        Ok(events)
                    });
                self.files.insert(
                    name,
                    match parsed {
                        Ok(rows) => State::Ready(rows),
                        Err(err) => State::Failed(err),
                    },
                );
            }
        }
    }

    pub fn ensure(&mut self, symbol: &str, start: NaiveDate, end: NaiveDate, kinds: &[Kind]) {
        for e in &self.index {
            if (e.scope == symbol || e.scope == "*")
                && e.start <= end
                && e.end >= start
                && kinds.contains(&e.kind)
                && e.count > 0
                && !self.files.contains_key(&e.file)
            {
                self.request(e.file.clone());
                self.files.insert(e.file.clone(), State::Pending);
            }
        }
    }

    pub fn pending(&self) -> bool {
        !self.indexed || self.files.values().any(|s| matches!(s, State::Pending))
    }

    pub fn loaded<'a>(&'a self, symbol: &'a str) -> impl Iterator<Item = &'a Event> {
        self.index
            .iter()
            .filter(move |e| e.scope == "*" || e.scope == symbol)
            .filter_map(|e| {
                if let Some(State::Ready(rows)) = self.files.get(&e.file) {
                    Some(rows.iter())
                } else {
                    None
                }
            })
            .flatten()
    }

    pub fn coverage(&self, symbol: &str, day: NaiveDate, kind: Kind) -> String {
        if let Some(err) = &self.index_error {
            return format!("archive unavailable ({err})");
        }
        if !self.indexed {
            return "loading index".into();
        }
        let Some(e) = self.index.iter().find(|e| {
            (e.scope == symbol || e.scope == "*")
                && e.kind == kind
                && e.start <= day
                && e.end >= day
        }) else {
            return "outside archive coverage".into();
        };
        match self.files.get(&e.file) {
            Some(State::Failed(err)) => format!("load failed ({err})"),
            Some(State::Pending) => "loading".into(),
            _ if e.status == "covered" => format!("{} records · {} to {}", e.count, e.start, e.end),
            _ => e.status.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn finish(archive: &mut Archive) {
        let start = std::time::Instant::now();
        while archive.pending() {
            archive.poll();
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::yield_now();
        }
    }

    #[test]
    fn missing_archive_is_optional_and_reports_missing_coverage() {
        let tmp = tempdir().unwrap();
        let mut a = Archive::new(tmp.path().into());
        finish(&mut a);
        let day = "2024-01-01".parse().unwrap();
        assert!(
            a.coverage("NVDA", day, Kind::Filing)
                .contains("unavailable")
        );
        assert_eq!(a.loaded("NVDA").count(), 0);
    }

    #[test]
    fn index_loads_only_requested_sources_and_years() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("events");
        std::fs::create_dir(&root).unwrap();
        let file = format!("{}.csv", "a".repeat(64));
        let other = format!("{}.csv", "b".repeat(64));
        std::fs::write(root.join(&file), "date,kind,title,detail,source,url,id\n2023-05-24,Filing,Results,8-K,SEC EDGAR,,sec/1\n").unwrap();
        std::fs::write(root.join("index.csv"), format!(
            "scope,kind,start,end,status,count,file\nNVDA,Filing,2023-01-01,2023-12-31,covered,1,{file}\nNVDA,Headline,2023-01-01,2023-12-31,not imported,0,\nNVDA,Filing,2022-01-01,2022-12-31,covered,1,{other}\n"
        )).unwrap();
        let mut a = Archive::new(tmp.path().into());
        finish(&mut a);
        assert!(a.files.is_empty());
        let day = "2023-05-24".parse().unwrap();
        a.ensure("NVDA", day, day, &[Kind::Filing, Kind::Headline]);
        finish(&mut a);
        assert_eq!(a.files.len(), 1);
        let records: Vec<_> = a.loaded("NVDA").collect();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].date, day);
        assert_eq!(a.loaded("AMD").count(), 0);
        assert!(
            a.coverage("NVDA", day, Kind::Headline)
                .contains("not imported")
        );
    }
}
