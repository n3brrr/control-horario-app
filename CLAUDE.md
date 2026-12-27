# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Read first

@AGENTS.md

`AGENTS.md` holds the critical rules (permissions, immutable records, time, PIN) and the Git workflow. This file covers commands and how the parts connect. It does not repeat those rules, so check `AGENTS.md` before changing anything that touches auth, punches or the database.

## Documents

- `docs/README.md`: index of the approved design, the plans and the installation guide. The design wins over any other document.
- `docs/SECURITY.md`: before touching access, PINs, the register, copies or exports.
- `docs/DESIGN.md`: before changing a screen or its texts.
- `REVIEW.md`: before reviewing a change.
- `.claude/skills/verify/SKILL.md`: before opening a PR that changes what people see or do.

## Commands

pnpm is the package manager (`pnpm-lock.yaml`). Node `^20.19.0 || >=22.12.0`, required by Vite 8.

```bash
pnpm install
pnpm tauri dev  # desktop app with live reload
pnpm tauri build --no-bundle  # app for this computer, no installer
pnpm dev        # interface only, without Rust: no data
pnpm build      # tsc -b (typecheck of tsconfig.app.json and tsconfig.node.json), then vite build
pnpm lint       # eslint . (flat config in eslint.config.js)
pnpm preview    # serve dist/ locally
```

- Verification is `bash .claude/hooks/check.sh`: the web build, the lint and, in `src-tauri/`, `cargo fmt --check`, `clippy` and `cargo test`. Tests exist only in Rust: run one with `cargo test <name>` inside `src-tauri/`. There is no test runner for the interface.
- `bash packaging/linux/package.sh` tests, builds and tries the Linux Mint 22 package. It needs Docker, stops if a check fails, and writes the `.deb` to `release/`. It runs `smoke.sh`, `months.sh`, `this-pc.sh` and `update.sh` at the same time in clean containers; `screen.sh` holds what they share.
- `cargo run --release --example seed -- create <folder>` makes a database with 20 people and 4 years of punches, and `measure <folder>` times it. It only writes in an empty folder. On Linux, `XDG_DATA_HOME=<folder> control-horario` opens the app with it. `packaging/linux/medir.sh` does all of this on the real PC.
- The version is only in `src-tauri/Cargo.toml`.
- GitHub Actions (`.github/workflows/ci.yml`) runs the same checks on Ubuntu 24.04 and leaves the `.deb` as a download.
- A `Stop` hook (`.claude/hooks/stop-check.sh`) runs that same command when the working tree changed since the last green run. Change `check.sh` if the verification changes.
- No environment variables are needed. The schema is in `src-tauri/src/db/migrations/`.

## Dependencies

- There are no version overrides. If `pnpm audit` reports a transitive package, put the override in a `pnpm-workspace.yaml` file: pnpm 12 ignores a `pnpm.overrides` key in `package.json`. That file must then also be copied in `packaging/linux/Dockerfile` and allowed in `packaging/linux/Dockerfile.dockerignore`.
- If `pnpm-lock.yaml` conflicts during a merge, regenerate it with `pnpm install` instead of editing it by hand. A hand-merged lockfile can contain duplicate keys and make `pnpm install --frozen-lockfile` fail.

## Architecture

These pieces only make sense read together.

**Backend** (`src-tauri/src/`). `commands/mod.rs` declares every command with its access level (`Public`, `Session`, `Personal`, `Admin`, `AdminWatch`, `Rescue`) and `dispatch` checks it before running. `AdminWatch` is for data that refreshes by itself: it does not renew the session. `Rescue` is `Admin`, but open to anyone when the data is damaged, missing or not set up yet, so that a copy can be restored. Rules live in `domain/`, which knows nothing about Tauri. The time always comes from the `Clock`, never from the interface.

**Calls from React** (`src/lib/api.ts`). The only file that calls `invoke`. Errors arrive as `ApiError` with a Spanish message that is ready to show. An `unauthenticated` error clears the store and the router goes back to `/`.

**Routing and access** (`src/components/layout/StartupGate.tsx`, `src/App.tsx`, `src/components/layout/ProtectedRoute.tsx`). `StartupGate` shows the startup error, the first-run setup, or the app. `/` is the shared punching screen, `/login` leads to the personal area, and `/recuperar` resets an administrator PIN. `ProtectedRoute` only decides what is painted; Rust enforces permissions.

**Sessions** (`src-tauri/src/session.rs`, `src/hooks/use-idle.ts`, `src/stores/auth-store.ts`). There is one session, in Rust memory. A kiosk session can only punch and lasts 60 s idle; an app session lasts 5 min. `useIdle` closes the screen at the same limits and renews the Rust session while the person is active. The punching screen never fills the auth store.

**Closing the app** (`src-tauri/src/lib.rs`, `src/components/kiosk/CloseAppDialog.tsx`). Rust stops the window from closing and emits `close-requested`; the dialog asks for an administrator PIN and calls `close_app`. Without an administrator, or if the database cannot be opened, the window closes normally. The window is always full screen, so those screens show `ExitButton`, which calls `request_close`.

**This PC** (`src-tauri/src/lib.rs`, `src-tauri/src/autostart.rs`, `src-tauri/src/main.rs`). The single-instance plugin goes first: a second app ends before it touches the data and the first window comes to the front. The automatic start lives in the system, not in the database, but each change is audited. On Linux, `main.rs` turns off WebKitGTK compositing, which doubled the memory.

**Features** (`src-tauri/src/domain/`, `src-tauri/src/commands/` and `src/components/<feature>/`). Corrections, absences, overtime, shifts and audit each have a domain file with every rule, a commands file and their screens. `src/lib/` only keeps what the screens draw (`absences.ts`, `shifts.ts`, `incidents.ts`, `audit.ts`). Commands for employees never receive a person's id: the actor comes from the session.

**Monthly review** (`src-tauri/src/domain/months.rs`, `src/components/reports/Month*.tsx`). `month_reviews` only accepts new rows. The state of a month is never stored: it comes from the last review whose fingerprint matches the current summary. The fingerprint covers its own structure (`Signed`); changing it would cancel every saved review.

**Alerts** (`src-tauri/src/domain/alerts.rs`, `src/stores/attention.ts`). One `AdminWatch` command feeds the menu counter and Administración › Estado. Alerts only inform; nothing there blocks a punch.

**Permission matrix** (`src-tauri/tests/permissions.rs`). It calls every command as no session, employee on own data, employee on someone else's and administrator. A new command must be added there, or the test fails.

**Reports** (`src-tauri/src/domain/reports.rs`, `src-tauri/src/export/`, `src/lib/pdf*.ts`, `src/lib/work-record-pdf.ts`). Rust computes the totals once; the screen, Excel, CSV and PDF only draw them. Rust writes Excel and CSV. The PDF is drawn in the interface with pdf-lib, loaded with dynamic `import()`, and its bytes go to Rust. The path always comes from a system dialog opened by Rust, never from the interface.

**Copies** (`src-tauri/src/backup.rs`, `src-tauri/src/restore.rs`, `src-tauri/src/state.rs`). A thread checks every 10 s that today's copy exists in `copias/`, next to the data, and in the second folder. It reads on its own connection, so punching never waits. Each copy is a single `.db` with a `backup_info` row (counts, last hashes, digest) that is verified when it is made and before it is restored. File names carry the start of the first audit hash, so installations sharing a folder never delete each other's copies. Only one window can use the data (`control-horario.lock`). Restoring prepares and checks another file, keeps the current state in `copias/antes-de-restaurar-*`, and only then replaces the data.

**Styling.** Tailwind v4 through `@tailwindcss/vite`. shadcn/ui primitives live in `src/components/ui/`, and the CSS variants they need in `src/shadcn-variants.css`. The `@` alias points to `src/` in both `vite.config.ts` and the tsconfig paths.
