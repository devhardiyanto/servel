//! Showplan XML SQL Server menjadi pohon rencana. Operator bersarang lewat
//! elemen perantara (`<Sort><RelOp>`), jadi induk = RelOp terbuka terdekat.

use super::shares;
use crate::db::types::*;
use std::sync::LazyLock;
use quick_xml::{events::{BytesStart, Event}, Reader};

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    let a = e.try_get_attribute(name).ok()??;
    a.unescape_value().ok().map(|v| v.into_owned())
}

fn number(e: &BytesStart, name: &str) -> Option<f64> { attr(e, name)?.parse().ok() }

fn name(e: &BytesStart, key: &str) -> Option<String> {
    let raw = attr(e, key)?;
    let inner = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(&raw);
    Some(inner.replace("]]", "]"))
}

/// `[db].[dbo].[invoices].[due_at] as [i].[due_at]` menjadi `due_at`.
fn expression(raw: &str) -> String {
    static LONG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?:\[[^\]]*\]\.){1,3}\[([^\]]*)\](?: as \[[^\]]*\]\.\[[^\]]*\])?").unwrap());
    LONG.replace_all(raw, "$1").into_owned()
}

fn operator(e: &BytesStart) -> PlanNode {
    let operation = attr(e, "PhysicalOp").unwrap_or_else(|| "Operator".into());
    PlanNode {
        full_scan: matches!(operation.as_str(), "Table Scan" | "Clustered Index Scan"),
        operation, estimated_rows: number(e, "EstimateRows"), cost: number(e, "EstimatedTotalSubtreeCost"),
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Inside { Predicate, Order }

fn detail(node: &mut PlanNode, e: &BytesStart, inside: Option<Inside>) {
    match e.local_name().as_ref() {
        b"Object" if node.relation.is_none() => {
            node.relation = name(e, "Table");
            node.schema = name(e, "Schema");
            if node.detail.is_none() { node.detail = name(e, "Index"); }
        }
        // Syarat lebih berguna daripada nama index, jadi menggantikannya.
        b"ScalarOperator" if inside == Some(Inside::Predicate) => {
            if let Some(text) = attr(e, "ScalarString") { node.detail = Some(expression(&text)); }
        }
        b"ColumnReference" if inside == Some(Inside::Order) => {
            let column = name(e, "Column").unwrap_or_default();
            node.detail = Some(node.detail.take().map_or(column.clone(), |d| format!("{d}, {column}")));
        }
        b"IndexScan" if attr(e, "Lookup").is_some_and(|v| v == "1" || v == "true") => node.operation = "Key Lookup".into(),
        // Satu elemen per thread: baris dijumlah, waktu diambil dari thread terlama.
        b"RunTimeCountersPerThread" => {
            if let Some(rows) = number(e, "ActualRows") { *node.actual_rows.get_or_insert(0.0) += rows; }
            if let Some(rows) = number(e, "ActualRowsRead") { *node.read_rows.get_or_insert(0.0) += rows; }
            if let Some(ms) = number(e, "ActualElapsedms") { node.time = Some(node.time.unwrap_or(0.0).max(ms)); }
        }
        _ => {}
    }
}

fn tree(xml: &str) -> Option<Vec<PlanNode>> {
    let mut reader = Reader::from_str(xml);
    let (mut roots, mut open, mut constant) = (Vec::new(), Vec::<PlanNode>::new(), false);
    let mut inside = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) if e.local_name().as_ref() == b"RelOp" => open.push(operator(&e)),
            Event::Start(e) | Event::Empty(e) => {
                constant |= e.local_name().as_ref() == b"StmtSimple";
                if let Some(node) = open.last_mut() { detail(node, &e, inside); }
                inside = match e.local_name().as_ref() {
                    b"Predicate" => Some(Inside::Predicate),
                    b"OrderBy" => Some(Inside::Order),
                    // Hanya ekspresi terluar yang ditampilkan.
                    b"ScalarOperator" if inside == Some(Inside::Predicate) => None,
                    _ => inside,
                };
            }
            Event::End(e) if matches!(e.local_name().as_ref(), b"Predicate" | b"OrderBy") => inside = None,
            Event::End(e) if e.local_name().as_ref() == b"RelOp" => {
                let mut node = open.pop()?;
                node.large_sort = node.operation == "Sort" && node.actual_rows.or(node.estimated_rows).unwrap_or(0.0) >= 1_000.0;
                open.last_mut().map_or(&mut roots, |parent| &mut parent.children).push(node);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    // `SELECT 1` punya rencana tanpa operator.
    if roots.is_empty() && constant { roots.push(PlanNode { operation: "No table access".into(), ..Default::default() }); }
    Some(roots)
}

pub fn parse(plans: &[String], ms: u64, analyzed: bool) -> DbResult<QueryPlan> {
    let raw = plans.join("\n");
    let mut nodes: Vec<_> = plans.iter().filter_map(|xml| tree(xml)).flatten().collect();
    if nodes.is_empty() {
        return Err(DbError::new(DbErrorKind::Sql, "Could not interpret the query plan.").with_detail(raw));
    }
    for root in &mut nodes {
        if let Some(total) = root.time.filter(|n| *n > 0.0) { shares(std::slice::from_mut(root), total); }
    }
    Ok(QueryPlan { nodes, raw, ms, analyzed })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<ShowPlanXML xmlns="http://schemas.microsoft.com/sqlserver/2004/07/showplan"><BatchSequence><Batch><Statements><StmtSimple StatementType="SELECT"><QueryPlan>
        <RelOp NodeId="0" PhysicalOp="Sort" EstimateRows="2000" EstimatedTotalSubtreeCost="0.5"><RunTimeInformation><RunTimeCountersPerThread Thread="0" ActualRows="1500" ActualElapsedms="10"/></RunTimeInformation>
        <Sort><OrderBy><OrderByColumn><ColumnReference Column="total"/></OrderByColumn><OrderByColumn><ColumnReference Column="id"/></OrderByColumn></OrderBy><RelOp NodeId="1" PhysicalOp="Nested Loops" EstimateRows="3"><NestedLoops>
          <RelOp PhysicalOp="Clustered Index Scan" EstimateRows="250"><RunTimeInformation><RunTimeCountersPerThread Thread="1" ActualRows="100" ActualElapsedms="4"/><RunTimeCountersPerThread Thread="2" ActualRows="150" ActualElapsedms="3"/></RunTimeInformation><IndexScan><Object Schema="[dbo]" Table="[in]]voices]" Index="[PK_x]"/><Predicate><ScalarOperator ScalarString="[acme].[dbo].[invoices].[due_at] as [i].[due_at]&gt;'2026-02-01'"><Compare><ScalarOperator ScalarString="x"/></Compare></ScalarOperator></Predicate></IndexScan></RelOp>
          <RelOp PhysicalOp="Clustered Index Seek" EstimateRows="1"><IndexScan Lookup="1"><Object Schema="[dbo]" Table="[customers]"/></IndexScan></RelOp>
        </NestedLoops></RelOp></Sort></RelOp></QueryPlan></StmtSimple></Statements></Batch></BatchSequence></ShowPlanXML>"#;

    #[test]
    fn operators_nest_through_wrapper_elements() {
        let plan = parse(&[XML.into()], 5, true).unwrap();
        let sort = &plan.nodes[0];
        assert!(sort.large_sort && sort.relation.is_none());
        let [scan, lookup] = &sort.children[0].children[..] else { panic!("two inputs") };
        assert_eq!((scan.relation.as_deref(), scan.actual_rows, scan.time), (Some("in]voices"), Some(250.0), Some(4.0)));
        assert!(scan.full_scan && !lookup.full_scan);
        assert_eq!((sort.detail.as_deref(), scan.detail.as_deref()), (Some("total, id"), Some("due_at>'2026-02-01'")));
        assert_eq!((scan.time_share, lookup.operation.as_str()), (Some(40.0), "Key Lookup"));
    }

    #[test]
    fn constant_select_and_broken_xml() {
        let one = r#"<ShowPlanXML><StmtSimple StatementType="SELECT WITHOUT QUERY"/></ShowPlanXML>"#;
        assert_eq!(parse(&[one.into()], 0, false).unwrap().nodes[0].operation, "No table access");
        assert!(parse(&["<RelOp".into()], 0, false).is_err());
        assert!(parse(&[], 0, false).is_err());
    }
}
