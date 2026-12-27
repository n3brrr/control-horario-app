# Builds and tests the Linux Mint 22 installer. Mint 22 is based on Ubuntu 24.04.
# Run it with package.sh.
FROM ubuntu:24.04 AS source
ENV DEBIAN_FRONTEND=noninteractive PATH=/root/.cargo/bin:/usr/local/bin:/usr/bin:/bin CI=true
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl file libwebkit2gtk-4.1-dev librsvg2-dev pkg-config xdg-utils
COPY --from=node:24-bookworm-slim /usr/local /usr/local
RUN npm install --global pnpm@12.6.0 \
 && curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 -c clippy,rustfmt

WORKDIR /app
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY index.html vite.config.ts tsconfig*.json ./
COPY public public
COPY src src
COPY src-tauri src-tauri
RUN pnpm build

# Docker reuses files by content and keeps old dates, but Cargo looks at dates: without
# this, going back to earlier code would ship the later build. Dependencies stay cached.
RUN printf '#!/bin/sh\nfind /app/src-tauri -path /app/src-tauri/target -prune -o -type f -exec touch {} +\n' \
    >/usr/local/bin/fresh && chmod +x /usr/local/bin/fresh

# "test" and "bundle" run at the same time. "build" needs both to pass.
FROM source AS test
RUN --mount=type=cache,target=/root/.cargo/registry --mount=type=cache,target=/app/src-tauri/target \
    fresh && cd src-tauri && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked && touch /passed

FROM source AS bundle
RUN --mount=type=cache,target=/root/.cargo/registry --mount=type=cache,target=/app/src-tauri/target \
    fresh && rm -rf src-tauri/target/release/bundle && pnpm tauri build --bundles deb \
 && (cd src-tauri && cargo build --locked --release --example seed --features tauri/custom-protocol) \
 && mkdir -p /out/pruebas && cp src-tauri/target/release/bundle/deb/*.deb /out/ \
 && cp src-tauri/target/release/examples/seed /out/pruebas/

FROM scratch AS build
COPY --from=test /passed /passed
COPY --from=bundle /out /out

# Clean system: only the package and a virtual screen, no build tools.
FROM ubuntu:24.04 AS clean
ENV DEBIAN_FRONTEND=noninteractive
COPY --from=build /out /out
RUN apt-get update && apt-get install -y --no-install-recommends /out/*.deb \
 && apt-get install -y --no-install-recommends dbus-x11 fonts-dejavu-core imagemagick openbox sqlite3 wmctrl xdotool xvfb \
 && useradd --create-home fichaje
COPY packaging/linux/months.sh packaging/linux/screen.sh packaging/linux/smoke.sh packaging/linux/this-pc.sh packaging/linux/update.sh /
USER fichaje
CMD ["bash", "/smoke.sh"]

FROM scratch AS package
COPY --from=build /out /
