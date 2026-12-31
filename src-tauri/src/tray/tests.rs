use super::*;

fn project(path: &str, command: &str, port: u16) -> Project {
    Project {
        id: "p1".into(),
        name: "acme-api".into(),
        path: path.into(),
        profile_id: None,
        kind: "laravel".into(),
        command: command.into(),
        port,
        auto_start: false,
        env: Default::default(),
        start_services: false,
        ..Default::default()
    }
}

fn rt(state: SiteState, exit_code: Option<i32>) -> SiteRuntime {
    SiteRuntime { id: "p1".into(), state, exit_code, last_line: None, env_name: None, printed_port: None }
}

#[test]
fn project_entries_name_state_and_action() {
    let p = project("C:\\dev\\acme\\acme-api", "php artisan serve --port {port}", 8801);
    let e = project_entry(&p, Some(&rt(SiteState::Running, None)));
    assert_eq!(e.label, "● acme-api · running · open localhost:8801");
    assert!(e.enabled);
    assert_eq!(e.id, "p1");

    let e = project_entry(&p, None);
    assert_eq!(e.label, "○ acme-api · stopped · start and open");
    assert!(e.enabled);

    let e = project_entry(&p, Some(&rt(SiteState::Exited, Some(1))));
    assert_eq!(e.label, "■ acme-api · exited (1) · start and open");

    let e = project_entry(&p, Some(&rt(SiteState::Starting, None)));
    assert!(!e.enabled);
    assert!(e.label.contains("starting"));

    let e = project_entry(&p, Some(&rt(SiteState::Unresponsive, None)));
    assert!(e.label.contains("not answering"));
    assert!(e.enabled);
}

#[test]
fn unfinished_projects_are_disabled() {
    let e = project_entry(&project("C:\\dev\\acme\\acme-api", "  ", 8801), None);
    assert_eq!((e.label.as_str(), e.enabled), ("○ acme-api · not set up yet", false));
    assert!(!project_entry(&project("", "npm run dev", 3000), None).enabled);
}

#[test]
fn active_projects_first_and_the_rest_in_more() {
    let e = |id: &str, active: bool| ProjectEntry { id: id.into(), label: id.into(), enabled: true, active, group_id: None };
    let list = vec![e("a", false), e("b", true), e("c", false), e("d", true), e("e", false), e("f", false), e("g", false)];
    let (shown, rest) = split_projects(&list, 5);
    let ids = |v: &[ProjectEntry]| v.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&shown), ["b", "d", "a", "c", "e"]);
    assert_eq!(ids(&rest), ["f", "g"]);

    let (shown, rest) = split_projects(&list[..3], 5);
    assert_eq!(shown.len(), 3);
    assert!(rest.is_empty());

    assert!(project_entry(&project("C:\\dev\\acme\\acme-api", "npm run dev", 3000), Some(&rt(SiteState::Exited, Some(1)))).active);
    assert!(!project_entry(&project("C:\\dev\\acme\\acme-api", "npm run dev", 3000), None).active);
}

#[test]
fn projects_follow_group_order_and_the_rest_goes_into_group_submenus() {
    let g = |id: &str, name: &str| ProjectGroup { id: id.into(), name: name.into(), collapsed: true, ..Default::default() };
    let groups = vec![g("g-shop", "Shop"), g("g-acme", "Acme")];
    let p = |id: &str, group: Option<&str>| Project { id: id.into(), name: id.into(), group_id: group.map(Into::into), ..Default::default() };
    let projects = vec![
        p("docs-site", None),
        p("acme-api", Some("g-acme")),
        p("shop-web", Some("g-shop")),
        p("acme-web", Some("g-acme")),
        p("old", Some("deleted")),
        p("shop-api", Some("g-shop")),
        p("billing-worker", Some("g-acme")),
    ];
    let ordered: Vec<&str> = ordered_projects(&projects, &groups).iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ordered, ["shop-web", "shop-api", "acme-api", "acme-web", "billing-worker", "docs-site", "old"]);

    let entries: Vec<ProjectEntry> = ordered_projects(&projects, &groups)
        .into_iter()
        .map(|p| {
            let mut e = project_entry(p, None);
            e.active = p.id == "billing-worker";
            e
        })
        .collect();
    let (shown, rest) = split_projects(&entries, PROJECT_LIMIT);
    let ids = |v: &[ProjectEntry]| v.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&shown), ["billing-worker", "shop-web", "shop-api", "acme-api", "acme-web"]);
    let subs = rest_submenus(&rest, &groups);
    assert_eq!(subs.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Ungrouped (2)"]);
    assert_eq!(ids(&subs[0].1), ["docs-site", "old"]);

    // Semua tidak aktif dengan batas 2: kelompok berurutan, kosong dilewati.
    let quiet: Vec<ProjectEntry> = entries.iter().cloned().map(|mut e| { e.active = false; e }).collect();
    let (_, rest) = split_projects(&quiet, 2);
    let subs = rest_submenus(&rest, &groups);
    assert_eq!(subs.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Acme (3)", "Ungrouped (2)"]);

    // Tanpa kelompok: satu submenu seperti sebelumnya.
    let subs = rest_submenus(&rest, &[]);
    assert_eq!(subs.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["More projects (5)"]);
    assert!(rest_submenus(&[], &groups).is_empty());
}

#[test]
fn service_texts() {
    assert_eq!(stop_label(0), None);
    assert_eq!(stop_label(3).as_deref(), Some("Stop all services (3 running)"));
    assert_eq!(tooltip_text("3.6.1", 0), "Kova 3.6.1 · idle");
    assert_eq!(tooltip_text("3.6.1", 1), "Kova 3.6.1 · 1 service running");
    assert_eq!(tooltip_text("3.6.1", 4), "Kova 3.6.1 · 4 services running");
}
