//! Deteksi jenis project dari isi folder → usulan perintah dev server.
//!
//! Hasilnya **usulan**: pengguna bisa mengubah perintah dan port per site.
//! `{port}` di perintah diganti port site saat dijalankan; env `PORT` juga
//! selalu di-set, untuk aplikasi yang membaca port dari environment.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

mod scripts;
mod python;

use python::{detect_django, detect_python};
pub use scripts::{script_options, ScriptOption};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// Id jenis: `laravel`, `vite`, `go`, ... `unknown` bila tak dikenali.
    pub kind: String,
    /// Label tampilan, mis. "Vite · Vue". Kosong bila tak dikenali.
    pub label: String,
    /// Perintah usulan; kosong bila tak dikenali.
    pub command: String,
    /// Port awal yang lazim untuk jenis ini.
    pub default_port: u16,
    /// Alasan singkat untuk dialog Add project, mis. "hono in package.json
    /// dependencies · src/index.ts". Kosong = frontend memakai `evidence`.
    pub reason: String,
}

fn det(kind: &str, label: &str, command: impl Into<String>, default_port: u16) -> Detection {
    Detection {
        kind: kind.to_string(),
        label: label.to_string(),
        command: command.into(),
        default_port,
        reason: String::new(),
    }
}

impl Detection {
    fn why(mut self, parts: &[&str]) -> Self {
        self.reason = parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        self
    }
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn has_key(v: &Value, section: &str, key: &str) -> bool {
    v.get(section).and_then(|s| s.get(key)).is_some()
}

/// Dependency ada di `dependencies` atau `devDependencies`.
fn has_dep(pkg: &Value, name: &str) -> bool {
    dep_section(pkg, name).is_some()
}

fn dep_section(pkg: &Value, name: &str) -> Option<&'static str> {
    ["dependencies", "devDependencies"].into_iter().find(|s| has_key(pkg, s, name))
}

/// "hono in package.json dependencies".
fn dep_reason(pkg: &Value, name: &str) -> String {
    dep_section(pkg, name).map(|s| format!("{name} in package.json {s}")).unwrap_or_default()
}

/// Berkas masuk server Node yang lazim, untuk alasan deteksi.
fn node_entry(dir: &Path) -> Option<&'static str> {
    const ENTRIES: [&str; 10] = [
        "src/index.ts", "src/main.ts", "src/server.ts", "src/app.ts", "server.ts", "index.ts",
        "src/index.js", "server.js", "index.js", "app.js",
    ];
    ENTRIES.into_iter().find(|f| dir.join(f).is_file())
}

/// Framework backend Node: (paket, kind, label, port lazim). Didahulukan dari
/// framework frontend, karena project yang memuat keduanya biasanya dijalankan
/// lewat server backend-nya.
const NODE_BACKENDS: [(&str, &str, &str, u16); 5] = [
    ("@nestjs/core", "nest", "NestJS", 3000),
    ("@adonisjs/core", "adonis", "AdonisJS", 3333),
    ("hono", "hono", "Hono", 3000),
    ("fastify", "fastify", "Fastify", 3000),
    ("express", "express", "Express", 3000),
];

fn has_script(pkg: &Value, name: &str) -> bool {
    has_key(pkg, "scripts", name)
}

/// Package manager dari lockfile; default npm.
pub fn package_manager(dir: &Path) -> &'static str {
    if dir.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if dir.join("yarn.lock").is_file() {
        "yarn"
    } else if dir.join("bun.lockb").is_file() || dir.join("bun.lock").is_file() {
        "bun"
    } else {
        "npm"
    }
}

/// `<pm> run <script> [-- ]<args>`. Hanya npm yang butuh `--` untuk meneruskan
/// argumen ke script; pnpm/yarn/bun meneruskannya langsung (dan pnpm justru
/// ikut meneruskan `--` secara harfiah).
pub fn run_script(pm: &str, script: &str, args: &str) -> String {
    let base = format!("{} run {}", pm, script);
    if args.is_empty() {
        base
    } else if pm == "npm" {
        format!("{} -- {}", base, args)
    } else {
        format!("{} {}", base, args)
    }
}

fn detect_php_framework(dir: &Path) -> Option<Detection> {
    let composer = read_json(&dir.join("composer.json"));
    let requires = |name: &str| composer.as_ref().is_some_and(|c| has_key(c, "require", name));

    if requires("laravel/framework") && dir.join("artisan").is_file() {
        // `php artisan dev` (Laravel 13.16+) menjalankan server, queue, pail dan
        // Vite sekaligus; port lewat env SERVER_PORT yang selalu di-set Kova.
        // Di Windows tetap `artisan serve`: pail butuh pcntl yang tidak ada di
        // PHP Windows, dan artisan dev ditawarkan sebagai pilihan dengan catatan.
        if has_artisan_dev(dir) && !cfg!(windows) {
            return Some(
                det("laravel", "Laravel", "php artisan dev", 8000)
                    .why(&["laravel/framework in composer.json", "artisan dev (Laravel 13.16+)"]),
            );
        }
        return Some(
            det("laravel", "Laravel", "php artisan serve --host=127.0.0.1 --port={port}", 8000)
                .why(&["laravel/framework in composer.json", "artisan"]),
        );
    }
    if requires("laravel/lumen-framework") {
        return Some(det("lumen", "Lumen", "php -S 127.0.0.1:{port} -t public", 8000));
    }
    // Drupal: router bawaan ada di docroot (`.ht.router.php`). Project composer
    // menaruh docroot di `web/`.
    if dir.join("core/lib/Drupal.php").is_file() {
        return Some(det("drupal", "Drupal", "php -S 127.0.0.1:{port} .ht.router.php", 8000));
    }
    if dir.join("web/core/lib/Drupal.php").is_file() {
        return Some(det(
            "drupal",
            "Drupal",
            "php -S 127.0.0.1:{port} -t web web/.ht.router.php",
            8000,
        ));
    }
    if dir.join("wp-load.php").is_file() || dir.join("wp-config.php").is_file() {
        return Some(det("wordpress", "WordPress", "php -S 127.0.0.1:{port}", 8000));
    }
    None
}

/// Laravel yang terpasang punya perintah `dev` bawaan (kelas `DevCommands`,
/// Laravel 13.16+). Dicek dari berkas di vendor, tanpa menjalankan PHP.
pub fn has_artisan_dev(dir: &Path) -> bool {
    dir.join("vendor/laravel/framework/src/Illuminate/Foundation/DevCommands.php").is_file()
}

fn detect_node(dir: &Path) -> Option<Detection> {
    let pkg = read_json(&dir.join("package.json"))?;
    let pm = package_manager(dir);
    // Script yang dipakai: `dev` bila ada, kalau tidak `start`.
    let script = if has_script(&pkg, "dev") {
        Some("dev")
    } else if has_script(&pkg, "start") {
        Some("start")
    } else {
        None
    };

    // Port backend lewat env PORT. Tanpa script dev/start perintah dikosongkan,
    // kecuali AdonisJS yang punya `node ace serve`.
    let backend_cmd = |fallback: &str| match script {
        Some(s) => run_script(pm, s, ""),
        None => fallback.to_string(),
    };
    let has_ace = dir.join("ace").is_file();
    for (dep, kind, label, port) in NODE_BACKENDS {
        if has_dep(&pkg, dep) {
            let fallback = if kind == "adonis" && has_ace { "node ace serve --watch" } else { "" };
            let entry = node_entry(dir).unwrap_or("");
            return Some(det(kind, label, backend_cmd(fallback), port).why(&[&dep_reason(&pkg, dep), entry]));
        }
    }
    if has_ace {
        return Some(det("adonis", "AdonisJS", backend_cmd("node ace serve --watch"), 3333).why(&["ace"]));
    }

    if has_dep(&pkg, "next") {
        let cmd = script.map(|s| run_script(pm, s, "-p {port}")).unwrap_or_default();
        return Some(det("next", "Next.js", cmd, 3000).why(&[&dep_reason(&pkg, "next")]));
    }
    if has_dep(&pkg, "nuxt") {
        let cmd = script.map(|s| run_script(pm, s, "--port {port}")).unwrap_or_default();
        return Some(det("nuxt", "Nuxt", cmd, 3000).why(&[&dep_reason(&pkg, "nuxt")]));
    }
    if has_dep(&pkg, "vite") {
        let (flavor, lib) = if has_dep(&pkg, "vue") {
            ("Vite · Vue", "vue")
        } else if has_dep(&pkg, "react") {
            ("Vite · React", "react")
        } else if has_dep(&pkg, "svelte") {
            ("Vite · Svelte", "svelte")
        } else {
            ("Vite", "")
        };
        let cmd = script
            .map(|s| run_script(pm, s, "--port {port} --strictPort"))
            .unwrap_or_default();
        let lib_reason = if lib.is_empty() { String::new() } else { dep_reason(&pkg, lib) };
        return Some(det("vite", flavor, cmd, 5173).why(&[&lib_reason, &dep_reason(&pkg, "vite")]));
    }
    if has_dep(&pkg, "@angular/core") {
        let cmd = script.map(|s| run_script(pm, s, "--port {port}")).unwrap_or_default();
        return Some(det("angular", "Angular", cmd, 4200).why(&[&dep_reason(&pkg, "@angular/core")]));
    }
    // React tanpa Vite (mis. react-scripts) membaca port dari env PORT.
    if has_dep(&pkg, "react") {
        let cmd = script.map(|s| run_script(pm, s, "")).unwrap_or_default();
        return Some(det("react", "React", cmd, 3000).why(&[&dep_reason(&pkg, "react")]));
    }

    // Node lain: port lewat env PORT.
    let cmd = match script {
        Some(s) => run_script(pm, s, ""),
        None => match pkg.get("main").and_then(Value::as_str) {
            Some(main) if !main.trim().is_empty() => format!("node {}", main.trim()),
            _ => String::new(),
        },
    };
    Some(det("node", "Node", cmd, 3000))
}

fn detect_go(dir: &Path) -> Option<Detection> {
    if !dir.join("go.mod").is_file() {
        return None;
    }
    let cmd = if dir.join(".air.toml").is_file() { "air" } else { "go run ." };
    let entry = ["main.go", "cmd/server/main.go"].into_iter().find(|f| dir.join(f).is_file()).unwrap_or("");
    Some(det("go", "Go", cmd, 8080).why(&["go.mod", entry]))
}

fn detect_plain_php(dir: &Path) -> Option<Detection> {
    if dir.join("public/index.php").is_file() {
        return Some(det("php", "PHP", "php -S 127.0.0.1:{port} -t public", 8000));
    }
    if dir.join("index.php").is_file() || dir.join("composer.json").is_file() {
        return Some(det("php", "PHP", "php -S 127.0.0.1:{port}", 8000));
    }
    None
}

/// Urutan penting: framework PHP didahulukan karena project Laravel juga
/// punya `package.json` (Vite untuk aset), tetapi yang dibuka adalah PHP-nya.
pub fn detect(dir: &Path) -> Detection {
    detect_php_framework(dir)
        .or_else(|| detect_django(dir))
        .or_else(|| detect_node(dir))
        .or_else(|| detect_go(dir))
        .or_else(|| detect_python(dir))
        .or_else(|| detect_plain_php(dir))
        .unwrap_or_else(|| det("unknown", "", "", 8000))
}

/// Berkas penanda yang ada di folder, untuk ditampilkan sebagai alasan hasil
/// deteksi ("artisan, composer.json"). Urutan tetap; paling banyak empat.
pub fn evidence(dir: &Path) -> Vec<String> {
    const MARKERS: [&str; 20] = [
        "artisan", "manage.py", "composer.json", "package.json", "go.mod", "pyproject.toml",
        "requirements.txt", "Pipfile", "nuxt.config.ts", "nuxt.config.js", "next.config.js",
        "next.config.mjs", "vite.config.ts", "vite.config.js", "angular.json", "wp-config.php",
        "wp-load.php", "index.php", "main.py", "app.py",
    ];
    MARKERS.iter().filter(|f| dir.join(f).is_file()).take(4).map(|f| f.to_string()).collect()
}

/// Port pertama ≥ `start` yang tidak ada di `taken` dan lolos `is_free`.
pub fn pick_port(start: u16, taken: &HashSet<u16>, is_free: impl Fn(u16) -> bool) -> Option<u16> {
    (start.max(1024)..=u16::MAX).find(|p| !taken.contains(p) && is_free(*p))
}

/// Ganti `{port}` di perintah.
pub fn render_command(template: &str, port: u16) -> String {
    template.replace("{port}", &port.to_string())
}

/// Nama tampilan = nama folder terakhir.
pub fn name_from_path(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

#[cfg(test)]
mod tests;
