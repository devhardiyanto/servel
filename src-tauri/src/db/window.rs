//! Jendela Kova Database (satu jendela, label `kova-db`).

use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "kova-db";

static OPEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Buka atau fokuskan jendela Kova Database. `connection_id` dipilih di
/// sidebar (dikirim lewat event `kova-db-select` kalau jendela sudah ada).
#[tauri::command]
pub async fn db_open_window<R: Runtime>(app: AppHandle<R>, connection_id: Option<String>) -> Result<String, String> {
    // WebView2 membutuhkan event loop tetap berjalan saat jendela dibuat.
    // Serialisasi permintaan supaya klik bersamaan tetap membuka satu jendela.
    let _open = OPEN.lock().await;
    tauri::async_runtime::spawn_blocking(move || open_window(app, connection_id))
        .await
        .map_err(|e| format!("could not start Kova Database: {e}"))?
}

fn open_window<R: Runtime>(app: AppHandle<R>, connection_id: Option<String>) -> Result<String, String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(id) = connection_id {
            let _ = app.emit_to(LABEL, "kova-db-select", id);
        }
        return Ok(LABEL.to_string());
    }
    let mut url = String::from("index.html?view=database");
    if let Some(id) = &connection_id {
        url.push_str("&conn=");
        url.push_str(&urlencode(id));
    }
    let win = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App(url.into()))
        .title("Kova Database")
        .inner_size(1240.0, 800.0)
        .min_inner_size(720.0, 440.0)
        .background_color(tauri::window::Color(0x15, 0x17, 0x1b, 0xff))
        .build()
        .map_err(|e| format!("could not open Kova Database: {}", e))?;
    crate::editor::disable_browser_keys(&win);
    Ok(LABEL.to_string())
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn urlencode_escapes() {
        assert_eq!(super::urlencode("a b/c"), "a%20b%2Fc");
    }
}
