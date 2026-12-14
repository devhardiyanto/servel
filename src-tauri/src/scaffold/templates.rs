use super::*;

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Template {
    Laravel,
    Vue,
    Nuxt,
    Go,
    Python,
}

impl Template {
    /// Tool mise yang dipakai template ini.
    pub fn tool(self) -> &'static str {
        match self {
            Template::Laravel => "php",
            Template::Vue | Template::Nuxt => "node",
            Template::Go => "go",
            Template::Python => "python",
        }
    }
    /// Template Node: nama folder menjadi nama package npm (huruf kecil).
    fn npm_name(self) -> bool {
        matches!(self, Template::Vue | Template::Nuxt)
    }
}

/// Starter kit Laravel resmi (canvas NA1). `None` = Laravel polos.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum StarterKit {
    #[default]
    None,
    React,
    Vue,
    Livewire,
}

impl StarterKit {
    /// Paket Packagist repo starter kit resmi Laravel.
    fn package(self) -> &'static str {
        match self {
            StarterKit::None => "laravel/laravel",
            StarterKit::React => "laravel/react-starter-kit",
            StarterKit::Vue => "laravel/vue-starter-kit",
            StarterKit::Livewire => "laravel/livewire-starter-kit",
        }
    }
}

/// Satu langkah pembuatan project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Jalankan program dengan argumen. `in_project` = di folder project
    /// (bila tidak, di folder induk).
    Run { program: String, args: Vec<String>, in_project: bool },
    /// Buat folder project.
    Mkdir,
    /// Tulis file di dalam folder project (hanya file awal template Kova).
    Write { file: &'static str, content: &'static str },
}

impl Step {
    pub(super) fn run(program: &str, args: &[&str], in_project: bool) -> Step {
        Step::Run { program: program.into(), args: args.iter().map(|s| s.to_string()).collect(), in_project }
    }
    /// Teks yang ditampilkan dan disebut saat gagal.
    pub fn label(&self) -> String {
        match self {
            Step::Run { program, args, .. } => {
                let mut s = program.clone();
                for a in args {
                    s.push(' ');
                    s.push_str(a);
                }
                s
            }
            Step::Mkdir => "create the folder".into(),
            Step::Write { file, .. } => format!("write {}", file),
        }
    }
}

pub(super) const GO_MAIN: &str = r#"package main

import (
	"fmt"
	"log"
	"net/http"
	"os"
)

func main() {
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	http.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprintln(w, "Hello from Go")
	})
	log.Printf("listening on :%s", port)
	log.Fatal(http.ListenAndServe("127.0.0.1:"+port, nil))
}
"#;

pub(super) const PY_MAIN: &str = r#"import os
from http.server import BaseHTTPRequestHandler, HTTPServer


class Hello(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"Hello from Python\n"
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8000"))
    print(f"listening on port {port}", flush=True)
    HTTPServer(("127.0.0.1", port), Hello).serve_forever()
"#;

/// Nama yang ditolak Windows sebagai nama file.
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Nama folder project baru. Dipakai juga sebagai argumen perintah, jadi
/// hanya huruf, angka, `.`, `_`, `-`, diawali huruf atau angka.
pub fn validate_name(name: &str, template: Template) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a folder name.".into());
    }
    if name.len() > 64 {
        return Err("Use up to 64 characters.".into());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        || !name.starts_with(|c: char| c.is_ascii_alphanumeric())
        || name.ends_with('.')
    {
        return Err("Use letters, numbers, dots, - and _, starting with a letter or number.".into());
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(format!("{} is a reserved name on Windows.", name));
    }
    if template.npm_name() && name.chars().any(|c| c.is_ascii_uppercase()) {
        return Err("Use lowercase letters: the folder name becomes the npm package name.".into());
    }
    Ok(())
}

/// Nama modul Go dari nama folder.
fn go_module(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// Langkah per template. `uv` = uv tersedia (Python). `version` = versi mise
/// yang dipilih (ditulis ke mise.toml project di langkah terakhir).
pub fn plan(template: Template, kit: StarterKit, name: &str, version: Option<&str>, uv: bool) -> Vec<Step> {
    let mut steps = match template {
        Template::Laravel => {
            let mut s = vec![Step::run(
                "composer",
                &["create-project", kit.package(), name, "--no-interaction", "--prefer-dist"],
                false,
            )];
            // Starter kit membawa halaman Inertia/Livewire yang dibundel Vite:
            // tanpa build pertama, halaman awal error sampai `npm run dev`.
            if kit != StarterKit::None {
                s.push(Step::run("npm", &["install"], true));
                s.push(Step::run("npm", &["run", "build"], true));
            }
            s
        }
        Template::Vue => vec![
            Step::run("npm", &["create", "--yes", "vite@latest", name, "--", "--template", "vue-ts", "--no-interactive"], false),
            Step::run("npm", &["install"], true),
        ],
        Template::Nuxt => vec![Step::run(
            "npx",
            &["--yes", "nuxi@latest", "init", name, "--packageManager", "npm", "--gitInit", "false"],
            false,
        )],
        Template::Go => vec![
            Step::Mkdir,
            Step::Run { program: "go".into(), args: vec!["mod".into(), "init".into(), go_module(name)], in_project: true },
            Step::Write { file: "main.go", content: GO_MAIN },
        ],
        Template::Python if uv => vec![
            Step::run("uv", &["init", name, "--app", "--no-workspace"], false),
            Step::Write { file: "main.py", content: PY_MAIN },
        ],
        Template::Python => vec![
            Step::Mkdir,
            Step::run(if cfg!(windows) { "python" } else { "python3" }, &["-m", "venv", ".venv"], true),
            Step::Write { file: "main.py", content: PY_MAIN },
        ],
    };
    if let Some(v) = version {
        steps.push(Step::Run { program: "mise".into(), args: vec!["use".into(), format!("{}@{}", template.tool(), v)], in_project: true });
    }
    steps
}

/// Cari program di PATH. Windows: ikut PATHEXT, supaya `npm.cmd` dan
/// `composer.bat` ketemu (Rust tidak menambahkan ekstensi selain .exe).
pub fn resolve(program: &str, path_var: Option<&str>) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    let path = path_var.map(str::to_string).or_else(|| std::env::var("PATH").ok())?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let p = dir.join(format!("{}{}", program, ext));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub(super) fn missing_hint(program: &str) -> String {
    let how = match program {
        "composer" => "Install Composer (getcomposer.org) and make sure it is on PATH, then restart Kova.",
        "npm" | "npx" => "Install Node with Runtimes, or pick a Node version above.",
        "go" => "Install Go with Runtimes, or pick a Go version above.",
        "python" | "python3" => "Install Python with Runtimes, or pick a Python version above.",
        "mise" => "Install mise from Runtimes.",
        _ => "Install it or add it to PATH, then restart Kova.",
    };
    format!("{} was not found. {}", program, how)
}
