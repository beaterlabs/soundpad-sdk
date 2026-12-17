//! Opt-in Windows lab entry points. No endpoint override.
#![forbid(unsafe_code)]

use soundpad_sdk::*;

#[path = "lab/authorization.rs"]
mod authorization;

#[path = "lab/steam.rs"]
mod steam;

#[path = "../src/test_support/m8.rs"]
mod m8;

#[test]
#[ignore = "requires an identified, already-running Windows lab profile"]
fn read_only() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Windows lab required".into());
    }
    let plan = m8::Plan::from_settings(|name| std::env::var_os(name))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "runtime initialization failed")?;
    runtime.block_on(async {
        let client = Client::connect().await.map_err(|e| e.to_string())?;
        m8::run(client, &plan).await.map_err(|e| e.to_string())
    })
}

#[test]
fn rejects_missing_or_ambiguous_lab_evidence_before_connect() {
    for (profile, build, scope, count) in [
        ("", "4.0.35", "identity", None),
        ("steam-paid", "", "identity", None),
        ("standalone", "4.0.35", "identity", None),
        ("steam-paid", "4.0.35\n", "identity", None),
        ("steam-paid", "4.0.35", "mutations", None),
        ("steam-paid", "4.0.35", "disposable", None),
        ("steam-paid", "4.0.35", "disposable", Some("100000")),
        ("steam-paid", "4.0.35", "disposable", Some("-1")),
        ("steam-paid", "4.0.35", "identity", Some("0")),
    ] {
        assert!(m8::Plan::parse(profile, build, scope, count).is_err());
    }
}

#[test]
fn matrix_accounts_for_each_integration_case_once() {
    let matrix = include_str!("../docs/API_COVERAGE.md");
    let mut forms = 0;
    let mut queries = Vec::new();
    for row in matrix.lines().filter(|line| line.starts_with("| RC-")) {
        forms += 1;
        let cells: Vec<_> = row.split('|').map(str::trim).collect();
        assert_eq!(cells[1], format!("RC-{forms:02}"));
        assert_eq!(
            cells[10],
            format!("U-{forms:02}, W-{forms:02}, I-{forms:02}")
        );
        assert!(!cells[11].is_empty());
        match cells[7] {
            "Q" => queries.push(forms),
            "M" => {}
            _ => panic!("unknown side effect"),
        }
    }
    assert_eq!(forms, 58);
    assert_eq!(
        queries,
        [
            18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 37, 38, 41, 53, 54, 58
        ]
    );
}
