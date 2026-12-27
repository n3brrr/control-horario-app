<div align="center">

# Control Horario

**Desktop time-clock app for one shared PC, with local data and no internet connection.**

Employees clock in, take breaks and clock out on a shared computer. Administrators review and correct entries, manage absences and overtime, and plan weekly shifts. Built with Tauri 2, Rust and SQLite, with a React 19, TypeScript and Tailwind CSS v4 interface. It is made for Linux Mint 22.

![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-local-003B57?logo=sqlite&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)

</div>

---

## Table of contents

- [Status](#status)
- [Features](#features)
- [Architecture](#architecture)
- [Install on Linux Mint 22](#install-on-linux-mint-22)
- [Copies and recovery](#copies-and-recovery)
- [Development](#development)
- [Quality and tests](#quality-and-tests)
- [Project structure](#project-structure)
- [Contributing](#contributing)
- [License](#license)

## Status

The current version is 0.3.0. The app works from end to end, but it has not been tried yet on the real PC with Linux Mint. That test is what remains of the [first plan](docs/plans/2026-12-22-escritorio-local/README.md). Version 0.3.0 added the [monthly review and the alerts](docs/plans/2026-12-23-cierre-y-avisos/README.md) (both plans in Spanish).

## Features

| Area | What it does |
| --- | --- |
| Punching | Shared screen. Each punch needs the user number (01-99) and a PIN: 4 digits for employees, 6 for administrators. |
| My area | Time worked today, monthly history, next shift, overtime balance and monthly statistics. |
| Corrections | An employee asks to change a day or add a missing one. An administrator approves or rejects it, or edits the day directly. |
| Absences | Vacation, leave, personal days, training and sick leave, with half days, date ranges, public holidays and a yearly balance. |
| Overtime | Requests, compensation and weeks above the weekly hours. |
| Monthly review | Each person checks the summary of a finished month and agrees or not. An administrator answers. If the hours change later, it is asked again. |
| Alerts | What waits for an administrator in one place: requests, days left open, shifts nobody punched and months in dispute. Also short rests, days over 9 hours and yearly overtime. |
| Shifts | Weekly board with drafts, publishing and copying the previous week. Compares planned and actual time, including night shifts. |
| Reports | Monthly reports and the yearly time record, as PDF or Excel. Reports also as CSV. |
| Copies | A verified copy every day, on the PC and in a second folder, and restoring from any of them. |
| Audit | Who changed what and when, with the old and the new values. One button checks that the records have not been altered. |
| Users | Create, deactivate and reactivate people, and change their PIN, role and working hours. |

## Architecture

```mermaid
flowchart LR
  UI[React<br/>screens] -->|invoke| CMD[commands<br/>session and role]
  CMD --> DOM[domain<br/>business rules]
  DOM --> DB[(SQLite<br/>local file)]
```

- **Rust enforces every rule and permission.** The interface only decides what to show.
- **Rust sets the time of each punch.** The interface never sends it.
- **Punches cannot be changed or deleted.** Corrections change the summary of the day, need a reason and keep the old values in the audit log.
- **Punches and audit entries are chained with SHA-256.** This helps to detect changes. It does not stop someone with full access to the PC from rebuilding the whole chain.
- **People are deactivated, not deleted,** so their records are kept. Spain requires time records to be kept for four years (RD 8/2019).

The [design document](docs/specs/2026-12-22-escritorio-local-design.md) explains the reasons (in Spanish).

## Install on Linux Mint 22

Build the package as explained in [Development](#build-the-linux-package), copy the `.deb` to the PC and run this in its folder:

```bash
sudo apt install ./Control*.deb
```

On the first start, the app asks for the company data and creates the first administrator. It then shows a **recovery code once**. Write it on paper: it is the only way back in if the administrator forgets the PIN.

The data is in `~/.local/share/es.controlhorario.app/`. The app fills the screen, and closing it needs an administrator PIN. To open it when the PC starts, use **Administración → Este PC**. To update, install the new `.deb` over the old one. Removing the package keeps the data.

The [installation guide](docs/guia-instalacion.md) (in Spanish) also covers how to prepare Linux Mint and what to check on the real PC.

## Copies and recovery

The app is in Spanish, so the names of the buttons are too.

**Daily copies.** The app makes one copy a day in the `copias` folder, next to the data. In **Administración → Copias**, choose a second folder on another disk (**Elegir segunda carpeta**): without it, a broken PC loses everything. Administrators see a warning until that folder is chosen and working. The last 30 copies and the last one of each month are kept. Copies contain personal data, so keep that disk in a safe place.

**Restore a copy.** In the same screen, use **Restaurar una copia**. The app checks the file, shows what would be lost and asks for an administrator PIN. It saves the current data before replacing it. If the data is damaged or missing, the app offers the same button when it starts. On a new PC, install the app and restore from the first screen.

**An administrator forgot the PIN.** Another administrator can change it in the list of users. If there is none, open **Mi espacio**, choose **He olvidado el PIN de administrador** and use the recovery code. The app then shows a new code, and the old one stops working.

**An employee forgot the PIN.** An administrator changes it in the list of users.

## Development

### Requirements

- Node.js `^20.19.0 || >=22.12.0` and pnpm
- Rust 1.92 or later, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system
- Docker, only to build the Linux package

No environment variables or external services are needed.

### Install and run

```bash
pnpm install
pnpm tauri dev
```

In development on Windows, the data is in `%LOCALAPPDATA%\es.controlhorario.app\`.

### Commands

| Command | Description |
| --- | --- |
| `pnpm tauri dev` | Open the app with live reload |
| `pnpm tauri build --no-bundle` | Build the app for this computer, without an installer |
| `pnpm build` | Check the types and build the interface |
| `pnpm lint` | Run ESLint |
| `bash .claude/hooks/check.sh` | Run every check |
| `bash packaging/linux/package.sh` | Test and build the Linux package |

### Build the Linux package

```bash
bash packaging/linux/package.sh
```

It runs every check, builds the `.deb` in Docker, installs it on a clean Ubuntu 24.04 and uses the app there with no network. It also updates, removes and reinstalls the package to check that the data stays. The result is in `release/`, with a `pruebas` folder to measure the app on the real PC. The script deletes the previous contents of that folder.

## Quality and tests

- `bash .claude/hooks/check.sh` runs the interface build, ESLint, `cargo fmt --check`, `clippy` and `cargo test`. It must pass before every commit.
- The tests are in Rust and use a simulated clock and a temporary database. The interface has no test runner.
- `src-tauri/tests/permissions.rs` calls every command as four different callers, to check that nobody reaches another person's data.
- GitHub Actions runs the same checks on Ubuntu 24.04 for pull requests to `dev` and `main`, and leaves the `.deb` as a download.

## Project structure

```text
docs/                  Design, phase plan and evidence (in Spanish)
packaging/linux/       Linux package build and keyboard walkthrough
src/                   React interface
  pages/               One component per screen
  components/          Components by feature, and shadcn/ui primitives in ui/
  hooks/ stores/       Clock, inactivity and session state
  lib/api.ts           The only file that calls Rust
  lib/bindings/        Types generated from Rust; do not edit
src-tauri/             Rust app
  src/commands/        Commands and their access level
  src/domain/          Business rules and their tests
  src/db/              Connection and migrations
  tests/               Integration tests
  examples/seed.rs     Made-up data (20 people, 4 years) and performance measurements
```

## Contributing

1. Create a branch from `dev` and open a pull request to `dev`. Never commit directly to `main`; it is reached by pull request from `dev`.
2. Run `bash .claude/hooks/check.sh` before each commit.
3. Write commit messages in English with Conventional Commits: `type(scope): imperative summary`.
4. Do not edit a migration that has been published. Add a new one.

## License

Released under the [MIT License](LICENSE).
