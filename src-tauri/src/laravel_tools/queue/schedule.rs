use serde::Serialize;

// ---------------------------------------------------------------------------
// Schedule

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub expression: String,
    /// Seperti yang dicetak schedule:list.
    pub command: String,
    /// Nilai untuk `schedule:test --name=`; `None` bila tidak bisa dipilih
    /// (closure tanpa deskripsi).
    pub name: Option<String>,
    pub next_due: Option<String>,
}

fn is_cron_field(t: &str) -> bool {
    !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || "*/,-?#".contains(c))
}

/// Teks perintah ke nama untuk `schedule:test --name=`.
pub fn task_name(command: &str) -> Option<String> {
    let c = command.trim();
    if c.is_empty() || c.starts_with("Closure at:") || c == "Closure" || c == "Callback" {
        return None;
    }
    // Laravel 8: `'/usr/bin/php' 'artisan' inspire`.
    if let Some(i) = c.find("'artisan'") {
        return Some(c[i + "'artisan'".len()..].trim().to_string()).filter(|s| !s.is_empty());
    }
    if let Some(rest) = c.strip_prefix("php artisan ") {
        return Some(rest.trim().to_string());
    }
    Some(c.to_string())
}

/// Parse `schedule:list`: baris Laravel 9+ (`0 9 * * *  php artisan x ...
/// Next Due: 14 hours from now`) atau tabel Laravel 8.
pub fn parse_schedule_list(out: &str) -> Vec<Task> {
    let mut tasks = vec![];
    let mut table_cols: Option<(usize, usize, usize)> = None;
    for l in out.lines() {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with('|') && t.ends_with('|') {
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            let low: Vec<String> = cells.iter().map(|c| c.to_lowercase()).collect();
            if let (Some(c), Some(i)) = (low.iter().position(|c| c == "command"), low.iter().position(|c| c == "interval")) {
                let n = low.iter().position(|c| c == "next due").unwrap_or(usize::MAX);
                table_cols = Some((c, i, n));
                continue;
            }
            if let Some((c, i, n)) = table_cols {
                if let (Some(cmd), Some(expr)) = (cells.get(c), cells.get(i)) {
                    let command = cmd.replace('\'', "");
                    let command = command.split_once(" artisan ").map(|(_, r)| format!("php artisan {}", r)).unwrap_or(command);
                    tasks.push(Task {
                        expression: expr.to_string(),
                        name: task_name(cmd),
                        command,
                        next_due: cells.get(n).map(|s| s.to_string()).filter(|s| !s.is_empty()),
                    });
                }
            }
            continue;
        }
        let tokens: Vec<&str> = t.split_whitespace().collect();
        if tokens.len() < 6 || !tokens[..5].iter().all(|f| is_cron_field(f)) || !tokens[..5].iter().any(|f| f.contains('*') || f.chars().any(|c| c.is_ascii_digit())) {
            continue;
        }
        let mut expr: Vec<&str> = tokens[..5].to_vec();
        let mut rest_from = 5;
        // Laravel 11: task tiap N detik dicetak sebagai field ke-6 (mis. `10s`).
        if tokens.len() > 6 && tokens[5].ends_with('s') && tokens[5][..tokens[5].len() - 1].chars().all(|c| c.is_ascii_digit()) && tokens[5].len() > 1 {
            expr.push(tokens[5]);
            rest_from = 6;
        }
        let rest = tokens[rest_from..].join(" ");
        let (cmd, next) = match rest.split_once("Next Due:") {
            Some((c, n)) => (c.to_string(), Some(n.trim().to_string()).filter(|s| !s.is_empty())),
            None => (rest.clone(), None),
        };
        let cmd = cmd.replace("Has Mutex ›", "");
        let cmd = cmd.trim().trim_end_matches(['.', ' ', '›']).trim().to_string();
        if cmd.is_empty() {
            continue;
        }
        tasks.push(Task { expression: expr.join(" "), name: task_name(&cmd), command: cmd, next_due: next });
    }
    tasks
}
