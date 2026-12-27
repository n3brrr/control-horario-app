#!/usr/bin/env bash
# The monthly review and the alerts, with the keyboard: the notice when punching, a person
# who does not agree, the alert for the administrator, the answer and the PDF.
set -u
. /screen.sh "${1:-1366x768}"

start setup
set_up
pkill -x control-horario; sleep 1
last=$(date -d "$(date +%Y-%m-01) -1 day" +%Y-%m)
yesterday=$(date -d yesterday +%F)
# Past days cannot be punched: they are written with the app closed.
sqlite3 "$db" <<SQL
insert into clock_entries (id, user_id, work_date, clock_in, clock_out, total_minutes, status, source, created_at, updated_at)
  select 'past-' || d, id, d, d || 'T08:00:00.000Z', d || 'T1' || h || ':00:00.000Z', (h + 2) * 60, 'off', 'kiosk', '', ''
  from profiles, (select '$last-05' d, 6 h union select '$last-06', 5 union select '$yesterday', 9);
insert into profiles (id, full_name, user_code, pin_hash, created_at, updated_at)
  select 'berto', 'Berto Gil', 2, pin_hash, '', '' from profiles;
insert into shifts (id, user_id, shift_date, start_time, end_time, status, created_at, updated_at)
  values ('missed', 'berto', '$yesterday', '09:00', '17:00', 'published', '', '');
SQL
check "test data written" "[ $? = 0 ]"

start punching
keys Return; identify 01 482913; keys Return
expect "punching works with a month to review" "select count(*) from punch_events" 1
sleep 0.5; shot months-1-notice; keys Return; sleep 0.5
keys Tab Return; identify 01 482913; shot months-2-dashboard

reopen 01 482913 6
shot months-3-summary
menu 10; keys Return; pick "$HOME/month.pdf"
wait_for "PDF of the month" "[ -s '$HOME/month.pdf' ]"
reopen 01 482913 6
menu 13; keys Return; sleep 0.5; write "Falta una hora"; keys Tab Return
expect "does not agree" "select month || kind || comment from month_reviews" "${last}no_conformeFalta una hora"
sleep 0.5; shot months-4-disputed
reopen 01 482913 10
shot months-5-attention
reopen 01 482913 6
menu 12; write "Revisado con ella"; keys Tab Return
expect "the administrator answers" "select kind from month_reviews order by seq desc limit 1" respuesta
sleep 0.5; shot months-6-answered
reopen 01 482913 6
menu 12; keys Return
expect "and now agrees" "select kind from month_reviews order by seq desc limit 1" conforme
expect "nothing was replaced" "select count(*) from month_reviews" 3
sleep 0.5; shot months-7-agreed
[ -d /shots ] && cp "$HOME/month.pdf" /shots/
pkill -x control-horario
exit $failed
