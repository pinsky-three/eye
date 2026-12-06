use crate::data::Portfolio;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, Response};

pub async fn fetch_text(path: &str) -> Result<String, String> {
    let window = web_sys::window().ok_or("Browser window unavailable")?;
    let response: Response = JsFuture::from(window.fetch_with_str(path))
        .await
        .map_err(|error| format!("Fetching {path}: {error:?}"))?
        .dyn_into()
        .map_err(|_| format!("{path}: invalid HTTP response"))?;
    if !response.ok() {
        return Err(format!("{path}: HTTP {}", response.status()));
    }
    let body = response.text().map_err(|e| format!("{path}: {e:?}"))?;
    JsFuture::from(body)
        .await
        .map_err(|e| format!("{path}: {e:?}"))?
        .as_string()
        .ok_or_else(|| format!("{path}: expected CSV text"))
}

#[wasm_bindgen]
pub struct BrowserPortfolio(Portfolio);

#[wasm_bindgen]
pub async fn load_snapshot() -> Result<BrowserPortfolio, JsError> {
    Portfolio::fetch()
        .await
        .map(BrowserPortfolio)
        .map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
impl BrowserPortfolio {
    pub fn start(self) {
        crate::run(self.0, "/data".into());
    }
}

pub fn notify_ready() {
    if let (Some(window), Ok(event)) = (web_sys::window(), Event::new("eye-ready")) {
        let _ = window.dispatch_event(&event);
    }
}
