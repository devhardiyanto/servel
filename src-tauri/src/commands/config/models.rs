use serde::{Deserialize, Serialize};

/// Preset pilihan service ber-nama. User bisa punya beberapa profil (mis. per
/// proyek) dan menukar set service aktif dengan meng-`apply` salah satunya.
/// `id` di-generate frontend (`crypto.randomUUID`); migrasi memakai id "default".
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub service_ids: Vec<String>,
}

/// Kelompok project di layar Projects. Urutan kelompok = urutan di `groups`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    /// Grup hasil import: file `.code-workspace` asalnya. Setting di file itu dipakai
    /// Kova Editor; Kova tidak pernah menulisnya.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Folder di file itu yang bukan project: hanya dibuka di Kova Editor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editor_folders: Vec<String>,
}

/// Folder project yang dikelola Kova. Versi PHP/Node di project di-resolve
/// oleh mise dengan cwd = `path`. `id` di-generate frontend.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Folder project. Kosong hanya pada entri hasil migrasi site lama
    /// (domain `.test`) yang foldernya belum dipilih.
    #[serde(default)]
    pub path: String,
    /// Profil service yang diterapkan saat project ini dipilih.
    /// `None` = selection tidak diubah.
    #[serde(default)]
    pub profile_id: Option<String>,
    /// Jenis hasil deteksi (`laravel`, `vite`, ...). Hanya label tampilan.
    #[serde(default)]
    pub kind: String,
    /// Perintah dev server; `{port}` diganti port project saat dijalankan.
    /// Kosong = project hanya dipakai untuk versi/profil.
    #[serde(default)]
    pub command: String,
    /// Port tetap di `localhost`. 0 = belum ditetapkan.
    #[serde(default)]
    pub port: u16,
    /// Jalankan dev server otomatis saat Kova dibuka.
    #[serde(default)]
    pub auto_start: bool,
    /// Environment tambahan untuk dev server, dipasang di atas environment dari
    /// mise. `PORT` dikelola Kova dan tidak boleh diisi.
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
    /// Environment lain selain Default: tiap entri hanya menyimpan nilai yang
    /// BERBEDA dari `env` atau yang tidak ada di sana. Kova versi lama
    /// mengabaikan field ini.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub envs: Vec<ProjectEnv>,
    /// Nama environment yang dipakai saat start. `None` = Default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_env: Option<String>,
    /// Saat dev server dijalankan, nyalakan juga service di profil project.
    /// Tanpa `profile_id` tidak berpengaruh.
    #[serde(default)]
    pub start_services: bool,
    /// Kelompok di layar Projects. `None` (atau id yang sudah dihapus) =
    /// Ungrouped. Urutan project = urutan di `projects`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    /// `.code-workspace` satu folder yang setting-nya dipakai untuk project ini (W9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_file: Option<String>,
    /// Windows, folder `\\wsl.localhost\<distro>\…`: jalankan command di
    /// dalam distro itu (lihat `wsl.rs`), bukan dengan tool Windows.
    #[serde(default)]
    pub wsl: bool,
    /// Cara menjalankan project: `command` (default), `dockerfile`, `compose`.
    #[serde(default, skip_serializing_if = "RunMode::is_command")]
    pub run_mode: RunMode,
    /// Setelan mode container (Dockerfile / compose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<ContainerSpec>,
    /// Proses tambahan yang berjalan bersama dev server (queue worker,
    /// scheduler, Vite). Hanya untuk mode `command`. Kova versi lama
    /// mengabaikan field ini.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<ProjectProcess>,
    /// Dumps (Experimental) untuk project PHP ini. `None` = menyala (bawaan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dumps: Option<bool>,
    /// Dump juga tetap tampil di halaman/terminal selain di tab Dumps
    /// (lewat provider Inspector, jadi hanya Laravel). Bawaan mati.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dumps_echo: bool,
    /// Dev server PHP lebih cepat (OPcache, realpath cache, worker). `None` = menyala.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_php: Option<bool>,
    /// Mail per project: env `MAIL_*` ke Mailpit saat Mailpit jalan. `None` = menyala.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail: Option<bool>,
    /// Debug (Xdebug) untuk dev server dan proses pendamping project PHP ini.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub debug: bool,
    /// Profile request (N-E): muat xhprof dan prepend Kova untuk dev server
    /// project PHP ini. Merekam hanya request yang diminta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub profiler: bool,
    /// Restart after a crash: dev server yang mati sendiri setelah sempat
    /// menjawab dinyalakan lagi (lihat `heal.rs`). `None` = menyala.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_on_crash: Option<bool>,
    /// Health check jalan sendiri saat lockfile berubah (git pull, pindah
    /// branch). `None` = menyala.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_on_lock_change: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectProcess {
    /// Nama pendek, unik per project (`queue`, `vite`). Dipakai sebagai
    /// prefiks baris log `[queue]`.
    pub name: String,
    pub command: String,
    /// Jalankan lagi bila berhenti sendiri.
    #[serde(default = "default_true")]
    pub auto_restart: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum RunMode {
    #[default]
    Command,
    Dockerfile,
    Compose,
}

impl RunMode {
    pub fn is_command(&self) -> bool {
        *self == RunMode::Command
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ContainerSpec {
    /// Dockerfile relatif terhadap folder project. Kosong = `Dockerfile`.
    #[serde(default)]
    pub dockerfile: String,
    /// Port yang didengar app di dalam container. 0 = sama dengan port project.
    #[serde(default)]
    pub container_port: u16,
    /// Docker: gabung ke network service Kova (`servel_default`).
    #[serde(default = "crate::commands::config::default_true")]
    pub join_services: bool,
    /// File compose relatif terhadap folder project. Kosong = `compose.yaml`.
    #[serde(default)]
    pub compose_file: String,
    /// Service compose yang tidak dijalankan karena Kova sudah punya.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip_compose_services: Vec<String>,
    /// Service compose yang menjawab di port project (canvas K6). Kosong =
    /// tidak dipilih; Kova tidak menambah pemetaan port.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub compose_service: String,
}

/// Satu environment project selain Default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEnv {
    pub name: String,
    #[serde(default)]
    pub vars: std::collections::BTreeMap<String, String>,
}

impl Project {
    /// Environment aktif yang benar-benar ada. Nama yang sudah dihapus
    /// dianggap Default, supaya start tidak gagal karena config usang.
    pub fn active_env_entry(&self) -> Option<&ProjectEnv> {
        let name = self.active_env.as_deref()?;
        self.envs.iter().find(|e| e.name == name)
    }

    /// ENV yang dipasang saat start: Default, lalu override environment aktif.
    pub fn effective_env(&self) -> std::collections::BTreeMap<String, String> {
        let mut out = self.env.clone();
        if let Some(e) = self.active_env_entry() {
            for (k, v) in &e.vars {
                out.insert(k.clone(), v.clone());
            }
        }
        out
    }
}

/// Target proxy site lama. Hanya dibaca saat migrasi ke v7.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SiteTarget {
    Port { value: u16 },
}

/// Site lama (domain `.test` lewat hosts + proxy). Fitur itu sudah dihapus;
/// struct ini hanya dibaca untuk memindahkan isinya ke `projects` dan tidak
/// pernah ditulis lagi.
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LegacySite {
    pub id: String,
    #[serde(default)]
    pub domain: String,
    #[serde(default)]
    pub target: Option<SiteTarget>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ConfigState {
    #[serde(default)]
    pub version: u32,
    /// Proyeksi `service_ids` profil aktif. Tray dan CLI `kova up` membaca field ini,
    /// selalu di-sinkronkan dari profil aktif saat write (lihat `config_write`).
    #[serde(default)]
    pub selected_service_ids: Vec<String>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub active_profile_id: Option<String>,
    /// Site lama. Hanya dibaca; migrasi v7 memindahkannya ke `projects`.
    #[serde(default, skip_serializing)]
    pub sites: Vec<LegacySite>,
    #[serde(default)]
    pub last_php_version: Option<String>,
    #[serde(default)]
    pub last_node_version: Option<String>,
    #[serde(default)]
    pub watched_path: Option<String>,
    #[serde(default)]
    pub auto_start: bool,
    /// Start projects that have `auto_start` when Kova opens. Off = none of them.
    #[serde(default = "default_true")]
    pub auto_start_projects: bool,
    #[serde(default = "default_true")]
    pub remember_session: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    /// Notifikasi Windows/desktop saat project, proses, atau service berhenti
    /// sendiri dan jendela Kova tidak sedang dilihat.
    #[serde(default = "default_true")]
    pub notifications: bool,
    /// Skala antarmuka: zoom webview, 0.9 / 1.0 / 1.1.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f64,
    /// Engine container: `auto` | `docker` | `wslc`. Lihat `crate::runtime::resolve`.
    /// Config lama tanpa field ini → `auto` (migrasi v4→v5).
    #[serde(default = "default_runtime")]
    pub container_runtime: String,
    /// Tidak dibaca lagi (mise satu-satunya pengelola versi); disimpan untuk
    /// kompatibilitas file config.
    #[serde(default = "default_runtime")]
    pub version_provider: String,
    #[serde(default)]
    pub projects: Vec<Project>,
    /// Kelompok project, dalam urutan tampil. Config lama tanpa field ini =
    /// tidak ada kelompok.
    #[serde(default)]
    pub groups: Vec<ProjectGroup>,
    /// Konteks versi di Dashboard. `None` = Global.
    #[serde(default)]
    pub active_project_id: Option<String>,
    /// Quit Kova juga menghentikan service container.
    #[serde(default = "default_true")]
    pub stop_services_on_quit: bool,
    /// Onboarding sudah dilewati sekali; Kova langsung membuka Projects.
    #[serde(default)]
    pub onboarded: bool,
    /// Port di PC per service (Services › Change port). Hanya port pertama
    /// service; port di dalam container tidak berubah.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub service_ports: std::collections::BTreeMap<String, u16>,
    /// Services › Add service. Dirapikan saat dimuat (`sanitize_custom`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_services: Vec<crate::commands::services::ServiceDef>,
    /// Service yang TIDAK dinyalakan lagi otomatis saat berhenti sendiri.
    /// Bawaan kosong = semua service memakai Restart after a crash.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub service_no_restart: Vec<String>,
}

pub fn default_true() -> bool {
    true
}

fn default_ui_scale() -> f64 {
    1.0
}

pub(super) fn default_runtime() -> String {
    "auto".to_string()
}
