#!/usr/bin/env bash
# End of every phase (rule G7): strict checks first; only if they pass, build the
# Linux Mint 22 installer, install it on a clean system and open it with no network.
# Result: release/*.deb, release/shots/*.png and release/pruebas/ to measure it on the real PC
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

# A failed run must not leave an older installer behind.
rm -rf release
mkdir -p release/shots

bash .claude/hooks/check.sh

log="$(mktemp)"
build() {
  docker build --progress=plain -f packaging/linux/Dockerfile "$@" . >"$log" 2>&1 && return
  grep -E "FAILED|panicked|^#[0-9]+ [0-9.]+ error" -A 6 "$log" | head -n 60
  tail -n 15 "$log"
  echo "Full log: $log"
  return 1
}
build --target clean -t control-horario-prueba

echo "Linux tests:"
# Docker only reuses this step when the code is identical and the tests passed.
grep -oE "test result: .*" "$log" || echo "same code as the last green run, not repeated"
root="$(pwd -W 2>/dev/null || pwd)"
# Independent parts at the same time, each one in its own clean system.
names=(); pids=()
try() { # name, user, command
  MSYS_NO_PATHCONV=1 docker run --rm --network none --user "$2" -v "$root/release/shots:/shots" \
    control-horario-prueba bash $3 >"$log.$1" 2>&1 &
  names+=("$1"); pids+=($!)
}
try smoke-1366x768 fichaje "/smoke.sh 1366x768"
try smoke-1920x1080 fichaje "/smoke.sh 1920x1080"
try months fichaje "/months.sh 1366x768"
try this-pc fichaje "/this-pc.sh 1366x768"
try update root /update.sh
failed=0
for i in "${!pids[@]}"; do
  wait "${pids[$i]}" || failed=1
  echo "Installed app, ${names[$i]}:"; cat "$log.${names[$i]}"
done
[ "$failed" = 0 ]
build --target package --output release
cp packaging/linux/medir.sh release/pruebas/
ls -l release/*.deb
