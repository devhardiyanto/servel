use super::python::PYTHON;
use super::*;
use std::path::PathBuf;

struct Proj(PathBuf);

impl Proj {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("servel-detect-{}-{}", tag, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        Proj(dir)
    }
    fn file(&self, rel: &str, content: &str) -> &Self {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
        self
    }
    fn detect(&self) -> Detection {
        detect(&self.0)
    }
}

impl Proj {
    fn scripts(&self, windows: bool) -> Vec<(String, String, bool)> {
        script_options(&self.0, windows)
            .into_iter()
            .map(|o| (o.command, o.source, o.note.is_some()))
            .collect()
    }
}

#[test]
fn laravel_offers_artisan_serve_then_composer_and_npm_scripts() {
    let p = Proj::new("scripts-laravel");
    p.file("artisan", "")
        .file(
            "composer.json",
            r#"{"require":{"laravel/framework":"^12.0"},"scripts":{"dev":["Composer\\Config::disableProcessTimeout","npx concurrently \"php artisan serve\" \"php artisan pail --timeout=0\" \"npm run dev\""]}}"#,
        )
        .file("package.json", r#"{"scripts":{"dev":"vite","build":"vite build"}}"#);
    let s = p.scripts(false);
    assert_eq!(s[0].0, "php artisan serve --host=127.0.0.1 --port={port}");
    assert_eq!(s[0].1, "detected");
    assert_eq!((s[1].0.as_str(), s[1].1.as_str(), s[1].2), ("composer run dev", "composer.json", false));
    assert_eq!(s[2].0, "npm run dev");
    assert_eq!(s.len(), 3, "build bukan dev server");
    // Di Windows, pail memberi peringatan.
    assert!(p.scripts(true)[1].2);
}

#[test]
fn laravel_with_artisan_dev_uses_it_outside_windows() {
    let p = Proj::new("artisan-dev");
    p.file("artisan", "")
        .file("composer.json", r#"{"require":{"laravel/framework":"^13.16"}}"#)
        .file("vendor/laravel/framework/src/Illuminate/Foundation/DevCommands.php", "<?php");
    let d = p.detect();
    assert_eq!(d.kind, "laravel");
    if cfg!(windows) {
        assert!(d.command.starts_with("php artisan serve"));
    } else {
        assert_eq!(d.command, "php artisan dev");
    }
    let s = p.scripts(true);
    let dev = s.iter().find(|o| o.0 == "php artisan dev").expect("artisan dev ditawarkan");
    assert!(dev.2, "Windows: catatan pail");
    assert!(!p.scripts(false).iter().find(|o| o.0 == "php artisan dev").unwrap().2);
}

#[test]
fn laravel_without_artisan_dev_keeps_serve() {
    let p = Proj::new("no-artisan-dev");
    p.file("artisan", "").file("composer.json", r#"{"require":{"laravel/framework":"^12.0"}}"#);
    assert!(p.detect().command.starts_with("php artisan serve"));
    assert!(!p.scripts(false).iter().any(|o| o.0 == "php artisan dev"));
}

#[test]
fn composer_script_without_disabled_timeout_gets_a_note() {
    let p = Proj::new("scripts-timeout");
    p.file("composer.json", r#"{"scripts":{"dev":"npx concurrently \"php artisan serve\" \"npm run dev\""}}"#);
    let s = p.scripts(false);
    let dev = s.iter().find(|o| o.0 == "composer run dev").unwrap();
    assert!(dev.2);
}

#[test]
fn node_script_already_in_detection_is_not_repeated() {
    let p = Proj::new("scripts-vite");
    p.file("package.json", r#"{"devDependencies":{"vite":"^5"},"scripts":{"dev":"vite","preview":"vite preview"}}"#);
    let s = p.scripts(false);
    assert_eq!(s[0].0, "npm run dev -- --port {port} --strictPort");
    assert_eq!(s.iter().map(|o| o.0.as_str()).collect::<Vec<_>>(), ["npm run dev -- --port {port} --strictPort", "npm run preview"]);
}

impl Drop for Proj {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn laravel_wins_over_its_own_package_json() {
    let p = Proj::new("laravel");
    p.file("artisan", "#!/usr/bin/env php")
        .file("composer.json", r#"{"require":{"php":"^8.2","laravel/framework":"^11.0"}}"#)
        .file("package.json", r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"^5"}}"#);
    let d = p.detect();
    assert_eq!(d.kind, "laravel");
    assert_eq!(d.command, "php artisan serve --host=127.0.0.1 --port={port}");
    assert_eq!(d.default_port, 8000);
}

#[test]
fn lumen_wordpress_drupal() {
    let p = Proj::new("lumen");
    p.file("composer.json", r#"{"require":{"laravel/lumen-framework":"^10.0"}}"#);
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port} -t public");

    let p = Proj::new("wp");
    p.file("wp-load.php", "<?php");
    assert_eq!(p.detect().kind, "wordpress");
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port}");

    let p = Proj::new("drupal");
    p.file("core/lib/Drupal.php", "<?php");
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port} .ht.router.php");

    let p = Proj::new("drupal-composer");
    p.file("web/core/lib/Drupal.php", "<?php").file("composer.json", "{}");
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port} -t web web/.ht.router.php");
}

#[test]
fn vite_flavors_and_package_managers() {
    let p = Proj::new("vue");
    p.file(
        "package.json",
        r#"{"scripts":{"dev":"vite"},"dependencies":{"vue":"^3"},"devDependencies":{"vite":"^5"}}"#,
    );
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.label.as_str()), ("vite", "Vite · Vue"));
    assert_eq!(d.command, "npm run dev -- --port {port} --strictPort");
    assert_eq!(d.default_port, 5173);

    // pnpm meneruskan argumen tanpa `--`.
    p.file("pnpm-lock.yaml", "");
    assert_eq!(p.detect().command, "pnpm run dev --port {port} --strictPort");

    let p = Proj::new("react");
    p.file(
        "package.json",
        r#"{"scripts":{"dev":"vite"},"dependencies":{"react":"^18"},"devDependencies":{"vite":"^5"}}"#,
    )
    .file("yarn.lock", "");
    let d = p.detect();
    assert_eq!(d.label, "Vite · React");
    assert_eq!(d.command, "yarn run dev --port {port} --strictPort");
}

#[test]
fn next_nuxt_and_plain_node() {
    let p = Proj::new("next");
    p.file("package.json", r#"{"scripts":{"dev":"next dev"},"dependencies":{"next":"14"}}"#);
    assert_eq!(p.detect().command, "npm run dev -- -p {port}");

    let p = Proj::new("nuxt");
    p.file("package.json", r#"{"scripts":{"dev":"nuxt dev"},"devDependencies":{"nuxt":"3"}}"#);
    assert_eq!(p.detect().command, "npm run dev -- --port {port}");

    // Backend biasa: tanpa argumen port, mengandalkan env PORT.
    let p = Proj::new("express");
    p.file("package.json", r#"{"scripts":{"start":"node server.js"},"dependencies":{"express":"4"}}"#);
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("express", "npm run start"));
    assert_eq!(d.default_port, 3000);

    // Tanpa script: pakai `main`.
    let p = Proj::new("main");
    p.file("package.json", r#"{"main":"index.js"}"#);
    assert_eq!(p.detect().command, "node index.js");

    // Tanpa script dan tanpa main: jenis dikenali, perintah dikosongkan.
    let p = Proj::new("bare");
    p.file("package.json", "{}");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("node", ""));
}

#[test]
fn node_backend_frameworks_use_the_dev_script() {
    for (dep, kind, label, port) in NODE_BACKENDS {
        let p = Proj::new(kind);
        p.file("package.json", &format!(r#"{{"scripts":{{"dev":"x"}},"dependencies":{{"{dep}":"1"}}}}"#))
            .file("src/index.ts", "");
        let d = p.detect();
        assert_eq!((d.kind.as_str(), d.label.as_str(), d.default_port), (kind, label, port));
        assert_eq!(d.command, "npm run dev");
        assert_eq!(d.reason, format!("{dep} in package.json dependencies · src/index.ts"));
    }
}

#[test]
fn backend_wins_over_frontend_in_the_same_package_json() {
    let p = Proj::new("react-express");
    p.file(
        "package.json",
        r#"{"scripts":{"dev":"concurrently vite \"node server.js\""},"dependencies":{"react":"^18","express":"^4"},"devDependencies":{"vite":"^5"}}"#,
    )
    .file("server.js", "");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("express", "npm run dev"));
    assert_eq!(d.reason, "express in package.json dependencies · server.js");

    // Hono sebagai devDependency tetap dikenali, dengan bagian yang benar.
    let p = Proj::new("vue-hono");
    p.file("package.json", r#"{"scripts":{"dev":"x"},"dependencies":{"vue":"^3"},"devDependencies":{"hono":"^4","vite":"^5"}}"#);
    let d = p.detect();
    assert_eq!(d.kind, "hono");
    assert_eq!(d.reason, "hono in package.json devDependencies");
}

#[test]
fn react_without_vite_and_adonis_without_script() {
    let p = Proj::new("cra");
    p.file("package.json", r#"{"scripts":{"start":"react-scripts start"},"dependencies":{"react":"^18","react-scripts":"5"}}"#);
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.label.as_str(), d.command.as_str()), ("react", "React", "npm run start"));
    assert_eq!(d.reason, "react in package.json dependencies");

    // Vite + React tetap jenis vite, alasannya menyebut keduanya.
    let p = Proj::new("vite-react-reason");
    p.file("package.json", r#"{"scripts":{"dev":"vite"},"dependencies":{"react":"^18"},"devDependencies":{"vite":"^5"}}"#);
    assert_eq!(p.detect().reason, "react in package.json dependencies · vite in package.json devDependencies");

    let p = Proj::new("adonis-ace");
    p.file("package.json", "{}").file("ace", "");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str(), d.default_port), ("adonis", "node ace serve --watch", 3333));
}

#[test]
fn go_plain_php_and_unknown() {
    let p = Proj::new("go");
    p.file("go.mod", "module x").file("main.go", "package main");
    assert_eq!(p.detect().command, "go run .");
    assert_eq!(p.detect().reason, "go.mod · main.go");
    assert_eq!(p.detect().default_port, 8080);
    p.file(".air.toml", "");
    assert_eq!(p.detect().command, "air");

    let p = Proj::new("php-public");
    p.file("public/index.php", "<?php");
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port} -t public");

    let p = Proj::new("php-root");
    p.file("index.php", "<?php");
    assert_eq!(p.detect().command, "php -S 127.0.0.1:{port}");

    let p = Proj::new("empty");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("unknown", ""));
}

#[test]
fn django_wins_over_its_own_package_json() {
    let p = Proj::new("django");
    p.file("manage.py", "#!/usr/bin/env python")
        .file("requirements.txt", "Django>=5.0\n")
        .file("package.json", r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"^5"}}"#);
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.default_port), ("django", 8000));
    assert_eq!(d.command, format!("{PYTHON} manage.py runserver 127.0.0.1:{{port}}"));
}

#[test]
fn fastapi_and_flask_use_the_app_object_found_in_source() {
    let p = Proj::new("fastapi");
    p.file("requirements.txt", "fastapi[standard]==0.115\n")
        .file("main.py", "from fastapi import FastAPI\n\napp = FastAPI()\n");
    let d = p.detect();
    assert_eq!(d.kind, "fastapi");
    assert_eq!(d.command, format!("{PYTHON} -m uvicorn main:app --reload --host 127.0.0.1 --port {{port}}"));

    // Anotasi tipe, nama variabel lain, dan berkas di dalam paket.
    let p = Proj::new("fastapi-pkg");
    p.file("pyproject.toml", "[project]\ndependencies = [\"fastapi\"]\n")
        .file("app/main.py", "api: FastAPI = FastAPI(title='x')\n");
    assert!(p.detect().command.contains(" -m uvicorn app.main:api "));

    let p = Proj::new("flask");
    p.file("requirements.txt", "flask\n").file("app.py", "app = Flask(__name__)\n");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.default_port), ("flask", 5000));
    assert_eq!(
        d.command,
        format!("{PYTHON} -m flask --app app:app run --debug --host 127.0.0.1 --port {{port}}")
    );
}

#[test]
fn python_framework_without_a_visible_app_object_leaves_the_command_empty() {
    // Application factory: objek dibuat di dalam fungsi (berindentasi).
    let p = Proj::new("flask-factory");
    p.file("requirements.txt", "Flask==3.0\nflask-cors\n")
        .file("app.py", "def create_app():\n    app = Flask(__name__)\n    return app\n");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("flask", ""));

    // `flask-cors` saja bukan Flask.
    let p = Proj::new("not-flask");
    p.file("requirements.txt", "flask-cors\n");
    assert_eq!(p.detect().kind, "python");
}

#[test]
fn python_runner_follows_the_project_environment() {
    let p = Proj::new("uv");
    p.file("uv.lock", "").file("pyproject.toml", "[project]\n").file("main.py", "print(1)\n");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("python", "uv run python main.py"));

    let p = Proj::new("poetry");
    p.file("poetry.lock", "").file("manage.py", "");
    assert_eq!(p.detect().command, "poetry run python manage.py runserver 127.0.0.1:{port}");

    let p = Proj::new("venv");
    let (file, shown) = if cfg!(windows) {
        (".venv/Scripts/python.exe", ".venv\\Scripts\\python")
    } else {
        (".venv/bin/python", ".venv/bin/python")
    };
    p.file(file, "").file("requirements.txt", "requests\n").file("app.py", "print(1)\n");
    assert_eq!(p.detect().command, format!("{shown} app.py"));

    // Hanya berkas dependency, tanpa berkas masuk: dikenali, tanpa perintah.
    let p = Proj::new("py-bare");
    p.file("requirements.txt", "requests\n");
    let d = p.detect();
    assert_eq!((d.kind.as_str(), d.command.as_str()), ("python", ""));
}

#[test]
fn node_and_go_still_win_over_stray_python_files() {
    let p = Proj::new("node-with-py");
    p.file("package.json", r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"^5"}}"#)
        .file("requirements.txt", "flask\n");
    assert_eq!(p.detect().kind, "vite");

    let p = Proj::new("go-with-py");
    p.file("go.mod", "module x").file("main.py", "print(1)\n");
    assert_eq!(p.detect().kind, "go");
}

#[test]
fn evidence_lists_marker_files_in_a_fixed_order() {
    let p = Proj::new("evidence");
    p.file("composer.json", "{}").file("artisan", "").file("package.json", "{}");
    assert_eq!(evidence(&p.0), vec!["artisan", "composer.json", "package.json"]);
    assert!(evidence(&Proj::new("evidence-empty").0).is_empty());
}

#[test]
fn broken_json_does_not_panic() {
    let p = Proj::new("broken");
    p.file("package.json", "{ not json").file("composer.json", "[[");
    // composer.json ada → PHP polos; package.json rusak diabaikan.
    assert_eq!(p.detect().kind, "php");
}

#[test]
fn pick_port_skips_taken_and_busy() {
    let taken: HashSet<u16> = [8000, 8001].into_iter().collect();
    assert_eq!(pick_port(8000, &taken, |p| p != 8002), Some(8003));
    assert_eq!(pick_port(5173, &HashSet::new(), |_| true), Some(5173));
    // Port di bawah 1024 tidak pernah diusulkan.
    assert_eq!(pick_port(80, &HashSet::new(), |_| true), Some(1024));
    assert_eq!(pick_port(65535, &HashSet::new(), |_| false), None);
}

#[test]
fn render_and_name() {
    assert_eq!(render_command("php -S 127.0.0.1:{port} -t public", 8001), "php -S 127.0.0.1:8001 -t public");
    assert_eq!(render_command("npm run dev", 3000), "npm run dev");
    assert_eq!(name_from_path(r"C:\dev\acme\acme-api"), "acme-api");
    assert_eq!(name_from_path("/home/u/app/"), "app");
}
