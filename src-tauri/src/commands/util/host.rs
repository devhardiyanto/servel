#[cfg(not(target_os = "windows"))]
use tokio::process::Command;

/// Perubahan env agar program yang dijalankan Kova melihat lingkungan sistem,
/// bukan lingkungan AppImage. AppRun mengarahkan `LD_LIBRARY_PATH`, `PATH`,
/// `XDG_DATA_DIRS`, variabel GTK/GIO, dan lain-lain ke `$APPDIR` agar Kova
/// memakai library bawaannya; diwariskan ke mise, `configure`, compiler, atau
/// dev server, library itu tidak cocok dengan sistem (mis. `./configure` PHP
/// gagal walau sama persis berhasil dari terminal). Entri di `$APPDIR`
/// dibuang; variabel yang tinggal kosong dihapus. Di luar AppImage: kosong.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn host_env_changes(vars: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let Some(appdir) = vars.iter().find(|(k, _)| k == "APPDIR").map(|(_, v)| v.trim_end_matches('/').to_string()) else {
        return Vec::new();
    };
    if appdir.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, v) in vars {
        // GDK_BACKEND=x11 dan GTK_THEME kosong dipasang hook GTK AppImage untuk
        // WebKit Kova; terminal/editor yang dibuka dari Kova memakai default-nya.
        let gtk_hook = (k == "GDK_BACKEND" && v == "x11") || (k == "GTK_THEME" && v.is_empty());
        if matches!(k.as_str(), "APPDIR" | "APPIMAGE" | "ARGV0" | "OWD") || gtk_hook {
            out.push((k.clone(), None));
        } else if v.contains(&appdir) {
            let kept: Vec<&str> = v.split(':').filter(|p| !p.is_empty() && !p.starts_with(&appdir)).collect();
            out.push((k.clone(), if kept.is_empty() { None } else { Some(kept.join(":")) }));
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn host_env() -> &'static [(String, Option<String>)] {
    static ENV: std::sync::OnceLock<Vec<(String, Option<String>)>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| host_env_changes(&std::env::vars().collect::<Vec<_>>()))
}

/// Terapkan `host_env_changes` ke perintah tokio.
#[cfg(not(target_os = "windows"))]
pub fn apply_host_env(cmd: &mut Command) {
    for (k, v) in host_env() {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
}

/// Terapkan `host_env_changes` ke perintah std (terminal, editor, shell login).
#[cfg(not(target_os = "windows"))]
pub fn apply_host_env_std(cmd: &mut std::process::Command) {
    for (k, v) in host_env() {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
}

/// Windows: tambahkan ke PATH proses ini folder yang muncul di PATH sistem atau
/// user sejak Kova dibuka (mis. `C:\Program Files\WSL` setelah `wsl --update`).
///
/// Proses Windows mewarisi PATH saat dijalankan dan tidak pernah melihat
/// perubahan sesudahnya, jadi tanpa ini `wslc` atau `docker` yang baru dipasang
/// tetap "not installed" sampai Kova ditutup paksa. Urutan PATH lama tidak
/// diubah; folder baru ditambahkan di belakang. Dibaca dari registry paling
/// sering sekali per 5 detik.
#[cfg(target_os = "windows")]
pub fn refresh_windows_path() {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let registry = [
        win_reg::read_path(true).unwrap_or_default(),
        win_reg::read_path(false).unwrap_or_default(),
    ]
    .join(";");
    let current = std::env::var("PATH").unwrap_or_default();
    if let Some(merged) = merge_path(&current, &registry) {
        std::env::set_var("PATH", merged);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn refresh_windows_path() {}

/// `current` ditambah segmen `extra` yang belum ada (Windows: tanpa beda huruf
/// besar/kecil, tanpa `\` di akhir). `None` bila tidak ada yang baru.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(super) fn merge_path(current: &str, extra: &str) -> Option<String> {
    let norm = |s: &str| s.trim().trim_end_matches('\\').to_ascii_lowercase();
    let mut seen: std::collections::HashSet<String> =
        current.split(';').map(norm).filter(|s| !s.is_empty()).collect();
    let added: Vec<&str> = extra
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(norm(s)))
        .collect();
    if added.is_empty() {
        return None;
    }
    let mut out = current.trim_end_matches(';').to_string();
    for a in added {
        if !out.is_empty() {
            out.push(';');
        }
        out.push_str(a);
    }
    Some(out)
}

#[cfg(target_os = "windows")]
mod win_reg {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Nilai `Path` dari registry, dengan `%VAR%` sudah diekspansi
    /// (RegGetValueW mengekspansi REG_EXPAND_SZ bila diminta RRF_RT_REG_SZ).
    pub fn read_path(machine: bool) -> Option<String> {
        let (root, key) = if machine {
            (HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment")
        } else {
            (HKEY_CURRENT_USER, "Environment")
        };
        let key = wide(key);
        let name = wide("Path");
        let mut size: u32 = 0;
        // SAFETY: pointer ke buffer milik fungsi ini; ukuran dalam byte.
        unsafe {
            if RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 {
                return None;
            }
            let mut buf: Vec<u16> = vec![0; (size as usize).div_ceil(2) + 1];
            let mut bytes = (buf.len() * 2) as u32;
            if RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) != 0 {
                return None;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..len]))
        }
    }
}

/// PATH yang sudah di-augment untuk spawn tool eksternal di Linux/macOS.
/// Di-resolve sekali (login-interactive shell → source .bashrc/.zshrc) lalu di-cache.
#[cfg(not(target_os = "windows"))]
static UNIX_PATH: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

#[cfg(not(target_os = "windows"))]
pub fn resolved_path() -> String {
    if let Some(p) = UNIX_PATH.read().ok().and_then(|g| g.clone()) {
        return p;
    }
    let p = build_resolved_path();
    if let Ok(mut g) = UNIX_PATH.write() {
        *g = Some(p.clone());
    }
    p
}

/// Linux/macOS: baca ulang PATH login shell (mis. setelah memasang mise atau
/// Docker sambil Kova terbuka). Menjalankan shell, jadi hanya dipanggil dari
/// pemeriksaan eksplisit (`check_prerequisites`), paling sering sekali per 30 detik.
#[cfg(not(target_os = "windows"))]
pub async fn refresh_unix_path() {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            return;
        }
        *last = Some(Instant::now());
    }
    if let Ok(p) = tokio::task::spawn_blocking(build_resolved_path).await {
        if let Ok(mut g) = UNIX_PATH.write() {
            *g = Some(p);
        }
    }
}

#[cfg(target_os = "windows")]
pub async fn refresh_unix_path() {}

/// Susun PATH: PATH login-shell (bila terbaca) ∪ PATH proses ∪ dir install umum.
/// Dedup jaga urutan; buang segmen kosong.
#[cfg(not(target_os = "windows"))]
fn build_resolved_path() -> String {
    use std::collections::HashSet;

    let mut parts: Vec<String> = Vec::new();

    if let Some(shell_path) = capture_login_shell_path() {
        parts.extend(shell_path.split(':').map(str::to_string));
    }
    if let Ok(current) = std::env::var("PATH") {
        parts.extend(current.split(':').map(str::to_string));
    }

    let home = std::env::var("HOME").unwrap_or_default();
    if !home.is_empty() {
        parts.push(format!("{home}/.local/bin"));
        parts.push(format!("{home}/.fnm"));
        parts.push(format!("{home}/.local/share/fnm"));
        parts.push(format!("{home}/.cargo/bin"));
    }
    parts.push("/usr/local/bin".to_string());
    parts.push("/opt/homebrew/bin".to_string());

    // Direktori di dalam AppImage hanya untuk Kova sendiri.
    let appdir = std::env::var("APPDIR").ok().filter(|d| !d.is_empty());
    let mut seen = HashSet::new();
    parts
        .into_iter()
        .filter(|p| !appdir.as_deref().is_some_and(|d| p.starts_with(d)))
        .filter(|p| !p.is_empty() && seen.insert(p.clone()))
        .collect::<Vec<_>>()
        .join(":")
}

/// Jalankan login-interactive shell user untuk membaca PATH final-nya (setelah
/// .bashrc/.zshrc di-source). Timeout 5s + stdin null supaya tak pernah hang.
/// Return None kalau shell gagal / tak ada / kosong (caller fallback ke dir umum).
#[cfg(not(target_os = "windows"))]
fn capture_login_shell_path() -> Option<String> {
    use std::process::{Command as StdCommand, Stdio as StdStdio};
    use std::sync::mpsc;
    use std::time::Duration;

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        let mut c = StdCommand::new(&shell);
        apply_host_env_std(&mut c);
        let out = c
            .args(["-lic", "printf '%s' \"$PATH\""])
            .stdin(StdStdio::null())
            .stderr(StdStdio::null())
            .output();
        let _ = tx.send(out);
    });

    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(out)) if out.status.success() => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        }
        _ => None,
    }
}
