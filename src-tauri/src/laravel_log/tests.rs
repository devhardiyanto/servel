use super::*;

    const SAMPLE: &str = r#"[2026-12-04 11:18:03] local.ERROR: SQLSTATE[42S22]: Column not found: 1054 Unknown column 'invoices.paid' {"userId":3,"exception":"[object] (Illuminate\\Database\\QueryException(code: 42S22): SQLSTATE[42S22] at /home/dev/code/acme-shop/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825)
[stacktrace]
#0 /home/dev/code/acme-shop/vendor/laravel/framework/src/Illuminate/Database/Connection.php(779): Illuminate\\Database\\Connection->runQueryCallback()
#1 /home/dev/code/acme-shop/app/Http/Controllers/InvoiceController.php(42): Illuminate\\Database\\Eloquent\\Builder->get()
#2 [internal function]: App\\Http\\Controllers\\InvoiceController->show()
#3 {main}
"}
[2026-12-04T11:20:41.123456+07:00] production.INFO: Invoice 57 viewed
[2026-12-04 11:21:00] local.WARNING: Slow query {"ms":812}
"#;

    #[test]
    fn parses_entries_and_frames() {
        let e = parse(SAMPLE);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].level, "ERROR");
        assert_eq!(e[0].channel, "local");
        assert_eq!(e[0].message, "SQLSTATE[42S22]: Column not found: 1054 Unknown column 'invoices.paid'");
        assert_eq!(e[0].exception.as_deref(), Some("Illuminate\\Database\\QueryException"));
        assert_eq!(e[0].line, Some(825));
        assert_eq!(e[0].frames.len(), 4);
        assert!(e[0].frames[0].vendor);
        assert!(!e[0].frames[1].vendor);
        assert_eq!(e[0].frames[1].line, Some(42));
        assert!(e[0].frames[1].file.ends_with("InvoiceController.php"));
        assert_eq!(e[0].frames[2].file, "");
        assert_eq!(e[0].frames[2].call, "App\\Http\\Controllers\\InvoiceController->show()");
        assert_eq!(e[1].time, "2026-12-04 11:20:41");
        assert_eq!(e[1].level, "INFO");
        assert_eq!(e[2].message, "Slow query");
        assert!(e[0].raw.contains("[stacktrace]"));
    }

    #[test]
    fn finds_the_entry_for_a_link() {
        let e = parse(SAMPLE);
        let f = "/home/dev/code/acme-shop/app/Http/Controllers/InvoiceController.php";
        let note = note_for(&e, f, Some(42)).unwrap();
        assert_eq!(note, "QueryException: SQLSTATE[42S22]: Column not found: 1054 Unknown column 'invoices.paid'");
        assert!(note_for(&e, f, Some(7)).is_none(), "baris lain tidak cocok");
        assert!(note_for(&e, "/home/dev/code/acme-shop/routes/web.php", None).is_none());
    }

    #[test]
    fn lines_before_the_first_header_are_skipped() {
        let e = parse("half a line\n[2026-12-04 10:00:00] local.DEBUG: hi\n");
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].message, "hi");
    }

    #[test]
    fn reads_only_the_tail_of_big_files() {
        let dir = std::env::temp_dir().join(format!("kova-larlog-{}", std::process::id()));
        let logs = dir.join("storage/logs");
        std::fs::create_dir_all(&logs).unwrap();
        let mut s = String::new();
        for i in 0..2000 {
            s.push_str(&format!("[2026-12-04 10:00:00] local.INFO: line {}\n", i));
        }
        std::fs::write(logs.join("laravel.log"), &s).unwrap();
        let (text, size, partial) = read_tail(&logs.join("laravel.log"), 1000).unwrap();
        assert!(partial);
        assert_eq!(size, s.len() as u64);
        assert!(text.starts_with('['), "baris terpotong dibuang");
        assert!(parse(&text).last().unwrap().message.ends_with("1999"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn daily_files_pick_the_newest() {
        let dir = std::env::temp_dir().join(format!("kova-larlog-daily-{}", std::process::id()));
        let logs = dir.join("storage/logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("laravel-2026-12-03.log"), "").unwrap();
        std::fs::write(logs.join("laravel-2026-12-04.log"), "").unwrap();
        let (f, older) = pick_files(&dir);
        assert!(f.unwrap().ends_with("laravel-2026-12-04.log"));
        assert_eq!(older, vec!["laravel-2026-12-03.log".to_string()]);
        assert!(pick_files(&dir.join("nope")).0.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
