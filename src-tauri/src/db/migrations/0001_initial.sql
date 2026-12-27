-- Esquema inicial. Instantes: texto UTC ISO 8601 con milisegundos.
-- Fechas de jornada: YYYY-MM-DD en Europe/Madrid. Booleanos: 0 o 1.
-- Una migración publicada no se edita: los cambios van en otra nueva.

create table profiles (
  id text primary key not null,
  full_name text not null check (length(trim(full_name)) > 0),
  role text not null default 'employee' check (role in ('admin', 'employee')),
  user_code integer not null check (user_code between 1 and 99),
  pin_hash text not null,
  active integer not null default 1 check (active in (0, 1)),
  failed_attempts integer not null default 0 check (failed_attempts >= 0),
  locked_until text,
  vacation_days_year real not null default 22 check (vacation_days_year between 0 and 60),
  flexible_hours integer not null default 0 check (flexible_hours in (0, 1)),
  weekly_hours real not null default 40 check (weekly_hours > 0 and weekly_hours <= 60),
  daily_hours real not null default 8 check (daily_hours > 0 and daily_hours <= 24),
  overtime_enabled integer not null default 1 check (overtime_enabled in (0, 1)),
  created_at text not null,
  updated_at text not null
) strict;

-- El código puede reutilizarse cuando su dueño está de baja.
create unique index idx_profiles_active_code on profiles (user_code) where active = 1;

create table clock_entries (
  id text primary key not null,
  user_id text not null references profiles (id),
  work_date text not null check (work_date glob '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  clock_in text not null,
  clock_out text,
  total_break_minutes integer not null default 0 check (total_break_minutes >= 0),
  total_minutes integer check (total_minutes >= 0),
  status text not null default 'working' check (status in ('working', 'paused', 'off')),
  source text not null check (source in ('kiosk', 'app', 'admin')),
  note text,
  edited_at text,
  edited_by text references profiles (id),
  edit_reason text,
  created_at text not null,
  updated_at text not null,
  unique (user_id, work_date),
  check ((status = 'off') = (clock_out is not null)),
  check (edited_at is null or (edited_by is not null and length(trim(coalesce(edit_reason, ''))) > 0))
) strict;

create index idx_clock_entries_date on clock_entries (work_date);
create unique index idx_clock_entries_one_open on clock_entries (user_id) where status <> 'off';

create table breaks (
  id text primary key not null,
  clock_entry_id text not null references clock_entries (id),
  started_at text not null,
  ended_at text,
  duration_minutes integer not null default 0 check (duration_minutes >= 0),
  note text,
  created_at text not null
) strict;

create index idx_breaks_entry on breaks (clock_entry_id);
create unique index idx_breaks_one_open on breaks (clock_entry_id) where ended_at is null;

-- Registro de fichajes: solo admite añadir. Cada fila lleva la huella de la anterior.
create table punch_events (
  seq integer primary key autoincrement,
  client_id text not null unique,
  user_id text not null references profiles (id),
  action text not null check (action in ('in', 'break_start', 'break_end', 'out')),
  occurred_at text not null,
  source text not null check (source in ('kiosk', 'app', 'admin')),
  entry_id text not null references clock_entries (id),
  break_id text references breaks (id),
  clock_suspect integer not null default 0 check (clock_suspect in (0, 1)),
  prev_hash text not null,
  hash text not null unique
) strict;

create index idx_punch_events_user_time on punch_events (user_id, occurred_at);

create table holidays (
  id text primary key not null,
  holiday_date text not null check (holiday_date glob '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  name text not null,
  type text not null default 'festivo' check (type in (
    'festivo', 'vacaciones', 'baja', 'permiso_retribuido', 'asuntos_propios',
    'formacion', 'maternidad_paternidad', 'ausencia_injustificada'
  )),
  status text not null default 'aprobado' check (status in ('pendiente', 'aprobado', 'rechazado')),
  user_id text references profiles (id),
  half_day text not null default 'none' check (half_day in ('none', 'am', 'pm')),
  group_id text,
  note text,
  created_by text references profiles (id),
  created_at text not null,
  check (type <> 'festivo' or status = 'aprobado'),
  check ((type = 'festivo') = (user_id is null))
) strict;

create unique index idx_holidays_festivo_date on holidays (holiday_date) where user_id is null;
create unique index idx_holidays_active_slot on holidays (user_id, holiday_date, half_day)
  where user_id is not null and status <> 'rechazado';
create index idx_holidays_date on holidays (holiday_date);
create index idx_holidays_group on holidays (group_id);

create table correction_requests (
  id text primary key not null,
  user_id text not null references profiles (id),
  entry_id text references clock_entries (id),
  work_date text not null check (work_date glob '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  requested_clock_in text,
  requested_clock_out text,
  requested_break_minutes integer not null default 0 check (requested_break_minutes >= 0),
  reason text not null check (length(trim(reason)) > 0),
  status text not null default 'pendiente' check (status in ('pendiente', 'aprobado', 'rechazado')),
  reviewed_by text references profiles (id),
  reviewed_at text,
  review_note text,
  created_at text not null
) strict;

create index idx_correction_requests_user on correction_requests (user_id, created_at);
create index idx_correction_requests_status on correction_requests (status);

create table overtime_records (
  id text primary key not null,
  user_id text not null references profiles (id),
  work_date text not null check (work_date glob '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  minutes integer not null check (minutes > 0),
  kind text not null default 'extra' check (kind in ('extra', 'compensacion')),
  status text not null default 'pendiente' check (status in ('pendiente', 'aprobado', 'rechazado')),
  note text,
  created_by text references profiles (id),
  reviewed_by text references profiles (id),
  reviewed_at text,
  created_at text not null
) strict;

create index idx_overtime_records_user on overtime_records (user_id, work_date);
create index idx_overtime_records_status on overtime_records (status);

-- Horas locales de Madrid. Si end_time <= start_time, el turno cruza medianoche.
create table shifts (
  id text primary key not null,
  user_id text not null references profiles (id),
  shift_date text not null check (shift_date glob '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  start_time text not null check (start_time glob '[0-2][0-9]:[0-5][0-9]'),
  end_time text not null check (end_time glob '[0-2][0-9]:[0-5][0-9]'),
  break_minutes integer not null default 0 check (break_minutes >= 0),
  location text,
  notes text,
  status text not null default 'draft' check (status in ('draft', 'published')),
  created_by text references profiles (id),
  created_at text not null,
  updated_at text not null
) strict;

create index idx_shifts_user_date on shifts (user_id, shift_date);
create index idx_shifts_date on shifts (shift_date);

-- Auditoría: solo admite añadir y lleva su propia cadena de huellas.
create table audit_logs (
  seq integer primary key autoincrement,
  actor_id text references profiles (id),
  action text not null check (action in ('INSERT', 'UPDATE', 'DELETE', 'EVENT')),
  table_name text not null,
  record_id text,
  old_data text check (old_data is null or json_valid(old_data)),
  new_data text check (new_data is null or json_valid(new_data)),
  created_at text not null,
  prev_hash text not null,
  hash text not null unique
) strict;

create index idx_audit_logs_record on audit_logs (table_name, record_id);

create table settings (
  key text primary key not null,
  value text not null,
  updated_at text not null
) strict;

create trigger punch_events_no_update before update on punch_events
begin select raise(abort, 'El registro de fichajes no se puede modificar'); end;
create trigger punch_events_no_delete before delete on punch_events
begin select raise(abort, 'El registro de fichajes no se puede borrar'); end;
create trigger audit_logs_no_update before update on audit_logs
begin select raise(abort, 'La auditoría no se puede modificar'); end;
create trigger audit_logs_no_delete before delete on audit_logs
begin select raise(abort, 'La auditoría no se puede borrar'); end;
create trigger clock_entries_no_delete before delete on clock_entries
begin select raise(abort, 'Las jornadas no se pueden borrar'); end;
create trigger breaks_no_delete before delete on breaks
begin select raise(abort, 'Las pausas no se pueden borrar'); end;
create trigger profiles_no_delete before delete on profiles
begin select raise(abort, 'Los empleados no se borran: se dan de baja'); end;
