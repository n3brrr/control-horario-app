//! Hora del sistema. Las reglas la reciben, nunca la consultan por su cuenta.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use chrono::{
    DateTime, NaiveDate, NaiveDateTime, SecondsFormat, SubsecRound, TimeDelta, TimeZone, Utc,
};
use chrono_tz::Europe::Madrid;

use crate::error::AppError;

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
    /// Tiempo que solo avanza, aunque alguien cambie la hora del sistema.
    fn monotonic(&self) -> Duration;
}

impl<T: Clock + ?Sized> Clock for std::sync::Arc<T> {
    fn now(&self) -> DateTime<Utc> {
        (**self).now()
    }

    fn monotonic(&self) -> Duration {
        (**self).monotonic()
    }
}

pub struct SystemClock {
    start: Instant,
}

impl Default for SystemClock {
    fn default() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now().trunc_subsecs(3)
    }

    fn monotonic(&self) -> Duration {
        self.start.elapsed()
    }
}

/// Reloj controlado para las pruebas.
pub struct FakeClock {
    state: Mutex<(DateTime<Utc>, Duration)>,
}

impl FakeClock {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self {
            state: Mutex::new((now, Duration::ZERO)),
        }
    }

    /// Pasa el tiempo.
    pub fn advance(&self, by: Duration) {
        let mut state = self.state.lock().unwrap();
        state.0 += TimeDelta::from_std(by).unwrap();
        state.1 += by;
    }

    /// Alguien cambia la hora del sistema.
    pub fn set(&self, now: DateTime<Utc>) {
        self.state.lock().unwrap().0 = now;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        self.state.lock().unwrap().0
    }

    fn monotonic(&self) -> Duration {
        self.state.lock().unwrap().1
    }
}

/// Formato único de los instantes guardados. Su orden alfabético es el cronológico.
pub fn iso(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn parse_iso(text: &str) -> Result<DateTime<Utc>, AppError> {
    DateTime::parse_from_rfc3339(text)
        .map(|instant| instant.to_utc())
        .map_err(|error| AppError::internal(format!("instante no válido {text:?}: {error}")))
}

pub fn madrid_date(instant: DateTime<Utc>) -> String {
    instant
        .with_timezone(&Madrid)
        .format("%Y-%m-%d")
        .to_string()
}

/// Minuto de un instante en Madrid, como lo escribe un formulario: `2026-12-22T09:05`.
pub fn madrid_minute(instant: DateTime<Utc>) -> String {
    instant
        .with_timezone(&Madrid)
        .format("%Y-%m-%dT%H:%M")
        .to_string()
}

/// Instante de una hora local de Madrid. La hora que se repite en otoño es la primera;
/// la que no existe en primavera devuelve `None`.
pub fn from_madrid(local: NaiveDateTime) -> Option<DateTime<Utc>> {
    Madrid
        .from_local_datetime(&local)
        .earliest()
        .map(|instant| instant.to_utc())
}

/// Hora local escrita por una persona en un formulario, con el formato de `madrid_minute`.
pub fn parse_madrid_minute(text: &str) -> Result<DateTime<Utc>, AppError> {
    let local = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M")
        .map_err(|_| AppError::invalid("Indica una fecha y una hora válidas"))?;
    from_madrid(local)
        .ok_or_else(|| AppError::invalid("Esa hora no existe: ese día se adelantó el reloj"))
}

/// Fecha `YYYY-MM-DD` recibida de la interfaz.
pub fn parse_date(text: &str) -> Result<NaiveDate, AppError> {
    // Se compara el texto porque chrono también acepta `2026-1-2`, que no ordena bien.
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        .filter(|date| date.to_string() == text)
        .ok_or_else(|| AppError::invalid("Indica una fecha válida"))
}
