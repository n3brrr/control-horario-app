---
name: verify
description: Use the Control Horario app as a real person would, installed on a clean Linux system with made-up data, to check that a change works. Use after changing a screen, a command or a rule that people notice, before opening the PR.
---

# Verify Control Horario

Tests passing is not enough: use the app. The interface has no test runner, so this is the only check of the screens.

## Start

Docker must be running. From the root of the repo:

```bash
docker build -f packaging/linux/Dockerfile --target clean -t control-horario-prueba .
```

It builds the `.deb` of the working tree, runs the Rust tests on Linux and installs the package on a clean Ubuntu 24.04. It does not touch `release/`; `package.sh` deletes that folder.

Then run the journeys, with no network. In Git Bash:

```bash
shots="$(mktemp -d)"; chmod 777 "$shots"
MSYS_NO_PATHCONV=1 docker run --rm --network none -v "$(cygpath -m "$shots"):/shots" \
  control-horario-prueba bash /smoke.sh 1366x768
```

- Ready when it prints `ok:` lines. Any `FAILED:` line is a failure, and the exit code is 1.
- The data lives inside the container and is made up. The PINs are in the scripts.

## Journeys

Always run the first one, plus those the change touches.

1. **Main walkthrough** (`/smoke.sh`): first start, a full day of punches, requests and approvals, shifts, exports, copies and recovery. Expected: every line says `ok:`.
2. **Monthly review and alerts** (`/months.sh`): the notice when punching, a person who does not agree, the answer and the PDF.
3. **This PC** (`/this-pc.sh`): full screen, a second window, automatic start.
4. **Update** (`/update.sh`, with `--user root`): updating, removing and reinstalling keep the data.

If the change adds something these scripts do not reach, add the steps to the matching script. `packaging/linux/screen.sh` has the helpers (`keys`, `write`, `expect`, `shot`).

## Odd cases

Try at least one: the same punch twice, an empty list, a request cancelled half way, a night shift, the wrong person.

## Evidence

Open the screenshots in the folder and look at them: `ok:` lines check the data, not how the screen looks. In the PR, put the screenshot of what changed and the count of `ok:` lines. Say what failed and what was not tested. The real PC is always untested from here.

## Stop

- The container removes itself. Delete the folder of screenshots when the PR has them.
- Stop Docker only if you started it.

## Gotchas

- `pnpm tauri dev` on Windows opens the data in `%LOCALAPPDATA%\es.controlhorario.app\`, which may be in use, and draws with another engine. Do not verify there without asking.
- The menu positions in the scripts count presses of Tab. A new button moves them.
