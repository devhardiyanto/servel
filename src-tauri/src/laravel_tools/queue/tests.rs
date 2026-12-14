use super::*;

#[test]
fn parses_failed_json() {
    let out = r#"[{"id":"0e4a6c1b-1111-2222-3333-444455556666","connection":"redis","queue":"mail","class":"App\\Jobs\\SendInvoiceReminder","failed_at":"2026-12-09 11:02:03","exception":"Symfony\\Component\\Mailer\\Exception\\TransportException: Connection refused [tcp://127.0.0.1:1025]\n#0 vendor/x.php(12)"},
{"id":7,"connection":"database","queue":"default","payload":"{\"displayName\":\"App\\\\Jobs\\\\SyncPayments\"}","failed_at":"2026-12-09 09:40:00"}]"#;
    let j = parse_failed_json(out).unwrap();
    assert_eq!(j.len(), 2);
    assert_eq!(j[0].job, "App\\Jobs\\SendInvoiceReminder");
    assert_eq!(j[0].exception.as_deref(), Some("Symfony\\Component\\Mailer\\Exception\\TransportException: Connection refused [tcp://127.0.0.1:1025]"));
    assert_eq!(j[1].id, "7");
    assert_eq!(j[1].job, "App\\Jobs\\SyncPayments");
    assert_eq!(j[1].exception, None);
    assert_eq!(parse_failed_json("   INFO  No failed jobs found."), None);
}

#[test]
fn parses_failed_text_and_table() {
    let out = "\n  2026-12-09 11:02:03 0e4a6c1b-1111-2222-3333-444455556666 ........ redis@mail App\\Jobs\\SendInvoiceReminder  \n  2026-12-09 09:40:00 12 ..................................... database@default App\\Jobs\\SyncPayments\n";
    let j = parse_failed_text(out);
    assert_eq!(j.len(), 2);
    assert_eq!(j[0].id, "0e4a6c1b-1111-2222-3333-444455556666");
    assert_eq!((j[0].connection.as_str(), j[0].queue.as_str()), ("redis", "mail"));
    assert_eq!(j[0].job, "App\\Jobs\\SendInvoiceReminder");
    assert_eq!(j[1].id, "12");
    let table = "+----+------------+---------+---------------------------+---------------------+\n| ID | Connection | Queue   | Class                     | Failed At           |\n+----+------------+---------+---------------------------+---------------------+\n| 3  | database   | default | App\\Jobs\\SyncPayments | 2026-12-09 09:40:00 |\n+----+------------+---------+---------------------------+---------------------+\n";
    let j = parse_failed_text(table);
    assert_eq!(j.len(), 1);
    assert_eq!(j[0].id, "3");
    assert_eq!(j[0].job, "App\\Jobs\\SyncPayments");
    assert!(parse_failed_text("\n   INFO  No failed jobs found.\n").is_empty());
}

#[test]
fn job_ids_cannot_be_options() {
    assert!(valid_id("0e4a6c1b-1111-2222-3333-444455556666"));
    assert!(valid_id("12"));
    assert!(!valid_id("--force"));
    assert!(!valid_id("all;rm"));
    assert!(!valid_id(""));
}

#[test]
fn queue_connection_sources() {
    assert_eq!(dotenv_value("APP_NAME=acme\nQUEUE_CONNECTION=sync # local\n", "QUEUE_CONNECTION").as_deref(), Some("sync"));
    assert_eq!(dotenv_value("QUEUE_CONNECTION=\"redis\"\n", "QUEUE_CONNECTION").as_deref(), Some("redis"));
    assert_eq!(dotenv_value("APP_NAME=acme\n", "QUEUE_CONNECTION"), None);
    assert_eq!(config_default("'default' => env('QUEUE_CONNECTION', 'database'),").as_deref(), Some("database"));
}

#[test]
fn parses_schedule_list() {
    let out = "\n  0    9 * * *  php artisan invoices:remind-overdue ...... Next Due: 14 hours from now\n  */15 * * * *  php artisan payments:sync --queue=default  Next Due: 3 minutes from now\n  0    2 * * *  Closure at: routes/console.php:12 ............ Next Due: 5 hours from now\n  * * * * * 10s  App\\Jobs\\SyncPayments ........ Has Mutex › Next Due: 1 second from now\n";
    let t = parse_schedule_list(out);
    assert_eq!(t.len(), 4);
    assert_eq!(t[0].expression, "0 9 * * *");
    assert_eq!(t[0].command, "php artisan invoices:remind-overdue");
    assert_eq!(t[0].name.as_deref(), Some("invoices:remind-overdue"));
    assert_eq!(t[0].next_due.as_deref(), Some("14 hours from now"));
    assert_eq!(t[1].name.as_deref(), Some("payments:sync --queue=default"));
    assert_eq!(t[2].command, "Closure at: routes/console.php:12");
    assert_eq!(t[2].name, None);
    assert_eq!(t[3].expression, "* * * * * 10s");
    assert_eq!(t[3].command, "App\\Jobs\\SyncPayments");
    assert!(parse_schedule_list("\n   INFO  No scheduled tasks have been defined.\n").is_empty());
}

#[test]
fn parses_laravel8_schedule_table() {
    let out = "+------------------------------------------+-----------+-------------+----------------------------+\n| Command                                  | Interval  | Description | Next Due                   |\n+------------------------------------------+-----------+-------------+----------------------------+\n| '/usr/bin/php' 'artisan' model:prune     | 0 2 * * * |             | 2026-12-10 02:00:00 +00:00 |\n+------------------------------------------+-----------+-------------+----------------------------+\n";
    let t = parse_schedule_list(out);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].command, "php artisan model:prune");
    assert_eq!(t[0].name.as_deref(), Some("model:prune"));
    assert_eq!(t[0].expression, "0 2 * * *");
    assert_eq!(t[0].next_due.as_deref(), Some("2026-12-10 02:00:00 +00:00"));
}
