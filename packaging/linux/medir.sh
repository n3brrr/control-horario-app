#!/usr/bin/env bash
# Mide la app instalada con datos inventados: 20 personas y 4 años. No toca los datos reales.
# Uso: bash medir.sh [segundos en reposo, 300 si no se indica]
set -u
here="$(cd "$(dirname "$0")" && pwd)"
rest="${1:-300}"

if pgrep -x control-horario >/dev/null; then
  echo "Cierra antes la app: solo puede haber una abierta."
  exit 1
fi
work="$(mktemp -d)"
app=""
trap '[ -z "$app" ] || kill "$app" 2>/dev/null; sleep 1; rm -rf "$work"' EXIT
failed=0

echo "Creando los datos de prueba..."
"$here/seed" create "$work/datos" || exit 1
"$here/seed" measure "$work/datos" || failed=1

size=$(stat -c %s "$(command -v control-horario)")
limit() { # name, value, limit, unit
  if awk "BEGIN {exit !($2 <= $3)}"; then echo "ok: $1: $2 $4 (límite $3 $4)"
  else echo "NO: $1: $2 $4 (límite $3 $4)"; failed=1; fi
}
limit "ejecutable" "$(awk "BEGIN {printf \"%.1f\", $size / 1000000}")" 25 MB

pids() { echo "$app"; pgrep -P "$app"; }
memory() { # PSS: lo que comparten varios procesos se cuenta una sola vez
  for pid in $(pids); do awk '/^Pss:/ {print $2}' "/proc/$pid/smaps_rollup" 2>/dev/null; done |
    awk '{s += $1} END {printf "%d", s / 1024}'
}
ticks() {
  for pid in $(pids); do sed 's/.*) //' "/proc/$pid/stat" 2>/dev/null; done | awk '{s += $12 + $13} END {print s + 0}'
}
echo "Abriendo la app. No toques el teclado ni el ratón durante $((rest + 20)) segundos..."
XDG_DATA_HOME="$work/datos" control-horario >/dev/null 2>&1 &
app=$!
sleep 20 # arranque y copia del día
if ! kill -0 "$app" 2>/dev/null; then
  app=""
  echo "NO: la app no se ha quedado abierta"
  exit 1
fi
before=$(ticks)
sleep "$rest"
used=$(($(ticks) - before))
limit "procesador en reposo" "$(awk "BEGIN {printf \"%.2f\", 100 * $used / $(getconf CLK_TCK) / $rest}")" 1 "%"
limit "memoria en reposo" "$(memory)" 300 MB
exit $failed
