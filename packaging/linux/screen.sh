#!/usr/bin/env bash
# Shared by smoke.sh and update.sh: a virtual screen and the keyboard. Load it with "."
screen="${1:-1366x768}"
home="${APP_HOME:-$HOME}"
data="$home/.local/share/es.controlhorario.app"
db="$data/control-horario.db"
export DISPLAY=:9
# -ac: update.sh is root and opens the app as another user.
Xvfb :9 -ac -screen 0 "${screen}x24" >/dev/null 2>&1 &
sleep 1
openbox >/dev/null 2>&1 &
failed=0
as_user="${AS_USER:-}"
check() { if eval "$2"; then echo "ok: $1"; else echo "FAILED: $1"; failed=1; fi; }

shot() { [ -d /shots ] && import -window root "/shots/$screen-$1.png"; }

start() { # name, seconds to draw the screen
  $as_user dbus-run-session -- control-horario >"/tmp/$1.log" 2>&1 &
  local start=$SECONDS
  window=""
  until window=$(xdotool search --onlyvisible --name '^Control Horario$' 2>/dev/null | head -1); [ -n "$window" ]; do
    [ $((SECONDS - start)) -gt 20 ] && break
    sleep 0.2
  done
  sleep "${2:-4}"
}

keys() { for key in "$@"; do xdotool key "$key"; sleep 0.25; done; }
write() { xdotool type --delay 60 "$1"; sleep 0.4; }
# As the app user: root would leave files that the app cannot write.
sql() { $as_user sqlite3 -readonly "$db" "$1"; }
expect() { # name, query, value. Waits up to 5 s for the app to save it.
  local value=""
  for _ in $(seq 25); do value=$(sql "$2"); [ "$value" = "$3" ] && break; sleep 0.2; done
  check "$1" "[ '$value' = '$3' ]"
  [ "$value" = "$3" ] || { echo "  got: $value"; shot "failed-$1"; }
}
identify() { write "$1"; write "$2"; sleep 0.8; } # user number, PIN
menu() { # times, key
  for _ in $(seq "$1"); do keys "${2:-Tab}"; done
}
running() { pgrep -x control-horario >/dev/null; }
reopen() { # user number, PIN, position in the menu
  pkill -x control-horario; sleep 1
  start again 2.5; keys Tab Return; identify "$1" "$2"
  menu "$3"; keys Return; sleep 0.8
}
wait_for() { # name, condition. Waits up to 20 s: copies are checked every 10 s.
  for _ in $(seq 100); do eval "$2" && break; sleep 0.2; done
  check "$1" "$2"
}
set_up() { # fills in the first start: administrator 01, PIN 482913
  write "Empresa SL"; keys Tab; write "B12345678"; keys Tab; write "Marta Ruiz"; keys Tab
  write 482913; keys Tab; write 482913; keys Return; sleep 1; keys Tab space Tab Return
  expect "first administrator" "select count(*) from profiles" 1
}
dialog() { xdotool search --onlyvisible --name '^(Guardar|Elige|Elegir) ' >/dev/null 2>&1; }
pick() { # path to write in the system dialog, once it is open
  for _ in $(seq 50); do dialog && break; sleep 0.2; done
  sleep 1; keys ctrl+a; write "$1"; shot "dialog-$(basename "$1")"; keys Return
  for _ in $(seq 25); do dialog || break; sleep 0.2; done
  sleep 1
}
