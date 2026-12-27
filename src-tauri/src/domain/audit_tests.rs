use super::*;
use crate::{domain::Role, testkit::TestApp};

#[test]
fn audit_redacts_pin_hash() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let tx = app.db.transaction().unwrap();
    let old = snapshot(&tx, "profiles", "admin").unwrap();
    tx.execute("update profiles set pin_hash = 'otra-huella'", [])
        .unwrap();
    let new = snapshot(&tx, "profiles", "admin").unwrap();

    record(
        &tx,
        &app.clock,
        Some(&admin),
        "UPDATE",
        "profiles",
        Some("admin"),
        old,
        new,
    )
    .unwrap();

    let (old, new): (String, String) = tx
        .query_row("select old_data, new_data from audit_logs", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    for data in [&old, &new] {
        assert!(
            !data.contains("pin_hash") && !data.contains("sin-pin") && !data.contains("huella")
        );
        assert!(data.contains("\"user_code\":1"));
    }
    assert!(new.contains("\"pin_changed\":true"));
}

#[test]
fn audit_is_read_in_pages_from_the_latest() {
    let mut app = TestApp::new();
    let admin = app.user("admin", 1, Role::Admin);
    let tx = app.db.transaction().unwrap();
    for i in 0..51 {
        let actor = (i > 0).then_some(&admin);
        let old = snapshot(&tx, "profiles", "admin").unwrap();
        record_change(&tx, &app.clock, actor, "profiles", "admin", old).unwrap();
    }
    let first = page(&tx, 0).unwrap();
    assert_eq!((first.total, first.pages, first.entries.len()), (51, 2, 50));
    assert_eq!(first.entries[0].seq, 51);
    assert_eq!(first.entries[0].actor_name.as_deref(), Some("admin"));
    let last = page(&tx, 1).unwrap().entries;
    assert_eq!((last.len(), last[0].seq), (1, 1));
    assert_eq!(last[0].actor_name, None);
    assert!(page(&tx, 2).unwrap().entries.is_empty());
}
