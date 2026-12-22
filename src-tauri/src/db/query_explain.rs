use super::{sql::Dialect, types::*};
use serde_json::Value;
use std::sync::LazyLock;

pub mod showplan;

fn value(node: &Value, key: &str) -> Option<f64> {
    let v = node.get(key)?;
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

fn text(node: &Value, key: &str) -> Option<String> { node.get(key)?.as_str().map(str::to_owned) }

fn pg_detail(node: &Value) -> Option<String> {
    ["Index Cond", "Hash Cond", "Merge Cond", "Recheck Cond", "Join Filter", "Filter"].iter().find_map(|k| text(node, k))
        .or_else(|| ["Sort Key", "Group Key"].iter().find_map(|k| {
            Some(node.get(k)?.as_array()?.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
        }))
        .or_else(|| text(node, "Index Name"))
}

fn pg(node: &Value) -> PlanNode {
    let operation = text(node, "Node Type").unwrap_or_else(|| "Plan".into());
    let loops = value(node, "Actual Loops").unwrap_or(1.0);
    PlanNode {
        full_scan: matches!(operation.as_str(), "Seq Scan" | "Parallel Seq Scan"),
        large_sort: operation.contains("Sort") &&
            (value(node, "Actual Rows").or_else(|| value(node, "Plan Rows")).unwrap_or(0.0) >= 1_000.0 ||
                node.get("Sort Space Type").and_then(Value::as_str) == Some("Disk")),
        operation, relation: text(node, "Relation Name"), schema: text(node, "Schema"), detail: pg_detail(node),
        read_rows: value(node, "Rows Removed by Filter").map(|n| n + value(node, "Actual Rows").unwrap_or(0.0)),
        actual_rows: value(node, "Actual Rows"), estimated_rows: value(node, "Plan Rows"),
        cost: value(node, "Total Cost"), time: value(node, "Actual Total Time").map(|time| time * loops),
        children: node.get("Plans").and_then(Value::as_array).map(|children| children.iter().map(pg).collect()).unwrap_or_default(),
        ..Default::default()
    }
}

fn mysql(node: &Value, label: &str) -> Vec<PlanNode> {
    if let Some(array) = node.as_array() { return array.iter().flat_map(|item| mysql(item, label)).collect(); }
    let Some(object) = node.as_object() else { return vec![] };
    let children = object.iter().flat_map(|(key, value)| mysql(value, key)).collect::<Vec<_>>();
    let relation = text(node, "table_name");
    let is_sort = label.contains("sort") || node.get("using_filesort").and_then(Value::as_bool) == Some(true);
    let estimated = value(node, "rows_examined_per_scan").or_else(|| value(node, "rows"));
    let cost = node.get("cost_info").and_then(|n| value(n, "query_cost").or_else(|| value(n, "prefix_cost")));
    if relation.is_none() && !is_sort && cost.is_none() { return children; }
    let access = text(node, "access_type");
    vec![PlanNode {
        operation: if is_sort { "Filesort".into() } else if let Some(access) = &access {
            if access == "ALL" { "Table scan".into() } else { format!("Table access ({access})") }
        } else { "Query block".into() },
        detail: text(node, "attached_condition").or_else(|| text(node, "key")),
        relation, schema: None, actual_rows: value(node, "r_rows"), estimated_rows: estimated,
        time: value(node, "r_total_time_ms").or_else(|| value(node, "r_table_time_ms")),
        cost, full_scan: access.as_deref() == Some("ALL"), large_sort: is_sort, children,
        ..Default::default()
    }]
}

fn mysql_tree(raw: &str) -> Vec<PlanNode> {
    static COST: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\(cost=([^\s)]+)(?: rows=([^\s)]+))?\)").unwrap());
    static ACTUAL: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\(actual time=([^\s]+) rows=([^\s]+) loops=([^\s)]+)\)").unwrap());
    fn metric(value: &str) -> Option<f64> { value.rsplit("..").next()?.parse().ok() }
    fn nest(rows: &mut std::iter::Peekable<impl Iterator<Item = (usize, PlanNode)>>, min: usize) -> Vec<PlanNode> {
        let mut nodes = Vec::new();
        while let Some(&(depth, _)) = rows.peek().filter(|(depth, _)| *depth >= min) {
            let Some((_, mut node)) = rows.next() else { break };
            node.children = nest(rows, depth + 1);
            nodes.push(node);
        }
        nodes
    }
    let mut lines = raw.lines().filter_map(|line| {
        let (padding, rest) = line.split_once("-> ")?;
        let operation = rest.split("  (").next()?.trim().to_owned();
        let lower = operation.to_ascii_lowercase();
        let full_scan = lower.starts_with("table scan on ");
        let relation = full_scan.then(|| operation.split_whitespace().nth(3).unwrap_or("").trim_matches('`').to_owned());
        let (operation, detail) = match operation.split_once(": ") {
            Some((name, detail)) => (name.to_owned(), Some(detail.to_owned())),
            None => (operation, None),
        };
        // Satu-satunya cara MySQL mengurutkan di luar index.
        let detail = if operation == "Sort" { detail.map(|d| format!("{d} · filesort")) } else { detail };
        let cost = COST.captures(rest);
        let actual = ACTUAL.captures(rest);
        let estimated_rows = cost.as_ref().and_then(|c| metric(c.get(2)?.as_str()));
        let actual_rows = actual.as_ref().and_then(|c| metric(&c[2]));
        let time = actual.as_ref().and_then(|c| Some(metric(&c[1])? * metric(&c[3])?));
        Some((padding.len(), PlanNode {
            operation, detail, relation, actual_rows, estimated_rows, time,
            cost: cost.as_ref().and_then(|c| metric(&c[1])), full_scan,
            large_sort: lower.starts_with("sort") && actual_rows.or(estimated_rows).unwrap_or(0.0) >= 1_000.0,
            ..Default::default()
        }))
    }).peekable();
    nest(&mut lines, 0)
}

fn sqlite(rows: &[Vec<CellValue>]) -> Vec<PlanNode> {
    fn subtree(rows: &[(i64, i64, &str)], parent: i64, depth: usize) -> Vec<PlanNode> {
        if depth >= 100 { return vec![]; }
        rows.iter().filter(|(id, p, _)| *id != parent && *p == parent).map(|(id, _, detail)| {
            let full_scan = detail.starts_with("SCAN ") && !detail.contains(" USING ");
            let relation = full_scan.then(|| detail.trim_start_matches("SCAN ").split_whitespace().next().unwrap_or("").to_owned());
            PlanNode { operation: (*detail).into(), relation, full_scan, large_sort: detail.starts_with("USE TEMP B-TREE"),
                children: subtree(rows, *id, depth + 1), ..Default::default() }
        }).collect()
    }
    let rows = rows.iter().filter_map(|row| match row.as_slice() {
        [CellValue::Int(id), CellValue::Int(parent), _, CellValue::Text(detail)] => Some((*id, *parent, detail.as_str())),
        _ => None,
    }).collect::<Vec<_>>();
    subtree(&rows, 0, 0)
}

fn shares(nodes: &mut [PlanNode], total: f64) {
    for node in nodes {
        let child_time: f64 = node.children.iter().filter_map(|c| c.time).sum();
        node.time_share = node.time.map(|time| ((time - child_time) / total * 100.0).clamp(0.0, 100.0));
        shares(&mut node.children, total);
    }
}

pub fn parse(d: Dialect, rows: &[Vec<CellValue>], ms: u64, analyzed: bool) -> DbResult<QueryPlan> {
    let raw = match d {
        Dialect::Sqlite => serde_json::to_string_pretty(rows).unwrap_or_default(),
        _ => rows.first().and_then(|r| r.first()).and_then(|v| match v {
            CellValue::Text(s) => Some(s.clone()), _ => None,
        }).unwrap_or_default(),
    };
    let json = serde_json::from_str::<Value>(&raw);
    let (mut nodes, time) = match d {
        Dialect::Sqlite => (sqlite(rows), None),
        Dialect::Mssql => (vec![], None),
        Dialect::Postgres => json.ok().and_then(|j| {
            let block = j.get(0)?;
            Some((vec![pg(block.get("Plan")?)], value(block, "Execution Time")))
        }).unwrap_or_default(),
        Dialect::Mysql => match json {
            Ok(j) => (mysql(&j, ""), None),
            Err(_) => (mysql_tree(&raw), None),
        },
    };
    if nodes.is_empty() {
        return Err(DbError::new(DbErrorKind::Sql, "Could not interpret the query plan.").with_detail(raw));
    }
    if let Some(total) = time.or_else(|| nodes.first()?.time).filter(|n| *n > 0.0) {
        shares(&mut nodes, total);
    }
    Ok(QueryPlan { nodes, raw, ms, analyzed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_row(s: &str) -> Vec<Vec<CellValue>> { vec![vec![CellValue::Text(s.into())]] }

    #[test]
    fn pg_json_has_tree_and_exclusive_share() {
        let rows = text_row(r#"[{"Plan":{"Node Type":"Sort","Plan Rows":2000,"Actual Total Time":4,"Actual Rows":2000,"Plans":[{"Node Type":"Seq Scan","Relation Name":"customers","Filter":"(active)","Actual Rows":7,"Rows Removed by Filter":3,"Total Cost":18,"Actual Total Time":2}]},"Execution Time":5}]"#);
        let plan = parse(Dialect::Postgres, &rows, 5, true).unwrap();
        assert!(plan.nodes[0].large_sort);
        assert_eq!(plan.nodes[0].time_share, Some(40.0));
        let scan = &plan.nodes[0].children[0];
        assert!(scan.full_scan);
        assert_eq!((scan.detail.as_deref(), scan.read_rows), (Some("(active)"), Some(10.0)));
    }

    #[test]
    fn mysql_json_and_analyze_tree() {
        let rows = text_row(r#"{"query_block":{"cost_info":{"query_cost":"12.9"},"ordering_operation":{"using_filesort":true,"table":{"table_name":"customers","access_type":"ALL","rows_examined_per_scan":4000}}}}"#);
        let plan = parse(Dialect::Mysql, &rows, 8, false).unwrap();
        assert_eq!(plan.nodes[0].cost, Some(12.9));
        assert!(plan.nodes[0].children[0].large_sort);
        assert!(plan.nodes[0].children[0].children[0].full_scan);
        let tree = text_row("-> Filter: (customers.id > 0)  (cost=4 rows=2) (actual time=0.1..0.5 rows=2 loops=1)\n    -> Table scan on customers  (cost=3 rows=5) (actual time=0.1..0.2 rows=5 loops=1)");
        let plan = parse(Dialect::Mysql, &tree, 2, true).unwrap();
        assert_eq!((plan.nodes[0].operation.as_str(), plan.nodes[0].detail.as_deref()), ("Filter", Some("(customers.id > 0)")));
        assert!(plan.nodes[0].children[0].full_scan);
        assert_eq!(plan.nodes[0].children[0].estimated_rows, Some(5.0));
    }

    #[test]
    fn sqlite_parent_ids() {
        let row = |id, parent, detail: &str| vec![CellValue::Int(id), CellValue::Int(parent), CellValue::Int(0), CellValue::Text(detail.into())];
        let plan = parse(Dialect::Sqlite, &[row(2, 0, "SUBQUERY"), row(4, 2, "SCAN customers"), row(6, 0, "USE TEMP B-TREE FOR ORDER BY")], 0, false).unwrap();
        assert_eq!(plan.nodes[0].children[0].relation.as_deref(), Some("customers"));
        assert!(plan.nodes[1].large_sort);
    }
}
