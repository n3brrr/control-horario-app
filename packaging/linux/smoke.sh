#!/usr/bin/env bash
# Opens the installed app on a virtual screen, as a normal user, and checks its data.
# Then uses it with the keyboard only, from the first start to a full day of punches.
# Screenshots go to /shots when that folder is mounted.
set -u
. /screen.sh "$@"

run() { # name
  start "$1"
  shot "$1"
  check "$1: window open" "[ -n '$window' ] && pgrep -x control-horario >/dev/null"
  # PSS splits shared pages between processes, so nothing is counted twice.
  for pid in $(pgrep '^(control-horario|WebKit)'); do awk '/^Pss:/ {print $2}' "/proc/$pid/smaps_rollup"; done |
    awk '{s+=$1} END {printf "memory (pss): %d MB\n", s/1024}'
  xdotool search --onlyvisible --name '^Control Horario$' windowclose 2>/dev/null
  for _ in $(seq 50); do pgrep -x control-horario >/dev/null || break; sleep 0.1; done
  check "$1: closes normally" "! pgrep -x control-horario >/dev/null"
  pkill -x control-horario
  sed 's/^/  log: /' "/tmp/$1.log" | head -8
}

run first
check "database created" "[ -f '$db' ]"
inode=$(stat -c %i "$db")
run second
check "same database file" "[ $(stat -c %i "$db") = $inode ]"
check "integrity_check" "[ \"\$(sqlite3 '$db' 'pragma integrity_check')\" = ok ]"

start journey
write "Empresa SL"; keys Tab; write "B12345678"; keys Tab; write "Marta Ruiz"; keys Tab
write 482913; keys Tab; write 482913; keys Return; sleep 1
expect "setup saves nothing until the end" "select count(*) from profiles" 0
shot journey-1-recovery
keys Tab space Tab Return
expect "first administrator" "select user_code || role from profiles" 1admin
sleep 0.5; keys Tab Return; identify 01 482913
shot journey-2-dashboard
keys Tab Tab Tab Tab Tab Tab Tab Tab Tab Tab Return; sleep 0.5
keys Tab Tab Right Tab Tab Return; sleep 0.5
write "Ana Lopez"; keys Tab Tab; write 7391; keys Return
expect "employee created" "select full_name from profiles where user_code = 2" "Ana Lopez"
sleep 0.5; shot journey-3-users
keys shift+Tab shift+Tab shift+Tab Return; sleep 0.5

punch() { # name, action, keys that choose it
  keys Return; identify 02 7391
  shot "journey-$1"
  keys $3
  expect "punch $2" "select action from punch_events order by seq desc limit 1" "$2"
  sleep 0.5; keys Return; sleep 0.5
}
punch 4-in in Return
punch 5-break break_start Return
punch 6-resume break_end Return
punch 7-out out "Tab Return"
expect "one event per key press" "select count(*) from punch_events" 4
expect "day closed" "select status from clock_entries" off

# Management, keyboard only: an employee asks, an administrator decides, and the records add up.
# Dates and times are typed as this system shows them: month first, 12 hours, Tab between parts.
night=$(date -d '2 days ago' +%F)
monday=$(date -d 'next monday' +%F)
type_date() { write "$(date -d "$1" +%m)"; keys Tab; write "$(date -d "$1" +%d)"; keys Tab; write "$(date -d "$1" +%Y)"; }
type_time() { write "$1"; keys Tab; write "$2"; keys Tab; write "$3"; }
# From the menu to the week of that night. Another week shows one more button.
extra=0
[ "$(date -d "$night" +%V)" = "$(date +%V)" ] || extra=1
open_week() { menu 4; [ "$extra" = 0 ] || { keys Return; sleep 0.5; }; }

keys Tab Return; identify 02 7391
menu 9; keys Return; sleep 0.5
menu 5 shift+Tab; keys ctrl+a; write 120
shot journey-9-overtime
menu 3; keys Return
expect "overtime requested" "select minutes || status from overtime_records" 120pendiente
sleep 0.5; menu 3; keys Return; sleep 0.5
type_date "$night"; keys Tab; type_time 10 05 P; keys Tab; type_time 06 00 A; keys Tab ctrl+a; write 0
keys Tab; write "Turno de noche"; shot journey-10-correction
menu 2; keys Return
expect "missing day requested" "select work_date || status from correction_requests" "${night}pendiente"
sleep 0.5; menu 8 shift+Tab; keys Return; sleep 0.8
menu 7; keys Return; sleep 0.5
menu 3; type_date "$monday"; shot journey-11-absence
menu 4; keys Return
expect "vacation requested" "select holiday_date || status from holidays" "${monday}pendiente"

reopen 01 482913 4
menu 12; shot journey-12-pending; keys Return
expect "vacation approved" "select status from holidays" aprobado
reopen 01 482913 10
keys Tab Tab Right Right Right; sleep 0.8; menu 3; keys Return; sleep 0.5; menu 2; keys Return
expect "correction approved" "select total_minutes from clock_entries where work_date = '$night'" 475
expect "punches untouched" "select count(*) from punch_events" 4
reopen 01 482913 10
keys Tab Tab Right Right Right Right; sleep 0.8; menu 2; keys Return; sleep 0.5
keys Return; write Ana; keys Return
menu 5 shift+Tab; keys ctrl+a; write 30; shot journey-13-compensation
menu 3; keys Return
expect "compensation saved" "select minutes || status from overtime_records where kind = 'compensacion'" 30aprobado
sleep 0.5; menu 2; keys Return
expect "overtime approved" "select count(*) from overtime_records where status = 'aprobado'" 2

reopen 01 482913 8
open_week; menu $((6 + extra)); keys Return; sleep 0.5
keys Tab; type_date "$night"; keys Tab; type_time 10 00 P; keys Tab; type_time 06 00 A; keys Tab ctrl+a; write 0
shot journey-14-shift
menu 5; keys Return
expect "draft shift" "select shift_date || start_time || end_time || status from shifts" "${night}22:0006:00draft"
# A shift on Monday sits before the button that added it.
before=3; [ "$(date -d "$night" +%u)" = 1 ] && before=4
sleep 0.5; menu $before shift+Tab; keys Return; sleep 0.5; keys Tab Return
expect "published shift" "select status from shifts" published
reopen 02 7391 4
shot journey-15-balances
reopen 01 482913 8
open_week; menu $((4 + extra)); keys Right; sleep 0.8; shot journey-16-adherence
menu $((6 + extra)) shift+Tab; keys Return; sleep 0.5
keys Tab Tab Right Right Right Right Right; sleep 0.8
menu 2; keys Return; sleep 1; shot journey-17-audit
menu 3 shift+Tab; keys Return; sleep 0.5
keys alt+F4; sleep 0.8
shot journey-8-close
identify 02 7391; sleep 1
check "an employee cannot close it" running
keys Escape; sleep 0.5; keys alt+F4; sleep 0.8; identify 01 482913
wait_for "an administrator closes it" "! running"

# Data: reports, copies in a second folder and recovery after losing the data folder.
usb="$HOME/usb"; files="$HOME/exports"; mkdir "$usb" "$files"
copies() { ls "$usb"/control-horario-*.db 2>/dev/null | wc -l; }
rows() { # row count of every table and last hashes
  for table in $(sqlite3 -readonly "$1" "select name from sqlite_master where type = 'table' and name not like 'sqlite_%' order by name"); do
    echo "$table $(sqlite3 -readonly "$1" "select count(*) from $table where '$table' <> 'settings' or rowid not in (select rowid from settings where key = 'backup_info')")"
  done
  sqlite3 -readonly "$1" "select hash from punch_events order by seq desc limit 1"
}

reopen 01 482913 9
shot journey-20-reports
check "data reserved for one window" "! flock -n '$data/control-horario.lock' true"
dbus-run-session -- control-horario >/dev/null 2>&1 & sleep 4; shot journey-19-second-window
check "the second one explains why it cannot open" "[ $(pgrep -xc control-horario) = 2 ]"
keys Tab Return; sleep 1.5
check "and closes with its button" "[ $(pgrep -xc control-horario) = 1 ]"
check "the first window is still open" running
menu 10; keys Return; pick "$files/report.pdf"
keys Tab Return; pick "$files/report.xlsx"
keys Tab Return; pick "$files/report.csv"
for name in report.pdf report.xlsx report.csv; do wait_for "$name saved" "[ -s '$files/$name' ]"; done
reopen 02 7391 6
shot journey-21-own-record
menu 3; keys Right; sleep 0.8; menu 3; keys Return; pick "$files/record.pdf"
wait_for "an employee exports the own record" "[ -s '$files/record.pdf' ]"

reopen 01 482913 10
keys Tab Tab Right Right Right Right Right Right; sleep 0.8; shot journey-22-no-second-folder
menu 3; keys Return; pick "$usb"
wait_for "copy in the second folder" "[ \$(copies) = 1 ]"
shot journey-23-second-folder
rm -r "$usb"; sleep 11; shot journey-24-folder-missing
pkill -x control-horario; sleep 1; start again 2.5
keys Return; identify 01 482913; keys Return
expect "punching works without the second folder" "select count(*) from punch_events" 5
mkdir "$usb"
wait_for "the copy is made when the folder returns" "[ \$(copies) = 1 ]"
reopen 01 482913 10
shot journey-25-folder-back
keys Tab Tab Right Right Right Right Right Right; sleep 0.8
menu 5; keys Return; pick "$files"
wait_for "full copy" "ls '$files'/control-horario-completa-*/manifiesto.json >/dev/null 2>&1"

pkill -x control-horario; sleep 1
copy=$(ls "$usb"/control-horario-*.db); rows "$copy" >/tmp/before
rm -rf "$data"
start lost 3; shot journey-26-lost
menu 7; keys Return; sleep 1; keys Return; pick "$copy"; shot journey-27-preview
write 01; keys Tab; write 482913; shot journey-28-confirm; keys Return
wait_for "data restored" "[ \"\$(sqlite3 -readonly '$db' 'select count(*) from punch_events' 2>/dev/null)\" = 5 ]"
rows "$db" >/tmp/after; diff /tmp/before /tmp/after | sed 's/^/  /'
check "same rows, plus the restore in the audit" "[ \"\$(diff /tmp/before /tmp/after | grep -c '^[<>]')\" = 2 ]"
expect "restore audited" "select table_name from audit_logs order by seq desc limit 1" restore
sleep 1; keys Return; identify 01 482913; shot journey-29-restored; keys Return
expect "punching works after restoring" "select count(*) from punch_events" 6
check "integrity after restoring" "[ \"\$(sqlite3 '$db' 'pragma integrity_check')\" = ok ]"
[ -d /shots ] && mkdir -p "/shots/$screen-files" && cp -r "$files/." "/shots/$screen-files/"
pkill -x control-horario

cp "$db" /tmp/good.db; rm -f "$db"-*
head -c 20000 /dev/urandom >"$db"; before=$(sha256sum <"$db")
run damaged
check "damaged file untouched" "[ \"\$(sha256sum <'$db')\" = '$before' ]"
rm -f "$db" "$db"-shm; echo pending >"$db-wal"
run missing
check "missing file not recreated" "[ ! -e '$db' ]"
exit $failed
