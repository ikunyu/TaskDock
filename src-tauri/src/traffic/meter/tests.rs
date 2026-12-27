use super::*;
use crate::traffic::{Connection, Metadata};
use std::path::Path;

fn subscription(uid: &str, used: u64, updated: u64, expire: u64) -> Profile {
    Profile {
        uid: uid.into(),
        quota: Some(Quota {
            total: 1000,
            used,
            updated,
            expire: (expire != 0).then_some(expire),
        }),
    }
}

fn connection(id: &str, process: &str, node: &str, up: u64, down: u64) -> Connection {
    Connection {
        id: id.to_string(),
        upload: up,
        download: down,
        metadata: Metadata {
            process: Some(process.into()),
            process_path: None,
        },
        chains: Some(vec![node.to_string(), "Not an exit 9×".into()]),
    }
}

fn sample(n: u64) -> Sample {
    Sample {
        upload_total: n,
        download_total: 2 * n,
        connections: Some(vec![
            connection("A", r"C:\private\Chrome.exe", "A [3x]", n, 0),
            connection("B", "chrome.exe", "DIRECT", 0, n),
            connection("C", "other.exe", "B [0.1×]", 0, n),
        ]),
    }
}

fn ledger(root: &Path) -> PathBuf {
    fs::write(root.join("taskdock.sqlite3"), b"portable fixture").unwrap();
    root.join("clash-traffic.json")
}

#[test]
fn baseline_only_proxy_speed_and_separate_weighted_rates() {
    let mut meter = Meter::default();
    let at = Instant::now();
    let empty = HashSet::new();
    meter.record(None, Some(sample(100)), &empty, at, 1);
    let start = meter.view(Action::Proxy, 0);
    assert_eq!(start.up, None);
    assert_eq!(start.billed, 0.0);
    assert!(start.rows.is_empty());
    meter.record(
        None,
        Some(sample(110)),
        &empty,
        at + Duration::from_secs(2),
        3,
    );
    let v = meter.view(Action::Summary, 0);
    assert_eq!((v.sent, v.received, v.core), (10, 10, 330));
    assert_eq!((v.up, v.down), (Some(5.0), Some(5.0)));
    assert_eq!(v.billed, 31.);
    assert!(v.rows.is_empty() && v.rates.is_empty());
    let v = meter.view(Action::Proxy, 0);
    assert_eq!(v.rows.len(), 2);
    assert_eq!(v.rows[0].name, "Chrome.exe");
    assert_eq!(v.rows[0].proxy, 10);
    assert_eq!((v.rows[0].up, v.rows[0].down), (10, 10));
    assert_eq!(v.rates["3×"], 30.);
    assert_eq!(v.rates["0.1×"], 1.);
    assert!(!serde_json::to_string(&v).unwrap().contains("private"));
}

#[test]
fn no_core_fallback_excludes_direct_aliases_missing_routes_and_duplicates() {
    let mut meter = Meter::default();
    let at = Instant::now();
    let bypass = HashSet::from(["本地".to_owned()]);
    meter.record(None, Some(sample(0)), &bypass, at, 1);
    let mut unknown = connection("U", "game.exe", "", 12, 80);
    unknown.chains = None;
    let mut next = sample(200);
    next.connections = Some(vec![
        unknown,
        connection("D", "b.exe", "DIRECT", 0, 13),
        connection("E", "c.exe", "COMPATIBLE", 8, 8),
        connection("F", "d.exe", "本地", 100, 0),
        connection("G", "z.exe", "REJECT-DROP", 90, 0),
        connection("H", "proxy.exe", "New", 3, 4),
        connection("H", "proxy.exe", "New", 3, 4),
    ]);
    meter.record(None, Some(next), &bypass, at + Duration::from_secs(1), 2);
    let proxy = meter.view(Action::Proxy, 0);
    assert_eq!((proxy.sent, proxy.received, proxy.billed), (3, 4, 7.));
    assert_eq!(proxy.rows.len(), 1);
    assert_eq!(proxy.rows[0].name, "proxy.exe");
    assert_eq!(meter.view(Action::All, 0).rows.len(), 5);
    let mut closed = sample(500);
    closed.connections = None;
    meter.record(None, Some(closed), &bypass, at + Duration::from_secs(2), 3);
    let v = meter.view(Action::Proxy, 0);
    assert_eq!((v.sent, v.received, v.billed, v.core), (3, 4, 7., 1500));
    assert_eq!(v.down, Some(0.));
}

#[test]
fn surviving_connections_recover_gaps_without_spikes_and_kernel_resets_rebaseline() {
    let mut m = Meter::default();
    let at = Instant::now();
    for (t, n) in [(0, Some(100)), (1, Some(110)), (2, None), (60, Some(130))] {
        m.record(
            None,
            n.map(sample),
            &HashSet::new(),
            at + Duration::from_secs(t),
            t,
        );
    }
    let v = m.view(Action::Summary, 0);
    assert_eq!((v.sent, v.received, v.up, v.down), (30, 30, None, None));
    m.record(
        None,
        Some(sample(0)),
        &HashSet::new(),
        at + Duration::from_secs(61),
        61,
    );
    assert_eq!(m.view(Action::Summary, 0).up, None);
    m.record(
        None,
        Some(sample(3)),
        &HashSet::new(),
        at + Duration::from_secs(62),
        62,
    );
    let v = m.view(Action::Summary, 0);
    assert_eq!((v.sent, v.received, v.down), (33, 33, Some(3.)));
}

#[test]
fn restart_switch_and_cache_refresh_do_not_mix_profiles_or_double_bill() {
    let dir = tempfile::tempdir().unwrap();
    let path = ledger(dir.path());
    let mut m = Meter::open(path.clone());
    let start = Instant::now();
    let frame = |m: &mut Meter, uid: &str, used: u64, t: u64, n: u64| {
        m.record(
            Some(&subscription(uid, used, t, 999)),
            Some(sample(n)),
            &HashSet::new(),
            start + Duration::from_secs(t),
            t,
        );
        m.view(Action::Summary, 0)
    };
    let first = frame(&mut m, "a", 100, 1, 100);
    assert_eq!(
        (first.estimated, first.billed, first.sent, first.received),
        (100., 0., 0, 0)
    );
    let v = frame(&mut m, "a", 100, 2, 110);
    assert_eq!((v.billed, v.estimated), (31., 131.));
    // The provider's new number supersedes the pending estimate just once.
    let v = frame(&mut m, "a", 131, 3, 120);
    assert_eq!((v.billed, v.estimated), (62., 131.));
    let v = frame(&mut m, "a", 131, 4, 130);
    assert_eq!((v.billed, v.estimated), (93., 162.));
    assert_eq!(frame(&mut m, "b", 4, 5, 140).billed, 0.);
    assert_eq!(frame(&mut m, "b", 4, 6, 150).billed, 31.);
    let b = m.view(Action::Proxy, 0);
    assert_eq!((b.apps_since, b.rows[0].proxy), (Some(5), 10));
    m.flush();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("Chrome.exe"));
    for secret in ["private", "process", "chains", "A [", "Not an exit"] {
        assert!(!saved.contains(secret));
    }
    let mut reopened = Meter::open(path);
    let v = frame(&mut reopened, "a", 131, 7, 5000);
    assert!(v.saved);
    assert_eq!(
        (v.sent, v.received, v.billed, v.estimated),
        (30, 30, 93., 162.)
    );
    assert_eq!(v.up, None);
    let a = reopened.view(Action::Proxy, 0);
    assert_eq!((a.apps_since, a.rows[0].proxy), (Some(1), 30));
    assert_eq!(frame(&mut reopened, "a", 131, 8, 5010).estimated, 193.);
    assert_eq!(frame(&mut reopened, "b", 4, 9, 5020).estimated, 35.);
    let b = reopened.view(Action::Proxy, 0);
    assert_eq!((b.apps_since, b.rows[0].proxy), (Some(5), 10));
}

#[test]
fn expiry_is_the_only_cycle_boundary_and_early_renewal_extends_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Meter::open(ledger(dir.path()));
    let at = Instant::now();
    let mut frame = |now: u64, used: u64, expire: u64, n: u64| {
        m.record(
            Some(&subscription("abc", used, now, expire)),
            Some(sample(n)),
            &HashSet::new(),
            at + Duration::from_secs(now),
            now,
        );
        m.view(Action::Proxy, 0)
    };
    frame(1, 100, 100, 5);
    assert_eq!(frame(50, 100, 100, 15).sent, 10);
    // Server usage corrections and an early renewal do not clear tracked traffic.
    let v = frame(90, 5, 200, 20);
    assert_eq!((v.sent, v.estimated, v.expired), (15, 5., false));
    assert_eq!(frame(130, 5, 200, 25).sent, 20);
    let v = frame(200, 5, 200, 40);
    assert!(v.expired);
    assert_eq!(v.sent, 20);
    assert_eq!((v.apps_since, v.rows[0].proxy), (Some(1), 20));
    let next = frame(220, 10, 300, 80);
    assert_eq!(
        (next.expired, next.sent, next.estimated, next.billed),
        (false, 0, 10., 0.)
    );
    assert!(next.rates.is_empty() && next.rows.is_empty());
    assert_eq!(next.apps_since, Some(220));
    assert_eq!(frame(230, 10, 300, 90).sent, 10);
}

#[test]
fn no_expiry_survives_month_changes_and_stale_quota_data() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Meter::open(ledger(dir.path()));
    let at = Instant::now();
    m.record(
        Some(&subscription("abc", 12, 11, 0)),
        Some(sample(30)),
        &HashSet::new(),
        at,
        15,
    );
    m.record(
        Some(&subscription("abc", 0, 4, 10)),
        Some(sample(40)),
        &HashSet::new(),
        at + Duration::from_secs(1),
        4_000_000,
    );
    let v = m.view(Action::Proxy, 0);
    assert_eq!((v.expired, v.sent, v.estimated), (false, 10, 43.));
}

#[test]
fn old_totals_stay_unattributed_and_app_counters_start_at_first_live_sample() {
    let dir = tempfile::tempdir().unwrap();
    let path = ledger(dir.path());
    fs::write(&path, r#"{"a":{"quota":{"total":300,"used":52,"updated":10,"expire":9000},"sent":10,"received":20,"billed":35.0,"pending":3.0,"rates":{}}}"#).unwrap();
    let mut meter = Meter::open(path.clone());
    let sub = subscription("a", 52, 10, 9000);
    let at = Instant::now();
    meter.record(Some(&sub), None, &HashSet::new(), at, 100);
    assert_eq!(meter.view(Action::Proxy, 0).apps_since, None);
    meter.record(Some(&sub), Some(sample(100)), &HashSet::new(), at, 101);
    let v = meter.view(Action::Proxy, 0);
    assert_eq!((v.estimated, v.billed, v.apps_since), (55., 35., Some(101)));
    assert!(v.rows.is_empty());
    meter.record(
        Some(&sub),
        Some(sample(110)),
        &HashSet::new(),
        at + Duration::from_secs(1),
        102,
    );
    meter.flush();
    let mut next = Meter::open(path);
    next.record(
        Some(&sub),
        Some(sample(500)),
        &HashSet::new(),
        at + Duration::from_secs(10),
        111,
    );
    let v = next.view(Action::Proxy, 0);
    assert_eq!((v.apps_since, v.rows.len(), v.billed), (Some(101), 2, 66.));
    assert_eq!(v.rows.iter().map(|r| r.proxy).sum::<u64>(), 20);
    assert_eq!(v.rows.iter().map(|r| r.billed).sum::<f64>(), 31.);
    next.record(
        Some(&sub),
        Some(sample(510)),
        &HashSet::new(),
        at + Duration::from_secs(11),
        112,
    );
    let row = &next.view(Action::Proxy, 0).rows[0];
    assert_eq!(
        (row.proxy, row.proxy_up, row.up, row.down, row.billed),
        (20, 20, 20, 20, 60.)
    );
}

#[test]
fn all_apps_are_pageable_and_only_basenames_are_stored() {
    let dir = tempfile::tempdir().unwrap();
    let path = ledger(dir.path());
    let mut meter = Meter::open(path.clone());
    let at = Instant::now();
    let sub = subscription("abc", 100, 10, 9000);
    meter.record(Some(&sub), Some(sample(0)), &HashSet::new(), at, 100);
    let mut s = sample(3000);
    let mut connections: Vec<_> = (1..=12)
        .map(|i| connection(&format!("{i}"), &format!("app{i}.exe"), "x2", 0, i * 10))
        .collect();
    let mut alias = connection("alias", "", "node [3x]", 7, 9);
    alias.metadata.process_path = Some(r"C:\private\App12.EXE".into());
    connections.push(alias);
    connections.push(connection("local", "app12.exe", "DIRECT", 50, 100));
    connections.push(connection("new", "local.exe", "DIRECT", 500, 200));
    s.connections = Some(connections);
    meter.record(
        Some(&sub),
        Some(s),
        &HashSet::new(),
        at + Duration::from_secs(1),
        101,
    );
    meter.flush();
    assert!(!fs::read_to_string(&path).unwrap().contains("private"));
    let mut restored = Meter::open(path);
    restored.record(Some(&sub), None, &HashSet::new(), at, 102);
    let v = restored.view(Action::Proxy, 0);
    assert_eq!((v.pages, v.page, v.rows.len()), (3, 0, PAGE_SIZE));
    assert_eq!(v.rows[0].name, "app12.exe");
    assert_eq!(
        (v.rows[0].proxy, v.rows[0].proxy_up, v.rows[0].billed),
        (136, 7, 288.)
    );
    let all = restored.view(Action::All, 0);
    assert_eq!(all.rows[0].name, "local.exe");
    assert_eq!(all.rows[1].up + all.rows[1].down, 286);
    let last = restored.view(Action::Proxy, usize::MAX);
    assert_eq!((last.page, last.rows.len()), (2, 2));
    assert_eq!(last.rows[1].name, "app1.exe");
    assert_eq!(restored.view(Action::Proxy, 1).rows[0].name, "app7.exe");
    assert!(restored.view(Action::Summary, 0).rows.is_empty());
}

#[test]
fn invalid_file_is_preserved_and_data_directory_is_not_initialized_by_monitor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clash-traffic.json");
    let mut m = Meter::open(path.clone());
    m.record(
        Some(&subscription("abc", 0, 1, 100)),
        Some(sample(0)),
        &HashSet::new(),
        Instant::now(),
        3,
    );
    assert!(!path.exists() && !m.view(Action::Summary, 0).saved);
    let path = ledger(dir.path());
    fs::write(&path, b"broken").unwrap();
    let mut m = Meter::open(path.clone());
    m.record(
        Some(&subscription("abc", 0, 1, 100)),
        None,
        &HashSet::new(),
        Instant::now(),
        3,
    );
    m.flush();
    assert!(!m.view(Action::Summary, 0).saved);
    assert_eq!(fs::read(&path).unwrap(), b"broken");
}
