use std::time::Duration;

use tempfile::TempDir;

use super::*;
use crate::{
    domain::{
        Role,
        chain::verify_chain,
        punch::{Action, Source, apply_punch},
    },
    testkit::{TestApp, madrid},
};

const DAY: Duration = Duration::from_secs(24 * 3600);

struct Setup {
    app: TestApp,
    second: TempDir,
    config: BackupConfig,
}

fn setup() -> Setup {
    let mut app = TestApp::new();
    let ana = app.user("Ana", 2, Role::Employee);
    app.day(&ana, "2026-12-21 09:00", "2026-12-21 17:00", 30);
    app.clock.set(madrid("2026-12-22 09:00"));
    let second = TempDir::new().unwrap();
    let config = BackupConfig {
        local: local_folder(&app.dir.path().join("control-horario.db")),
        second: Some(second.path().into()),
    };
    Setup {
        app,
        second,
        config,
    }
}

impl Setup {
    fn run(&self) -> BackupReport {
        run_backup(&self.app.db, &self.app.clock, &self.config)
    }

    fn local(&self) -> Vec<String> {
        list(&self.config.local).unwrap()
    }
}

#[test]
fn runs_once_per_day() {
    let s = setup();
    let first = s.run();
    assert_eq!(first.problems, Vec::<String>::new());
    assert_eq!(first.created.len(), 2);
    let copy = read_only(&first.created[1]).unwrap();
    let info = info(&copy).unwrap().unwrap();
    assert_eq!(info.created_at, "2026-12-22T08:00:00.000Z");
    assert_eq!(info.summary, summarize(&s.app.db).unwrap());
    check(&first.created[1], &info).unwrap();

    s.app.clock.advance(Duration::from_secs(3600));
    assert_eq!(s.run(), BackupReport::default());
    // Solo quedan las copias: ni borradores ni archivos auxiliares de SQLite.
    for folder in [&s.config.local, &s.second.path().to_path_buf()] {
        assert_eq!(names(folder).unwrap().len(), 1);
    }
}

#[test]
fn runs_when_day_changes() {
    let s = setup();
    s.run();
    // 23:30 UTC del 22 de diciembre: en Madrid ya es día 23.
    s.app.clock.set(madrid("2026-12-23 00:30"));
    assert_eq!(s.run().created.len(), 2);
    assert_eq!(s.local().len(), 2);
    assert!(s.local()[0].starts_with("control-horario-2026-12-23-"));
}

#[test]
fn a_copy_on_demand_replaces_the_one_of_the_day() {
    let mut s = setup();
    s.run();
    let ana = Actor {
        user_id: "Ana".into(),
        role: Role::Employee,
    };
    s.app.punch(&ana, Action::In);
    let report = run_backup_now(&s.app.db, &s.app.clock, &s.config);
    assert_eq!((report.created.len(), s.local().len()), (2, 1));
    let copy = read_only(&report.created[0]).unwrap();
    assert_eq!(summarize(&copy).unwrap(), summarize(&s.app.db).unwrap());
}

#[test]
fn invalid_copy_is_never_published() {
    let s = setup();
    fs::create_dir_all(&s.config.local).unwrap();
    let draft = s.config.local.join("borrador.db");
    let tampering: [&dyn Fn(); 3] = [
        &|| {
            let db = Connection::open(&draft).unwrap();
            db.execute("update clock_entries set total_minutes = 1", [])
                .unwrap();
        },
        &|| {
            let db = Connection::open(&draft).unwrap();
            db.execute_batch(
                "drop trigger punch_events_no_delete; delete from punch_events where seq = 4",
            )
            .unwrap();
        },
        &|| {
            let mut bytes = fs::read(&draft).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle..middle + 4096].fill(0xAB);
            fs::write(&draft, bytes).unwrap();
        },
    ];
    for tamper in tampering {
        let info = snapshot(&s.app.db, &s.app.clock, &draft).unwrap();
        check(&draft, &info).unwrap();
        tamper();
        assert!(check(&draft, &info).is_err());
    }
    discard(&draft);

    // Si no se puede ni escribir el borrador, no aparece nada con nombre de copia.
    fs::create_dir(s.config.local.join(".copia.tmp")).unwrap();
    let report = s.run();
    assert!(report.failed && report.created.is_empty());
    assert_eq!(report.problems.len(), 1);
    assert!(s.local().is_empty() && list(s.second.path()).unwrap().is_empty());
}

#[test]
fn missing_second_folder_warns_and_keeps_local() {
    let mut s = setup();
    let folder = s.second.path().join("usb");
    s.config.second = Some(folder.clone());
    let report = s.run();
    assert_eq!((report.created.len(), report.failed), (1, false));
    assert!(report.problems[0].contains("No se encuentra la segunda carpeta"));
    assert!(!folder.exists(), "no se debe crear");
    // El aviso sigue aunque la copia local ya esté hecha.
    assert_eq!(s.run().problems.len(), 1);

    fs::create_dir(&folder).unwrap();
    let report = s.run();
    assert!(report.problems.is_empty());
    assert_eq!(report.created[0].parent().unwrap(), folder);

    s.config.second = None;
    assert!(s.run().problems[0].contains("Falta elegir"));
}

#[test]
fn keeps_30_daily_and_last_of_month() {
    let s = setup();
    fs::create_dir_all(&s.config.local).unwrap();
    let tag = tag(&s.app.db).unwrap();
    let mut date = parse_date("2026-07-10").unwrap();
    while date.to_string().as_str() < "2026-12-22" {
        fs::write(s.config.local.join(format!("{PREFIX}{date}-{tag}.db")), "").unwrap();
        date = date.succ_opt().unwrap();
    }
    s.run();
    let kept: Vec<String> = s
        .local()
        .iter()
        .map(|name| name[PREFIX.len()..][..10].to_owned())
        .collect();
    // Del 23 de noviembre al 22 de diciembre, y el último día de los meses anteriores.
    assert_eq!(kept.len(), 30 + 4);
    assert_eq!((&*kept[0], &*kept[29]), ("2026-12-22", "2026-11-23"));
    assert_eq!(
        kept[30..],
        ["2026-10-31", "2026-09-30", "2026-08-31", "2026-07-31"]
    );
}

#[test]
fn the_last_copy_of_a_month_survives_when_it_leaves_the_last_30() {
    let s = setup();
    for _ in 0..70 {
        s.run();
        s.app.clock.advance(DAY);
    }
    // 70 días desde el 22 de diciembre: el último es el 1 de marzo.
    let names = s.local();
    assert_eq!(names.len(), 31);
    assert!(names[0].contains("2027-03-01"));
    assert!(names[30].contains("2026-12-31"));
}

#[test]
fn never_deletes_files_it_did_not_create() {
    let s = setup();
    let tag = tag(&s.app.db).unwrap();
    let theirs = [
        "notas.txt".to_owned(),
        "control-horario.db".into(),
        "control-horario-2026-11-05.db".into(),
        "control-horario-2026-11-06-0123abcd.db".into(),
        format!("control-horario-2026-11-07-{tag} (copia).db"),
        "antes-de-restaurar-2020-01-04-101010.db".into(),
    ];
    for name in &theirs {
        fs::write(s.second.path().join(name), "x").unwrap();
    }
    for day in 0..40 {
        let date = parse_date("2026-11-01").unwrap() + chrono::Days::new(day);
        let name = format!("{PREFIX}{date}-{tag}.db");
        fs::write(s.second.path().join(name), "").unwrap();
    }
    s.run();
    for name in &theirs {
        assert_eq!(fs::read(s.second.path().join(name)).unwrap(), b"x");
    }
    assert_eq!(names(s.second.path()).unwrap().len(), theirs.len() + 30);
}

#[test]
fn punching_works_during_backup() {
    let mut s = setup();
    let ana = Actor {
        user_id: "Ana".into(),
        role: Role::Employee,
    };
    let path = s.app.dir.path().join("control-horario.db");
    let clock = crate::clock::FakeClock::new(madrid("2026-12-22 09:00"));
    let folder = TempDir::new().unwrap();
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    let copies = std::thread::scope(|scope| {
        let (path, clock, folder) = (&path, &clock, &folder);
        let copier = scope.spawn(move || {
            let mut copies = 0;
            while stopped.try_recv().is_err() {
                let reader = crate::db::reader(path).unwrap();
                let draft = folder.path().join("copia.db");
                let info = snapshot(&reader, clock, &draft).unwrap();
                check(&draft, &info).unwrap();
                copies += 1;
            }
            copies
        });
        for day in 0..15 {
            s.app
                .clock
                .set(madrid("2027-01-04 09:00") + chrono::Days::new(day));
            for action in [
                Action::In,
                Action::BreakStart,
                Action::BreakEnd,
                Action::Out,
            ] {
                let id = crate::domain::new_id();
                apply_punch(
                    &mut s.app.db,
                    &s.app.clock,
                    &ana,
                    action,
                    &id,
                    Source::Kiosk,
                )
                .unwrap();
            }
        }
        stop.send(()).unwrap();
        copier.join().unwrap()
    });
    assert!(copies > 0);
    assert_eq!(s.app.count("punch_events"), 4 + 60);
    let chain = verify_chain(&s.app.db).unwrap();
    assert_eq!(chain.punch_events.first_invalid, None);

    // Una copia a medias ve los datos de cuando empezó y no frena al que ficha.
    let reader = crate::db::reader(&path).unwrap();
    let reading = reader.unchecked_transaction().unwrap();
    let before = summarize(&reading).unwrap();
    s.app.clock.advance(DAY);
    s.app.punch(&ana, Action::In);
    assert_eq!(summarize(&reading).unwrap(), before);
}

#[test]
fn a_folder_next_to_the_data_is_rejected() {
    let s = setup();
    let database = s.app.dir.path().join("control-horario.db");
    let inside = s.app.dir.path().join("dentro");
    fs::create_dir(&inside).unwrap();
    assert!(check_folder(&database, &inside).is_err());
    assert!(check_folder(&database, s.app.dir.path()).is_err());
    assert!(check_folder(&database, &s.second.path().join("no-existe")).is_err());
    check_folder(&database, s.second.path()).unwrap();
    assert!(names(s.second.path()).unwrap().is_empty());
}

#[test]
fn the_copy_just_made_survives_a_clock_set_back() {
    let s = setup();
    fs::create_dir_all(&s.config.local).unwrap();
    let tag = tag(&s.app.db).unwrap();
    for day in 0..40 {
        let date = parse_date("2027-01-01").unwrap() + chrono::Days::new(day);
        let name = format!("{PREFIX}{date}-{tag}.db");
        fs::write(s.config.local.join(name), "").unwrap();
    }
    let name = format!("{PREFIX}2026-12-30-{tag}.db");
    fs::write(s.config.local.join(name), "").unwrap();
    let report = s.run();
    assert!(report.created.iter().all(|copy| copy.exists()));
    assert_eq!(s.run().created.len(), 0);
}
