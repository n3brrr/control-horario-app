//! Identificación con código y PIN, bloqueo por intentos y recuperación.

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{Error as HashError, PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use chrono::TimeDelta;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::{
    clock::{Clock, iso, parse_iso},
    domain::{Actor, Role, audit, begin, users},
    error::{AppError, ErrorCode},
};

const MAX_FAILURES: u32 = 5;
const LOCK: TimeDelta = TimeDelta::minutes(5);
pub(crate) const RECOVERY_KEY: &str = "recovery_hash";
/// 32 símbolos que no se confunden al copiarlos a mano: 20 suman 100 bits.
const RECOVERY_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const RECOVERY_LENGTH: usize = 20;

// Sin Debug a propósito: contiene el PIN.
#[derive(Deserialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct Setup {
    pub company_name: String,
    pub company_tax_id: String,
    pub full_name: String,
    pub pin: String,
    /// El que devolvió `new_recovery_code` y la persona ya ha guardado.
    pub recovery_code: String,
}

/// Lo único que se muestra antes de comprobar el PIN.
#[derive(Debug, Serialize, TS)]
#[ts(export, export_to = "../../src/lib/bindings/")]
pub struct LoginHint {
    pub full_name: String,
    pub pin_length: u8,
}

fn pin_length(role: Role) -> u8 {
    match role {
        Role::Admin => 6,
        Role::Employee => 4,
    }
}

pub fn validate_pin(role: Role, pin: &str) -> Result<(), AppError> {
    let length = pin_length(role);
    if pin.len() == usize::from(length) && pin.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(());
    }
    let who = match role {
        Role::Admin => "administrador",
        Role::Employee => "empleado",
    };
    Err(AppError::invalid(format!(
        "El PIN de {who} debe tener {length} dígitos."
    )))
}

fn argon2() -> Result<Argon2<'static>, AppError> {
    let params = Params::new(19_456, 2, 1, None).map_err(AppError::internal)?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_secret(secret: &str) -> Result<String, AppError> {
    Ok(argon2()?
        .hash_password(secret.as_bytes())
        .map_err(AppError::internal)?
        .to_string())
}

fn matches(secret: &str, hash: &str) -> Result<bool, AppError> {
    let hash = PasswordHash::new(hash).map_err(AppError::internal)?;
    match argon2()?.verify_password(secret.as_bytes(), &hash) {
        Ok(()) => Ok(true),
        Err(HashError::PasswordInvalid) => Ok(false),
        Err(error) => Err(AppError::internal(error)),
    }
}

/// Crea la empresa y el primer administrador, todo o nada. El código de recuperación se
/// enseña antes: cerrar la app a mitad no deja una configuración con un código perdido.
pub fn setup_first_admin(
    db: &mut Connection,
    clock: &dyn Clock,
    setup: Setup,
) -> Result<(), AppError> {
    let (company, tax_id) = (setup.company_name.trim(), setup.company_tax_id.trim());
    let name = setup.full_name.trim();
    if company.is_empty() || tax_id.is_empty() || name.is_empty() {
        return Err(AppError::invalid(
            "Indica el nombre de la empresa, su CIF y el nombre del administrador.",
        ));
    }
    validate_pin(Role::Admin, &setup.pin)?;
    let pin_hash = hash_secret(&setup.pin)?;
    let recovery_hash = hash_recovery(&setup.recovery_code)?;

    let tx = begin(db)?;
    let done: bool = tx.query_row("select exists (select 1 from profiles)", [], |row| {
        row.get(0)
    })?;
    if done {
        return Err(AppError::conflict("La aplicación ya está configurada."));
    }
    let id = users::insert(&tx, clock, name, Role::Admin, &pin_hash)?;
    users::audit_insert(&tx, clock, None, &id)?;
    for (key, value) in [
        ("company_name", company),
        ("company_tax_id", tax_id),
        (RECOVERY_KEY, &recovery_hash),
    ] {
        save_setting(&tx, clock, key, value)?;
    }
    tx.commit()?;
    Ok(())
}

pub fn lookup_code(db: &Connection, code: u8) -> Result<LoginHint, AppError> {
    let user = find_active(db, code)?;
    let user = users::get_user(db, &user)?;
    Ok(LoginHint {
        full_name: user.full_name,
        pin_length: pin_length(user.role),
    })
}

pub fn login(
    db: &mut Connection,
    clock: &dyn Clock,
    code: u8,
    pin: &str,
) -> Result<Actor, AppError> {
    let user_id = find_active(db, code)?;
    check_pin(db, clock, &user_id, pin)?;
    let role = users::get_user(db, &user_id)?.role;
    Ok(Actor { user_id, role })
}

/// Comprueba el PIN de un administrador sin abrir una sesión y devuelve quién es.
pub fn verify_admin(
    db: &mut Connection,
    clock: &dyn Clock,
    code: u8,
    pin: &str,
) -> Result<Actor, AppError> {
    let user_id = find_active(db, code)?;
    if users::get_user(db, &user_id)?.role != Role::Admin {
        return Err(AppError::new(
            ErrorCode::Forbidden,
            "Solo un administrador puede hacerlo.",
        ));
    }
    check_pin(db, clock, &user_id, pin)?;
    Ok(Actor {
        user_id,
        role: Role::Admin,
    })
}

pub fn change_own_pin(
    db: &mut Connection,
    clock: &dyn Clock,
    actor: &Actor,
    current: &str,
    new: &str,
) -> Result<(), AppError> {
    check_pin(db, clock, &actor.user_id, current)?;
    users::store_pin(db, clock, Some(actor), &actor.user_id, new)?;
    Ok(())
}

fn hash_recovery(code: &str) -> Result<String, AppError> {
    let code = normalize(code);
    if code.len() != RECOVERY_LENGTH || !code.bytes().all(|b| RECOVERY_ALPHABET.contains(&b)) {
        return Err(AppError::invalid("El código de recuperación no es válido."));
    }
    hash_secret(&code)
}

/// Comprueba el código de recuperación sin gastarlo y devuelve de quién es el PIN.
pub fn check_recovery(
    db: &Connection,
    code: u8,
    recovery: &str,
    pin: &str,
) -> Result<String, AppError> {
    let user_id = find_active(db, code)?;
    if users::get_user(db, &user_id)?.role != Role::Admin {
        return Err(AppError::forbidden());
    }
    validate_pin(Role::Admin, pin)?;
    let stored: String = db.query_row(
        "select value from settings where key = ?1",
        [RECOVERY_KEY],
        |row| row.get(0),
    )?;
    if !matches(&normalize(recovery), &stored)? {
        return Err(AppError::new(
            ErrorCode::WrongCredentials,
            "El código de recuperación no es correcto.",
        ));
    }
    Ok(user_id)
}

/// Cambia el PIN de un administrador con el código de recuperación, que se sustituye
/// por `next`: el que devolvió `new_recovery_code` y la persona ya ha guardado.
pub fn recover_admin(
    db: &mut Connection,
    clock: &dyn Clock,
    code: u8,
    recovery: &str,
    pin: &str,
    next: &str,
) -> Result<(), AppError> {
    let user_id = check_recovery(db, code, recovery, pin)?;
    let next_hash = hash_recovery(next)?;
    let pin_hash = hash_secret(pin)?;
    // Todo o nada: un corte no puede gastar el código sin haber cambiado el PIN.
    let tx = begin(db)?;
    save_setting(&tx, clock, RECOVERY_KEY, &next_hash)?;
    audit::record(
        &tx,
        clock,
        None,
        "EVENT",
        "recovery",
        Some(&user_id),
        None,
        None,
    )?;
    users::store_pin_hash(&tx, clock, None, &user_id, pin, &pin_hash)?;
    tx.commit()?;
    Ok(())
}

fn find_active(db: &Connection, code: u8) -> Result<String, AppError> {
    db.query_row(
        "select id from profiles where user_code = ?1 and active = 1",
        [code],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Número de usuario no encontrado."))
}

/// Comprueba el PIN y cuenta los fallos, que se guardan aunque la app se cierre.
fn check_pin(
    db: &mut Connection,
    clock: &dyn Clock,
    user_id: &str,
    pin: &str,
) -> Result<(), AppError> {
    let tx = begin(db)?;
    let (hash, failures, locked_until): (String, u32, Option<String>) = tx.query_row(
        "select pin_hash, failed_attempts, locked_until from profiles where id = ?1",
        [user_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let now = clock.now();
    if let Some(until) = locked_until {
        let left = parse_iso(&until)? - now;
        if left > LOCK {
            // El reloj ha retrocedido: el bloqueo vuelve a empezar, sin alargarse más.
            tx.execute(
                "update profiles set locked_until = ?2 where id = ?1",
                (user_id, iso(now + LOCK)),
            )?;
            tx.commit()?;
            return Err(locked(LOCK));
        }
        if left > TimeDelta::zero() {
            return Err(locked(left));
        }
    }

    if matches(pin, &hash)? {
        tx.execute(
            "update profiles set failed_attempts = 0, locked_until = null where id = ?1",
            [user_id],
        )?;
        tx.commit()?;
        return Ok(());
    }

    let error = if failures + 1 >= MAX_FAILURES {
        tx.execute(
            "update profiles set failed_attempts = 0, locked_until = ?2 where id = ?1",
            (user_id, iso(now + LOCK)),
        )?;
        audit::record(
            &tx,
            clock,
            None,
            "EVENT",
            "login_locked",
            Some(user_id),
            None,
            None,
        )?;
        locked(LOCK)
    } else {
        tx.execute(
            "update profiles set failed_attempts = ?2, locked_until = null where id = ?1",
            (user_id, failures + 1),
        )?;
        AppError::new(ErrorCode::WrongCredentials, "PIN incorrecto.")
    };
    tx.commit()?;
    Err(error)
}

fn locked(left: TimeDelta) -> AppError {
    let seconds = (left.num_milliseconds() + 999) / 1000;
    AppError::new(
        ErrorCode::Locked,
        format!(
            "Demasiados intentos. Vuelve a probar en {}:{:02} min.",
            seconds / 60,
            seconds % 60
        ),
    )
}

pub(crate) fn save_setting(
    tx: &Connection,
    clock: &dyn Clock,
    key: &str,
    value: &str,
) -> Result<(), AppError> {
    tx.execute(
        "insert into settings (key, value, updated_at) values (?1, ?2, ?3)
         on conflict (key) do update set value = excluded.value, updated_at = excluded.updated_at",
        (key, value, iso(clock.now())),
    )?;
    Ok(())
}

/// Código nuevo, en grupos de cuatro. No guarda nada.
pub fn new_recovery_code() -> String {
    let mut hasher = Sha256::new();
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    let characters: Vec<char> = hasher
        .finalize()
        .iter()
        .take(RECOVERY_LENGTH)
        .map(|byte| char::from(RECOVERY_ALPHABET[usize::from(byte % 32)]))
        .collect();
    characters
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

fn normalize(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
