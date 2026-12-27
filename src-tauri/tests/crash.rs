//! Mata la app sin avisar mientras ficha y comprueba que no se pierde nada confirmado.

use std::{
    collections::HashSet,
    env,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use chrono::{TimeZone, Utc};
use control_horario_lib::{
    clock::{Clock, FakeClock},
    db,
    domain::{
        Actor, Role,
        chain::verify_chain,
        punch::{Action, Source, apply_punch},
    },
};
use rusqlite::Connection;

const CHILD: &str = "CONTROL_HORARIO_CRASH_DB";
const HOUR: Duration = Duration::from_secs(3600);

/// Proceso hijo: ficha sin parar y anuncia cada fichaje ya confirmado.
#[test]
fn child() {
    let Ok(path) = env::var(CHILD) else { return };
    let mut db = db::open(Path::new(&path)).unwrap();
    let ana = Actor {
        user_id: "ana".into(),
        role: Role::Employee,
    };
    let (last, mut events): (Option<String>, u32) = db
        .query_row(
            "select max(occurred_at), count(*) from punch_events",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let start = last.map_or(Utc.with_ymd_and_hms(2027, 1, 4, 8, 0, 0).unwrap(), |last| {
        last.parse().unwrap()
    });
    let clock = FakeClock::new(start);
    let cycle = [
        Action::In,
        Action::BreakStart,
        Action::BreakEnd,
        Action::Out,
    ];
    let mut out = std::io::stdout();
    loop {
        let action = cycle[events as usize % 4];
        clock.advance(if events.is_multiple_of(4) {
            21 * HOUR
        } else {
            HOUR
        });
        let id = uuid::Uuid::new_v4().to_string();
        apply_punch(&mut db, &clock, &ana, action, &id, Source::Kiosk).unwrap();
        writeln!(out, "\nOK {id}").unwrap();
        out.flush().unwrap();
        events += 1;
        let _ = clock.now();
    }
}

#[test]
fn confirmed_punches_survive_fifty_kills() {
    // Diez bases de datos independientes, con cinco muertes seguidas cada una.
    std::thread::scope(|scope| {
        for worker in 0..10u64 {
            scope.spawn(move || kill_repeatedly(worker));
        }
    });
}

fn kill_repeatedly(worker: u64) {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("control-horario.db");
    db::open(&path)
        .unwrap()
        .execute_batch(
            "insert into profiles (id, full_name, user_code, pin_hash, created_at, updated_at)
             values ('ana', 'Ana', 1, 'x', 'x', 'x')",
        )
        .unwrap();
    let mut confirmed = HashSet::new();

    for round in 0..5u64 {
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "child", "--nocapture"])
            .env(CHILD, &path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let before = confirmed.len();
        let mut collect = |line: String| {
            if let Some(id) = line.strip_prefix("OK ") {
                // Una línea cortada por la muerte del proceso no es una confirmación.
                if id.len() == 36 {
                    confirmed.insert(id.to_owned());
                }
            }
        };
        for line in lines.by_ref() {
            let line = line.unwrap();
            let is_punch = line.starts_with("OK ");
            collect(line);
            if is_punch {
                break;
            }
        }
        // Momento distinto en cada ronda, para caer en puntos distintos de la escritura.
        std::thread::sleep(Duration::from_micros(3_000 + (worker * 5 + round) * 1_370));
        child.kill().unwrap();
        lines.map_while(Result::ok).for_each(&mut collect);
        child.wait().unwrap();
        assert!(
            confirmed.len() > before,
            "el proceso hijo no llegó a fichar"
        );

        check(&db::open(&path).unwrap(), &confirmed);
    }
}

fn check(db: &Connection, confirmed: &HashSet<String>) {
    let integrity: String = db
        .query_row("pragma integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");

    let saved: HashSet<String> = db
        .prepare("select client_id from punch_events")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(confirmed.is_subset(&saved), "falta un fichaje confirmado");
    // Como mucho, el último guardado pudo morir antes de anunciarse, una vez por ronda.
    assert!(saved.len() - confirmed.len() <= 5);

    let chain = verify_chain(db).unwrap();
    assert_eq!(chain.punch_events.first_invalid, None);
    assert_eq!(chain.audit_logs.first_invalid, None);

    let half_done: i64 = db
        .query_row(
            "select count(*) from clock_entries e
             join punch_events p on p.seq = (select max(seq) from punch_events where entry_id = e.id)
             where e.status <> case p.action when 'out' then 'off' when 'break_start' then 'paused' else 'working' end
                or (e.status = 'paused') <> exists (select 1 from breaks b where b.clock_entry_id = e.id and b.ended_at is null)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let orphans: i64 = db
        .query_row(
            "select count(*) from clock_entries where id not in (select entry_id from punch_events)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!((half_done, orphans), (0, 0), "hay un fichaje a medias");
}
