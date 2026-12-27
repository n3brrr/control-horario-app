#!/usr/bin/env bash
# As root and with no network: updates the package, removes it and installs it again, and
# checks that the data does not change and that punching still works.
# The older version is /old.deb if it is mounted. If not, this package with a lower number.
set -u
export APP_HOME=/home/fichaje AS_USER="runuser -u fichaje --"
export HOME=/home/fichaje
. /screen.sh 1366x768

new=$(ls /out/*.deb)
old=/old.deb
if [ ! -f "$old" ]; then
  dpkg-deb -R "$new" /tmp/old
  sed -i 's/^Version: .*/Version: 0.0.1/' /tmp/old/DEBIAN/control
  old=/tmp/old.deb
  dpkg-deb -b /tmp/old "$old" >/dev/null
fi
version() { dpkg-query -W -f '${Version}' control-horario 2>/dev/null; }
install() { apt-get install -y --no-install-recommends "$1" >/tmp/apt.log 2>&1 || cat /tmp/apt.log; }
# Every row of every table. Not the structure: a new version may add tables.
contents() {
  for table in $(sql "select name from sqlite_master where type = 'table' order by name"); do
    $as_user sqlite3 -readonly "$db" ".mode insert $table" "select * from $table"
  done | sha256sum
}
stop() { pkill -x control-horario; sleep 1; }
punch() { # name, key that chooses it, punches expected
  start "$1"
  check "$1: same data" "[ \"\$(contents)\" = '$before' ]"
  keys Return; identify 01 482913; keys $2
  expect "$1: punching works" "select count(*) from punch_events" "$3"
  stop
  before=$(contents)
}

apt-get purge -y control-horario >/dev/null 2>&1
install "$old"
first=$(version)
start setup
set_up
stop
before=$(contents)
punch "$first" Return 1

install "$new"
check "updated from $first to $(version)" "dpkg --compare-versions '$(version)' gt '$first'"
punch updated Return 2

apt-get purge -y control-horario >/dev/null 2>&1
check "removed" "[ ! -e /usr/bin/control-horario ]"
check "removing keeps the data" "[ \"\$(contents)\" = '$before' ]"
install "$new"
punch reinstalled Return 3
check "integrity_check" "[ \"\$(sql 'pragma integrity_check')\" = ok ]"
exit $failed
