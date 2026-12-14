use super::*;

/// Folder UNC (`\\wsl.localhost\…`, `\\server\share`). `cmd` tidak bisa
/// memakainya sebagai folder kerja dan pindah ke C:\Windows.
pub(crate) fn is_unc(path: &str) -> bool {
    path.starts_with(r"\\")
}

/// Di folder UNC, `pushd` memetakan drive sementara lalu masuk ke folder itu;
/// `cd` mencetak folder barunya (dibaca Kova untuk melepas drive setelah
/// proses selesai). Gagal `pushd` = keluar dengan 1, command tidak dijalankan.
/// `&&`/`||` mengikat lebih kuat dari `&`, jadi `&` di command pengguna aman.
pub(super) fn unc_wrap(path: &str, line: &str) -> String {
    format!("pushd \"{}\" || exit /b 1 & cd & {}", path, line)
}

/// Drive dari baris `cd` pertama, mis. `Z:\home\dev\app` → `Z:`.
pub(super) fn mapped_drive(line: &str) -> Option<String> {
    let b = line.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then(|| line[..2].to_uppercase())
}

pub(crate) fn shell_command(line: &str) -> tokio::process::Command {
    #[cfg(target_os = "windows")]
    {
        // `/S /C "<line>"`: cmd membuang tanda kutip terluar dan menjalankan
        // sisanya apa adanya, jadi kutip di dalam perintah pengguna aman.
        let mut cmd = silent_command("cmd");
        cmd.raw_arg(format!("/S /C \"{}\"", line));
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut cmd = silent_command("sh");
        cmd.args(["-c", line]);
        // Group sendiri supaya Stop bisa mematikan seluruh pohon proses.
        cmd.process_group(0);
        cmd
    }
}

pub(crate) async fn kill_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let _ = silent_command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status()
            .await;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let group = format!("-{}", pid);
        let _ = silent_command("kill").args(["-TERM", "--", &group]).status().await;
        // Beri waktu berhenti baik-baik, lalu paksa bila masih hidup.
        tokio::time::sleep(Duration::from_secs(3)).await;
        let _ = silent_command("kill").args(["-KILL", "--", &group]).status().await;
    }
}

/// Windows: dev server dimasukkan ke job object dengan
/// `KILL_ON_JOB_CLOSE`. Handle job hanya dipegang Kova, jadi saat Kova
/// berakhir dengan cara apa pun (termasuk crash atau dimatikan dari Task
/// Manager), Windows menutup handle itu dan mematikan seluruh pohon proses.
/// Proses anak yang dibuat sebelum penugasan selesai (beberapa milidetik
/// pertama) bisa lolos; catatan di disk menjadi cadangannya.
#[cfg(target_os = "windows")]
pub(crate) mod job {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

    static JOB: OnceLock<usize> = OnceLock::new();

    fn job() -> Option<HANDLE> {
        let h = *JOB.get_or_init(|| unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return 0;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(h);
                return 0;
            }
            h as usize
        });
        (h != 0).then_some(h as HANDLE)
    }

    pub fn assign(pid: u32) -> Result<(), String> {
        let job = job().ok_or("could not create the job object")?;
        unsafe {
            let proc = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc.is_null() {
                return Err(format!("could not open process {}", pid));
            }
            let ok = AssignProcessToJobObject(job, proc);
            CloseHandle(proc);
            if ok == 0 {
                return Err("could not add the process to the job object".to_string());
            }
        }
        Ok(())
    }
}

/// Waktu mulai proses menurut OS, sebagai teks pembanding. `None` bila proses
/// tidak ada. Unix: `ps -o lstart=`; Windows: tidak dipakai (job object).
pub(crate) async fn process_started(pid: u32) -> Option<String> {
    #[cfg(not(target_os = "windows"))]
    {
        let out = silent_command("ps")
            .args(["-o", "lstart=", "-p", &pid.to_string()])
            .stdout(Stdio::piped())
            .output()
            .await
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !s.is_empty()).then_some(s)
    }
    #[cfg(target_os = "windows")]
    {
        let out = silent_command("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("(Get-Process -Id {} -ErrorAction Stop).StartTime.ToFileTimeUtc()", pid),
            ])
            .stdout(Stdio::piped())
            .output()
            .await
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !s.is_empty()).then_some(s)
    }
}

pub(super) fn persist_records(procs: &SiteProcs) {
    let Some(path) = procs.records_path.lock_or_recover().clone() else { return };
    let records = procs.records.lock_or_recover().clone();
    if records.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&records) {
        let _ = std::fs::write(&path, json);
    }
}

pub(super) fn record_remove(procs: &SiteProcs, id: &str) {
    let removed = procs.records.lock_or_recover().remove(id).is_some();
    if removed {
        persist_records(procs);
    }
}

/// Catat proses lain milik project (mis. queue worker) supaya ikut
/// dibersihkan bila Kova mati paksa. `key` unik per proses.
pub(crate) async fn track_pid<R: Runtime>(app: &AppHandle<R>, key: &str, pid: u32) {
    if let Some(started) = process_started(pid).await {
        let procs = app.state::<SiteProcs>();
        procs.records.lock_or_recover().insert(key.to_string(), Record { pid, started });
        persist_records(&procs);
    }
}

pub(crate) fn untrack_pid<R: Runtime>(app: &AppHandle<R>, key: &str) {
    record_remove(&app.state::<SiteProcs>(), key);
}

/// Aktifkan penyimpanan catatan di `path` (dipanggil sekali saat Kova start).
pub fn init_records<R: Runtime>(app: &AppHandle<R>, path: std::path::PathBuf) {
    *app.state::<SiteProcs>().records_path.lock_or_recover() = Some(path);
}

/// Matikan dev server sisa sesi sebelumnya yang tidak berhenti bersih
/// (Kova crash atau dimatikan paksa). PID hanya dimatikan bila waktu mulai
/// prosesnya sama dengan catatan, jadi proses lain yang kebetulan mendapat
/// PID yang sama tidak tersentuh. Mengembalikan jumlah proses yang dimatikan.
pub async fn cleanup_leftovers<R: Runtime>(app: &AppHandle<R>) -> usize {
    let procs = app.state::<SiteProcs>();
    let Some(path) = procs.records_path.lock_or_recover().clone() else { return 0 };
    let Ok(raw) = std::fs::read_to_string(&path) else { return 0 };
    let _ = std::fs::remove_file(&path);
    let records: HashMap<String, Record> = serde_json::from_str(&raw).unwrap_or_default();
    let mut killed = 0;
    for (id, rec) in records {
        if process_started(rec.pid).await.as_deref() == Some(rec.started.as_str()) {
            kill_tree(rec.pid).await;
            killed += 1;
            emit_log(app, "KOVA", &format!("stopping a dev server left from the previous session (project {}, pid {})", id, rec.pid), Some("warn"));
        }
    }
    killed
}

/// Lepas drive sementara dari `pushd`. Proses yang dihentikan paksa tidak
/// sempat menjalankan `popd`, jadi Kova melepasnya sendiri. Baris `cd` bisa
/// baru terbaca sesaat setelah proses selesai, jadi tunggu sebentar.
pub(super) async fn release_drive(slot: &std::sync::Arc<Mutex<Option<String>>>) {
    let mut d = slot.lock_or_recover().take();
    if d.is_none() {
        tokio::time::sleep(Duration::from_millis(300)).await;
        d = slot.lock_or_recover().take();
    }
    if let Some(d) = d {
        let _ = silent_command("net").args(["use", &d, "/delete", "/y"]).output().await;
    }
}
