//! Replay (canvas NB3, NB4): kirim ulang request yang direkam Inspector ke
//! dev server project ini. Tujuan selalu `127.0.0.1:<port project>`, apa pun
//! URL yang tercatat, jadi Replay tidak bisa diarahkan ke host lain. Request
//! diberi header `X-Kova-Replay: 1`; Inspector menandai hasilnya sebagai replay.

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::Dumps;
use crate::commands::util::lock;

/// Header yang tidak disalin: dihitung ulang oleh klien, atau milik koneksi.
const SKIP: [&str; 7] = ["host", "content-length", "connection", "accept-encoding", "transfer-encoding", "cookie", "x-kova-replay"];

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

/// Susun request replay dari `request` batch. `Err` = tidak bisa di-replay
/// (job, body tidak tersimpan) dengan alasan untuk UI.
pub fn plan(request: &Value, port: u16) -> Result<Plan, String> {
    let method = request.get("method").and_then(Value::as_str).ok_or("only web requests can be replayed")?.to_uppercase();
    let uri = request.get("uri").and_then(Value::as_str).unwrap_or("/");
    if !uri.starts_with('/') {
        return Err("the recorded path is not a local path".into());
    }
    if let Some(why) = request.get("bodySkipped").and_then(Value::as_str) {
        return Err(format!("the body was not recorded ({why}), so the request can't be sent again as it was"));
    }
    let mut headers: Vec<(String, String)> = request
        .get("headers")
        .and_then(Value::as_object)
        .map(|h| {
            h.iter()
                .filter(|(k, _)| !SKIP.contains(&k.to_ascii_lowercase().as_str()))
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string())))
                .collect()
        })
        .unwrap_or_default();
    if let Some(c) = request.get("cookies").and_then(Value::as_object) {
        let cookie: Vec<String> = c.iter().filter_map(|(k, v)| v.as_str().map(|v| format!("{k}={v}"))).collect();
        if !cookie.is_empty() {
            headers.push(("cookie".into(), cookie.join("; ")));
        }
    }
    headers.push(("x-kova-replay".into(), "1".into()));
    let body = request.get("body").and_then(Value::as_str).map(str::to_string);
    Ok(Plan { method, url: format!("http://127.0.0.1:{port}{uri}"), headers, body })
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Replayed {
    pub status: u16,
}

/// Kirim ulang batch `batch_id`. Hasilnya muncul sebagai baris baru di
/// Requests (ditandai replay) lewat Inspector seperti request lain.
#[tauri::command]
pub async fn inspector_replay(app: AppHandle, project_id: String, batch_id: String) -> Result<Replayed, String> {
    let request = {
        let state = app.state::<Dumps>();
        let map = lock(&state.map);
        map.get(&project_id)
            .and_then(|r| r.batches.iter().find(|b| b.get("id").and_then(Value::as_str) == Some(batch_id.as_str())).cloned())
            .and_then(|b| b.get("request").cloned())
            .ok_or("this request is no longer in Kova; open the page again")?
    };
    let cfg = crate::commands::config::load_config(&app)?;
    let project = cfg.projects.into_iter().find(|p| p.id == project_id).ok_or("project not found")?;
    if project.port == 0 {
        return Err("the project has no port".into());
    }
    let p = plan(&request, project.port)?;
    let method = reqwest::Method::from_bytes(p.method.as_bytes()).map_err(|e| e.to_string())?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.request(method, &p.url);
    for (k, v) in &p.headers {
        req = req.header(k.as_str(), v.as_str());
    }
    if let Some(b) = p.body {
        req = req.body(b);
    }
    match req.send().await {
        Ok(res) => Ok(Replayed { status: res.status().as_u16() }),
        Err(e) if e.is_connect() => Err(format!(
            "stopped: Nothing answers on localhost:{}: {} is stopped. Nothing was sent.",
            project.port, project.name
        )),
        Err(e) if e.is_timeout() => Err("The replay took longer than 60 seconds and was stopped.".into()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_to_the_project_port_with_cookies_and_body() {
        let r = serde_json::json!({
            "method": "post", "uri": "/invoices/42/send", "url": "http://evil.example/x",
            "headers": {"accept": "text/html", "content-type": "application/x-www-form-urlencoded", "host": "localhost:8801", "content-length": "20"},
            "cookies": {"acme_shop_session": "abc", "XSRF-TOKEN": "t"},
            "body": "_token=t&note=Second+reminder"
        });
        let p = plan(&r, 8801).unwrap();
        assert_eq!(p.method, "POST");
        assert_eq!(p.url, "http://127.0.0.1:8801/invoices/42/send", "selalu ke port project, bukan URL tercatat");
        assert!(p.headers.iter().all(|(k, _)| k != "host" && k != "content-length"));
        assert!(p.headers.contains(&("cookie".into(), "XSRF-TOKEN=t; acme_shop_session=abc".into())) || p.headers.contains(&("cookie".into(), "acme_shop_session=abc; XSRF-TOKEN=t".into())));
        assert!(p.headers.contains(&("x-kova-replay".into(), "1".into())));
        assert_eq!(p.body.as_deref(), Some("_token=t&note=Second+reminder"));
    }

    #[test]
    fn refuses_what_it_cannot_replay() {
        assert!(plan(&serde_json::json!({"job": "SendInvoice"}), 8801).is_err());
        assert!(plan(&serde_json::json!({"method": "GET", "uri": "http://other/x"}), 8801).is_err());
        let e = plan(&serde_json::json!({"method": "POST", "uri": "/upload", "bodySkipped": "file upload"}), 8801).unwrap_err();
        assert!(e.contains("file upload"));
    }
}
