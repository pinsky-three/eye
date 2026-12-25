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
    pub fn catalog(&self) -> String {
        let assets: Vec<_> = self.0.assets.iter().map(|asset| serde_json::json!({
            "symbol":asset.symbol, "name":asset.name, "currency":asset.currency, "category":asset.category,
            "color":format!("#{:02x}{:02x}{:02x}",asset.rgb[0],asset.rgb[1],asset.rgb[2])
        })).collect();
        serde_json::json!({"assets":assets,"start":self.0.start,"end":self.0.end,
            "periods":crate::phase::PERIODS,"cycles":crate::phase::WINDOW_CYCLES.collect::<Vec<_>>()}).to_string()
    }

    pub fn start(self) {
        // egui's first pass can precede winit's initial resize notification.
        let size = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("eye"))
            .map(|c| {
                (
                    c.client_width().max(1) as u32,
                    c.client_height().max(1) as u32,
                )
            })
            .unwrap_or((1260, 800));
        crate::run(self.0, "/data".into(), size);
    }
}

pub fn notify_ready() {
    if let (Some(window), Ok(event)) = (web_sys::window(), Event::new("eye-ready")) {
        let _ = window.dispatch_event(&event);
    }
}
