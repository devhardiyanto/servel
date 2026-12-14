use super::Duration;

// ---------------------------------------------------------------------------
// Satu instance: Kova yang dibuka kedua kali menyerahkan diri ke yang pertama
// ---------------------------------------------------------------------------

/// Folder data aplikasi tanpa `AppHandle` (dipakai sebelum Tauri dibangun).
/// Sama dengan `app_data_dir()` untuk identifier ini.
fn data_dir_early() -> Option<std::path::PathBuf> {
    const ID: &str = "com.devhardiyanto.servel";
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/Application Support"));
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")));
    base.map(|b| b.join(ID))
}

/// Kirim satu permintaan ke Kova di `port`; `true` hanya bila ia menjawab
/// `ok`. Token yang cocok membuktikan penjawabnya memang Kova, bukan program
/// lain yang kebetulan memakai port dari `control.json` lama.
pub fn ask_instance(port: u16, token: &str, request: &str) -> bool {
    use std::io::{BufRead, Write};
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(700)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    if stream.write_all(format!("{} {}\n", token, request).as_bytes()).is_err() {
        return false;
    }
    let mut line = String::new();
    if std::io::BufReader::new(stream).read_line(&mut line).is_err() {
        return false;
    }
    serde_json::from_str::<serde_json::Value>(&line).map(|v| v["ok"] == true).unwrap_or(false)
}

/// Dipanggil paling awal saat start. `true` = Kova lain sudah berjalan dan
/// sudah diminta menampilkan jendelanya; proses ini harus keluar. `hidden`
/// (start saat login) hanya memeriksa, tanpa memunculkan jendela.
pub fn hand_off_to_running_instance(hidden: bool) -> bool {
    let Some(file) = data_dir_early().map(|d| d.join("control.json")) else { return false };
    let Ok(text) = std::fs::read_to_string(file) else { return false };
    let Ok(info) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    let (Some(port), Some(token)) = (info["port"].as_u64(), info["token"].as_str()) else { return false };
    let Ok(port) = u16::try_from(port) else { return false };
    ask_instance(port, token, if hidden { "status" } else { "show" })
}

/// Proses yang dijalankan OS untuk link `kova://`: teruskan ke Kova yang
/// sedang berjalan. `true` = sudah diterima; proses ini harus keluar.
pub fn forward_url(url: &str) -> bool {
    let Some(file) = data_dir_early().map(|d| d.join("control.json")) else { return false };
    let Ok(text) = std::fs::read_to_string(file) else { return false };
    let Ok(info) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    let (Some(port), Some(token)) = (info["port"].as_u64(), info["token"].as_str()) else { return false };
    let Ok(port) = u16::try_from(port) else { return false };
    // Satu baris: buang baris baru supaya tidak bisa menyisipkan perintah kedua.
    let url: String = url.chars().filter(|c| *c != '\n' && *c != '\r').collect();
    ask_instance(port, token, &format!("open-url {}", url))
}

/// Hapus `control.json` sebelum restart setelah update: proses baru dimulai
/// saat proses ini masih hidup sebentar, dan tidak boleh mengira Kova sudah berjalan.
pub fn forget() {
    if let Some(dir) = data_dir_early() {
        let _ = std::fs::remove_file(dir.join("control.json"));
    }
}
