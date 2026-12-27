//! Datos inventados para medir el rendimiento: 20 personas y 4 años de fichajes.
//!
//!   seed create <carpeta>    crea los datos en una carpeta nueva o vacía
//!   seed measure <carpeta>   mide con ellos lo que no depende de la pantalla
//!
//! Para abrir la app con estos datos, sin tocar los reales:
//!   XDG_DATA_HOME=<carpeta> control-horario
//!
//! Usuarios: 01 con PIN 482913 (administrador) y del 02 al 20 con PIN 7391.

use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};

use chrono::{Datelike, Days, NaiveDate, Utc, Weekday};
use control_horario_lib::{
    clock::{Clock, FakeClock, SystemClock, from_madrid, madrid_date},
    db,
    domain::{
        Role,
        alerts::attention,
        auth::{self, Setup},
        punch::{Action, Source, Status, apply_punch, current_state, team_status},
        reports, users,
    },
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const PEOPLE: usize = 20;
const YEARS: i32 = 4;
const ADMIN_PIN: &str = "482913";
const PIN: &str = "7391";
/// Solo se mide, y por tanto se ficha, en una carpeta creada por este programa.
const MARK: &str = "datos-de-prueba.txt";

fn database(folder: &Path) -> PathBuf {
    folder.join("es.controlhorario.app/control-horario.db")
}

/// Reserva una carpeta en la que no haya nada: así nunca puede ser la de los datos reales.
fn claim(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    if fs::read_dir(folder)?.next().is_some() {
        return Err(io::Error::other(
            "la carpeta no está vacía: elige otra, para no tocar datos que ya existan",
        ));
    }
    fs::write(folder.join(MARK), "Datos inventados. Se puede borrar.\n")
}

fn create(folder: &Path, today: NaiveDate) -> Result<()> {
    claim(folder)?;
    let mut db = db::open(&database(folder))?;
    // Si se corta a mitad se repite, así que no hace falta esperar al disco en cada fichaje.
    db.pragma_update(None, "synchronous", "off")?;

    let start = today
        .with_year(today.year() - YEARS)
        .unwrap_or(today - Days::new(1461));
    let at = |day: NaiveDate, hour: u32, minute: u32| {
        from_madrid(day.and_hms_opt(hour, minute, 0).unwrap()).unwrap()
    };
    let clock = FakeClock::new(at(start, 7, 0));
    let setup = Setup {
        company_name: "Empresa de prueba".into(),
        company_tax_id: "B00000000".into(),
        full_name: "Persona 01".into(),
        pin: ADMIN_PIN.into(),
        recovery_code: auth::new_recovery_code(),
    };
    auth::setup_first_admin(&mut db, &clock, setup)?;
    let admin = auth::login(&mut db, &clock, 1, ADMIN_PIN)?;
    let mut people = vec![admin.clone()];
    for code in 2..=PEOPLE {
        let new = users::NewUser {
            full_name: format!("Persona {code:02}"),
            role: Role::Employee,
            pin: PIN.into(),
        };
        users::create_user(&mut db, &clock, &admin, new)?;
        people.push(auth::login(&mut db, &clock, u8::try_from(code)?, PIN)?);
    }

    let mut punches = 0;
    for day in start.iter_days().take_while(|day| *day < today) {
        if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
            continue;
        }
        for (action, hour) in [
            (Action::In, 8),
            (Action::BreakStart, 14),
            (Action::BreakEnd, 15),
            (Action::Out, 17),
        ] {
            for (minute, who) in (0u32..).zip(&people) {
                clock.set(at(day, hour, minute));
                let id = uuid::Uuid::new_v4().to_string();
                apply_punch(&mut db, &clock, who, action, &id, Source::Kiosk)?;
                punches += 1;
            }
        }
    }
    db.close().map_err(|(_, error)| error)?;
    let size = fs::metadata(database(folder))?.len() / 1_000_000;
    println!(
        "{punches} fichajes de {PEOPLE} personas, {size} MB, en {}",
        folder.display()
    );
    Ok(())
}

/// Mediana de cinco mediciones.
fn median<T>(mut task: impl FnMut() -> Result<T>) -> Result<Duration> {
    let mut times = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        task()?;
        times.push(start.elapsed());
    }
    times.sort();
    Ok(times[2])
}

fn measure(folder: &Path) -> Result<bool> {
    if !folder.join(MARK).is_file() {
        return Err("esa carpeta no la ha creado «seed create»: no se toca".into());
    }
    let path = database(folder);
    let clock = SystemClock::default();
    let mut all_good = true;
    let mut show = |name: &str, limit_ms: u128, time: Duration| {
        let good = time.as_millis() <= limit_ms;
        all_good &= good;
        println!(
            "{} {name}: {:.1} ms (límite {limit_ms} ms)",
            if good { "ok:" } else { "NO:" },
            time.as_secs_f64() * 1000.0
        );
    };

    show(
        "abrir los datos (parte del arranque)",
        3000,
        median(|| Ok(db::open(&path)?))?,
    );
    let mut db = db::open(&path)?;
    let admin = auth::login(&mut db, &clock, 1, ADMIN_PIN)?;
    let time = median(|| Ok(auth::login(&mut db, &clock, 1, ADMIN_PIN)?))?;
    show("comprobar un PIN", 500, time);

    let time = median(|| {
        let entry = current_state(&db, &clock, &admin.user_id)?.entry;
        let action = match entry.map(|entry| entry.status) {
            None => Action::In,
            Some(Status::Working) => Action::BreakStart,
            Some(Status::Paused) => Action::BreakEnd,
            Some(Status::Off) => return Err("la persona 01 ya ha terminado su jornada".into()),
        };
        let id = uuid::Uuid::new_v4().to_string();
        apply_punch(&mut db, &clock, &admin, action, &id, Source::Kiosk)?;
        Ok(())
    })?;
    show("guardar un fichaje", 200, time);

    // El año pasado y el mes pasado están completos.
    let today = Utc::now().date_naive();
    let year = u16::try_from(today.year() - 1)?;
    let time = median(|| {
        Ok(reports::load_work_record(
            &db,
            &clock,
            &admin.user_id,
            year,
        )?)
    })?;
    show("registro anual", 1000, time);

    let to = today.with_day(1).unwrap() - Days::new(1);
    let (from, to) = (to.with_day(1).unwrap().to_string(), to.to_string());
    let time = median(|| Ok(reports::load_report(&db, &clock, &from, &to, None)?))?;
    show("informe de un mes de toda la plantilla", 1000, time);

    let time = median(|| Ok(team_status(&db, &clock)?))?;
    show("estado de la plantilla", 1000, time);

    let time = median(|| Ok(attention(&db, &clock)?))?;
    show("avisos del administrador", 1000, time);
    Ok(all_good)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["create", folder] => {
            let today = madrid_date(SystemClock::default().now());
            create(Path::new(folder), today.parse().unwrap()).map(|()| true)
        }
        ["measure", folder] => measure(Path::new(folder)),
        _ => Err("uso: seed create <carpeta> | seed measure <carpeta>".into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_data_is_never_touched() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = database(dir.path());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "datos reales").unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        create(dir.path(), today).unwrap_err();
        measure(dir.path()).unwrap_err();
        assert_eq!(fs::read_to_string(&path).unwrap(), "datos reales");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
