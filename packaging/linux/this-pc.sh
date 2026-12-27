#!/usr/bin/env bash
# The app in this PC: closing it, automatic start, full screen and a single window.
set -u
. /screen.sh "${1:-1366x768}"

start exit
menu 8; keys Return; sleep 1.5
check "the first start closes with its button" "! running"
pkill -x control-horario

start setup
set_up
reopen 01 482913 10
keys Tab Tab; menu 7 Right; sleep 0.8; menu 2; keys space
entry="$HOME/.config/autostart/Control Horario.desktop"
wait_for "automatic start on" "[ -s '$entry' ]"
sleep 0.5; shot journey-30-this-pc
check "automatic start is audited" "[ \"\$(sql \"select new_data from audit_logs order by seq desc limit 1\")\" = '{\"autostart\":true}' ]"
pkill -x control-horario; sleep 1
eval "$(dbus-launch --sh-syntax)"
sh -c "$(sed -n 's/^Exec=//p' "$entry")" >/tmp/autostart.log 2>&1 & sleep 4
check "the automatic start opens the app" running
size() { xdotool search --onlyvisible --name '^Control Horario$' getwindowgeometry --shell | sed -n 's/^WIDTH=//p; s/^HEIGHT=//p' | paste -sd x; }
check "full screen" "[ \"\$(size)\" = '$screen' ]"
wmctrl -r 'Control Horario' -b remove,fullscreen; sleep 1
check "still full screen after a desktop shortcut" "[ \"\$(size)\" = '$screen' ]"
timeout 10 control-horario >/dev/null 2>&1; code=$?
check "opening it again ends well" "[ $code = 0 ]"
check "one process and one window" "[ \"\$(pgrep -xc control-horario) \$(xdotool search --onlyvisible --name '^Control Horario$' | wc -l)\" = '1 1' ]"
pkill -x control-horario; sleep 1; kill "$DBUS_SESSION_BUS_PID"; unset DBUS_SESSION_BUS_ADDRESS
reopen 01 482913 10
keys Tab Tab; menu 7 Right; sleep 0.8; menu 2; keys space
wait_for "automatic start off" "[ ! -e '$entry' ]"
pkill -x control-horario
exit $failed
