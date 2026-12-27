//! Altas, bajas y configuración de empleados. Todo es de administrador.

use rusqlite::{Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso},
    domain::{Actor, Role, audit, auth, begin, new_id},
    error::AppError,
};

const COLUMNS: &str = "id, full_name, role, user_code, active, vacation_days_year,
    flexible_hours, weekly_hours, daily_hours, overtime_enabled, created_at";

/// Datos de un empleado que puede ver la interfaz. No incluye nada del PIN.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Profile {
    pub id: String,
    pub full_name: String,
    pub role: Role,
    pub user_code: u8,
    pub active: bool,
    pub vacation_days_year: f64,
    pub flexible_hours: bool,
    pub weekly_hours: f64,
    pub daily_hours: f64,
    pub overtime_enabled: bool,
    pub created_at: String,
}

// Sin Debug a propósito: contiene el PIN.
#[derive(Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct NewUser {
    pub full_name: String,
    pub role: Role,
    pub pin: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct UserSettings {
    pub full_name: String,
    pub vacation_days_year: f64,
    pub flexible_hours: bool,
    pub weekly_hours: f64,
    pub daily_hours: f64,
    pub overtime_enabled: bool,
}

pub fn create_user(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    new: NewUser,
) -> Result<Profile, AppError> {
    let name = clean_name(&new.full_name)?;
    auth::validate_pin(new.role, &new.pin)?;
    let pin_hash = auth::hash_secret(&new.pin)?;

    let tx = begin(db)?;
    let id = insert(&tx, clock, name, new.role, &pin_hash)?;
    audit_insert(&tx, clock, Some(actor), &id)?;
    let profile = get_user(&tx, &id)?;
    tx.commit()?;
    Ok(profile)
}

pub(super) fn insert(
    tx: &Transaction<'_>,
    clock: &dyn Clock,
    name: &str,
    role: Role,
    pin_hash: &str,
) -> Result<String, AppError> {
    let id = new_id();
    tx.execute(
        "insert into profiles (id, full_name, role, user_code, pin_hash, created_at, updated_at)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        (&id, name, role, free_code(tx)?, pin_hash, iso(clock.now())),
    )?;
    Ok(id)
}

pub(super) fn audit_insert(
    tx: &Transaction<'_>,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    id: &str,
) -> Result<(), AppError> {
    audit::record_change(tx, clock, actor, "profiles", id, None)
}

pub fn update_user(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    settings: UserSettings,
) -> Result<Profile, AppError> {
    let name = clean_name(&settings.full_name)?;
    if !(settings.daily_hours > 0.0 && settings.daily_hours <= 24.0) {
        return Err(AppError::invalid(
            "La jornada diaria debe estar entre 0 y 24 horas",
        ));
    }
    if !(settings.weekly_hours > 0.0 && settings.weekly_hours <= 60.0) {
        return Err(AppError::invalid(
            "La jornada semanal debe estar entre 0 y 60 horas",
        ));
    }
    if !(0.0..=60.0).contains(&settings.vacation_days_year) {
        return Err(AppError::invalid(
            "Los días de vacaciones deben estar entre 0 y 60",
        ));
    }
    change(db, clock, Some(actor), id, |tx, _| {
        tx.execute(
            "update profiles set full_name = ?2, vacation_days_year = ?3, flexible_hours = ?4,
               weekly_hours = ?5, daily_hours = ?6, overtime_enabled = ?7 where id = ?1",
            (
                id,
                name,
                settings.vacation_days_year,
                settings.flexible_hours,
                settings.weekly_hours,
                settings.daily_hours,
                settings.overtime_enabled,
            ),
        )?;
        Ok(())
    })
}

/// Alta o baja. La baja quita el acceso y conserva todos los registros.
pub fn set_user_active(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    active: bool,
) -> Result<Profile, AppError> {
    change(db, clock, Some(actor), id, |tx, user| {
        if user.active == active {
            return Ok(());
        }
        let mut code = user.user_code;
        if active {
            let taken: bool = tx.query_row(
                "select exists (select 1 from profiles where active = 1 and user_code = ?1)",
                [code],
                |row| row.get(0),
            )?;
            if taken {
                code = free_code(tx)?;
            }
        } else {
            require_another_admin(tx, user)?;
            let open: bool = tx.query_row(
                "select exists (select 1 from clock_entries where user_id = ?1 and status <> 'off')",
                [id],
                |row| row.get(0),
            )?;
            if open {
                return Err(AppError::conflict(
                    "Tiene una jornada abierta. Ciérrala antes de darle de baja.",
                ));
            }
        }
        tx.execute(
            "update profiles set active = ?2, user_code = ?3, failed_attempts = 0, locked_until = null
             where id = ?1",
            (id, active, code),
        )?;
        Ok(())
    })
}

/// Cambiar el rol cambia la longitud del PIN, así que siempre exige uno nuevo.
pub fn set_user_role(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    role: Role,
    pin: &str,
) -> Result<Profile, AppError> {
    auth::validate_pin(role, pin)?;
    let pin_hash = auth::hash_secret(pin)?;
    change(db, clock, Some(actor), id, |tx, user| {
        if role != Role::Admin {
            require_another_admin(tx, user)?;
        }
        tx.execute(
            "update profiles set role = ?2, pin_hash = ?3, failed_attempts = 0, locked_until = null
             where id = ?1",
            (id, role, &pin_hash),
        )?;
        Ok(())
    })
}

pub fn set_user_pin(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    id: &str,
    pin: &str,
) -> Result<Profile, AppError> {
    store_pin(db, clock, Some(actor), id, pin)
}

/// Guarda un PIN nuevo y levanta el bloqueo.
pub(super) fn store_pin(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    id: &str,
    pin: &str,
) -> Result<Profile, AppError> {
    auth::validate_pin(get_user(db, id)?.role, pin)?;
    let pin_hash = auth::hash_secret(pin)?;
    let tx = begin(db)?;
    let user = store_pin_hash(&tx, clock, actor, id, pin, &pin_hash)?;
    tx.commit()?;
    Ok(user)
}

pub(super) fn store_pin_hash(
    tx: &Transaction<'_>,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    id: &str,
    pin: &str,
    pin_hash: &str,
) -> Result<Profile, AppError> {
    change_in(tx, clock, actor, id, |tx, user| {
        // El rol pudo cambiar mientras se calculaba la huella.
        auth::validate_pin(user.role, pin)?;
        tx.execute(
            "update profiles set pin_hash = ?2, failed_attempts = 0, locked_until = null
             where id = ?1",
            (id, pin_hash),
        )?;
        Ok(())
    })
}

/// Todos los empleados, también los que están de baja.
pub fn list_users(db: &Connection) -> Result<Vec<Profile>, AppError> {
    let mut statement = db.prepare(&format!(
        "select {COLUMNS} from profiles order by active desc, full_name collate nocase, id"
    ))?;
    let users = statement
        .query_map([], read_profile)?
        .collect::<Result<_, _>>()?;
    Ok(users)
}

pub fn get_user(db: &Connection, id: &str) -> Result<Profile, AppError> {
    db.query_row(
        &format!("select {COLUMNS} from profiles where id = ?1"),
        [id],
        read_profile,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Usuario no encontrado"))
}

/// Aplica un cambio y lo audita con el valor anterior y el nuevo, todo o nada.
fn change(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    id: &str,
    apply: impl FnOnce(&Transaction<'_>, &Profile) -> Result<(), AppError>,
) -> Result<Profile, AppError> {
    let tx = begin(db)?;
    let user = change_in(&tx, clock, actor, id, apply)?;
    tx.commit()?;
    Ok(user)
}

fn change_in(
    tx: &Transaction<'_>,
    clock: &dyn Clock,
    actor: Option<&Actor>,
    id: &str,
    apply: impl FnOnce(&Transaction<'_>, &Profile) -> Result<(), AppError>,
) -> Result<Profile, AppError> {
    let user = get_user(tx, id)?;
    let old = audit::snapshot(tx, "profiles", id)?;
    apply(tx, &user)?;
    tx.execute(
        "update profiles set updated_at = ?2 where id = ?1",
        (id, iso(clock.now())),
    )?;
    audit::record_change(tx, clock, actor, "profiles", id, old)?;
    get_user(tx, id)
}

fn require_another_admin(tx: &Transaction<'_>, user: &Profile) -> Result<(), AppError> {
    if user.role != Role::Admin || !user.active {
        return Ok(());
    }
    let another: bool = tx.query_row(
        "select exists (select 1 from profiles where role = 'admin' and active = 1 and id <> ?1)",
        [&user.id],
        |row| row.get(0),
    )?;
    if another {
        Ok(())
    } else {
        Err(AppError::conflict(
            "Debe quedar al menos un administrador activo.",
        ))
    }
}

/// Menor código libre entre los usuarios activos.
fn free_code(tx: &Transaction<'_>) -> Result<u8, AppError> {
    let mut statement = tx.prepare("select user_code from profiles where active = 1")?;
    let used = statement
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<u8>, _>>()?;
    (1..=99)
        .find(|code| !used.contains(code))
        .ok_or_else(|| AppError::conflict("No quedan números de usuario libres (01-99)."))
}

fn clean_name(name: &str) -> Result<&str, AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("El nombre es obligatorio."));
    }
    Ok(name)
}

fn read_profile(row: &Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: row.get(0)?,
        full_name: row.get(1)?,
        role: row.get(2)?,
        user_code: row.get(3)?,
        active: row.get(4)?,
        vacation_days_year: row.get(5)?,
        flexible_hours: row.get(6)?,
        weekly_hours: row.get(7)?,
        daily_hours: row.get(8)?,
        overtime_enabled: row.get(9)?,
        created_at: row.get(10)?,
    })
}

#[cfg(test)]
#[path = "users_tests.rs"]
mod tests;
