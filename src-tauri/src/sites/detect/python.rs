use super::{det, Detection, HashSet, Path};

/// Interpreter Python bawaan platform. Dengan mise aktif, keduanya ada.
pub(super) const PYTHON: &str = if cfg!(windows) { "python" } else { "python3" };

/// Awalan untuk menjalankan Python di environment milik project. Tanpa ini
/// `python` yang terpakai adalah interpreter global, yang tidak punya
/// dependency project.
fn python_runner(dir: &Path) -> String {
    if dir.join("uv.lock").is_file() {
        return "uv run python".into();
    }
    if dir.join("poetry.lock").is_file() {
        return "poetry run python".into();
    }
    if dir.join("Pipfile").is_file() {
        return "pipenv run python".into();
    }
    for venv in [".venv", "venv"] {
        let (rel, shown) = if cfg!(windows) {
            (format!("{venv}/Scripts/python.exe"), format!("{venv}\\Scripts\\python"))
        } else {
            (format!("{venv}/bin/python"), format!("{venv}/bin/python"))
        };
        if dir.join(rel).is_file() {
            return shown;
        }
    }
    PYTHON.into()
}

/// Nama paket yang disebut di berkas dependency Python, huruf kecil.
/// Pencocokan per token, jadi `flask-cors` tidak dihitung sebagai `flask`.
fn python_packages(dir: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    for file in ["requirements.txt", "pyproject.toml", "Pipfile", "setup.py", "setup.cfg"] {
        let Ok(text) = std::fs::read_to_string(dir.join(file)) else { continue };
        for token in text
            .to_ascii_lowercase()
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        {
            if !token.is_empty() {
                out.insert(token.to_string());
            }
        }
    }
    out
}

/// Cari `<nama> = <Kelas>(` di berkas masuk yang lazim. Hasil: (modul, nama
/// variabel), mis. `("app.main", "app")` untuk `app/main.py`.
fn python_app(dir: &Path, class: &str) -> Option<(String, String)> {
    let call = format!("{class}(");
    for rel in ["main.py", "app.py", "server.py", "api.py", "wsgi.py", "asgi.py", "app/main.py", "src/main.py"] {
        let Ok(text) = std::fs::read_to_string(dir.join(rel)) else { continue };
        for line in text.lines() {
            let Some((left, right)) = line.split_once('=') else { continue };
            if !right.trim_start().starts_with(&call) {
                continue;
            }
            // `app: FastAPI = FastAPI()` → `app`. Baris berindentasi dilewati:
            // itu variabel lokal di dalam fungsi, bukan objek tingkat modul.
            let var = left.split(':').next().unwrap_or("").trim_end();
            let is_ident = !var.is_empty()
                && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !var.starts_with(|c: char| c.is_ascii_digit());
            if is_ident {
                let module = rel.trim_end_matches(".py").replace('/', ".");
                return Some((module, var.to_string()));
            }
        }
    }
    None
}

/// Django dikenali dari `manage.py`, dan didahulukan dari Node karena project
/// Django sering punya `package.json` untuk aset.
pub(super) fn detect_django(dir: &Path) -> Option<Detection> {
    if !dir.join("manage.py").is_file() {
        return None;
    }
    Some(det(
        "django",
        "Django",
        format!("{} manage.py runserver 127.0.0.1:{{port}}", python_runner(dir)),
        8000,
    ))
}

pub(super) fn detect_python(dir: &Path) -> Option<Detection> {
    const MARKERS: [&str; 7] =
        ["pyproject.toml", "requirements.txt", "Pipfile", "uv.lock", "poetry.lock", "setup.py", "setup.cfg"];
    let has_marker = MARKERS.iter().any(|f| dir.join(f).is_file());
    let entry = ["main.py", "app.py"].into_iter().find(|f| dir.join(f).is_file());
    if !has_marker && entry.is_none() {
        return None;
    }
    let py = python_runner(dir);
    let packages = python_packages(dir);

    // Objek aplikasi di kode sumber lebih kuat daripada daftar dependency:
    // dari situ modul dan nama variabelnya diketahui.
    if let Some((module, var)) = python_app(dir, "FastAPI") {
        return Some(det(
            "fastapi",
            "FastAPI",
            format!("{py} -m uvicorn {module}:{var} --reload --host 127.0.0.1 --port {{port}}"),
            8000,
        ));
    }
    if let Some((module, var)) = python_app(dir, "Flask") {
        return Some(det(
            "flask",
            "Flask",
            format!("{py} -m flask --app {module}:{var} run --debug --host 127.0.0.1 --port {{port}}"),
            5000,
        ));
    }
    // Framework dideklarasikan tetapi objek aplikasinya tidak ditemukan
    // (application factory, struktur paket lain): jenis dikenali, perintah
    // dikosongkan agar pengguna mengisinya, bukan diberi tebakan yang salah.
    if packages.contains("fastapi") {
        return Some(det("fastapi", "FastAPI", "", 8000));
    }
    if packages.contains("flask") {
        return Some(det("flask", "Flask", "", 5000));
    }
    if packages.contains("django") {
        return Some(det("django", "Django", "", 8000));
    }
    // Skrip biasa: port lewat env PORT.
    let cmd = entry.map(|f| format!("{py} {f}")).unwrap_or_default();
    Some(det("python", "Python", cmd, 8000))
}
