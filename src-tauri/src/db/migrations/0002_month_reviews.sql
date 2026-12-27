-- Revisión mensual: lo que cada persona dice del resumen de su mes y lo que le responden.
-- Solo admite añadir. Vale la última revisión de la persona si su huella coincide con el
-- resumen actual. Un «No conforme» sin respuesta posterior sigue abierto aunque no coincida.
create table month_reviews (
  seq integer primary key autoincrement,
  id text not null unique,
  user_id text not null references profiles (id),
  month text not null check (month glob '[0-9][0-9][0-9][0-9]-[0-1][0-9]'),
  kind text not null check (kind in ('conforme', 'no_conforme', 'respuesta')),
  comment text check (kind = 'conforme' or length(trim(coalesce(comment, ''))) > 0),
  fingerprint text not null,
  created_by text not null references profiles (id),
  created_at text not null
) strict;

create index idx_month_reviews_user on month_reviews (user_id, month);

create trigger month_reviews_no_update before update on month_reviews
begin select raise(abort, 'Las revisiones de un mes no se pueden modificar'); end;
create trigger month_reviews_no_delete before delete on month_reviews
begin select raise(abort, 'Las revisiones de un mes no se pueden borrar'); end;
