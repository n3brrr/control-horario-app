#!/usr/bin/env bash
# Full verification (rule G1 of the desktop plan). Independent parts run in parallel.
# Cargo steps run in sequence because they share the build lock.
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(git rev-parse --show-toplevel)" || exit 1
# pnpm installs by itself when the lockfile changed. Do it once here: the build and the lint
# start together and would both write node_modules.
pnpm install --frozen-lockfile || exit 1
mkdir -p dist # tauri::generate_context! needs the folder to exist
logs="$(mktemp -d)"
trap 'rm -rf "$logs"' EXIT

rust() {
  # The tests generate the TypeScript types. Writing them in place would clash with the
  # build and the lint, which read them at the same time, so they go to a temporary folder.
  (cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings &&
    TS_RS_EXPORT_DIR="$logs/types/x/y" cargo test) || return 1
  diff -r --strip-trailing-cr "$logs/types/src/lib/bindings" src/lib/bindings && return
  echo "src/lib/bindings is out of date: run 'cargo test' in src-tauri/"
  return 1
}

names=(build lint rust)
pids=()
pnpm run build >"$logs/build" 2>&1 & pids+=($!)
pnpm run lint >"$logs/lint" 2>&1 & pids+=($!)
rust >"$logs/rust" 2>&1 & pids+=($!)

failed=0
for i in "${!pids[@]}"; do
  if wait "${pids[$i]}"; then
    echo "ok: ${names[$i]}"
  else
    echo "FAILED: ${names[$i]}"
    tail -n 60 "$logs/${names[$i]}"
    failed=1
  fi
done
grep -h "^test result" "$logs/rust"
exit $failed
