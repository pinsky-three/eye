# syntax=docker/dockerfile:1
ARG RUST_IMAGE=rust:1.100.0-bookworm

FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS controls
WORKDIR /src/web
COPY web/package*.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
COPY assets/fonts/Inter-Regular.ttf /src/assets/fonts/Inter-Regular.ttf
RUN npm run build

# The browser artifacts are identical for every Linux server architecture.
FROM --platform=$BUILDPLATFORM ${RUST_IMAGE} AS browser
WORKDIR /src
ENV CARGO_BUILD_JOBS=4
RUN rustup target add wasm32-unknown-unknown
COPY Cargo.lock ./
RUN version="$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/, "", $3); print $3; exit}' Cargo.lock)" && \
    cargo install --locked wasm-bindgen-cli --version "=${version}"
COPY Cargo.toml ./
COPY server/ server/
COPY assets/ assets/
COPY src/ src/
COPY scripts/build-web.sh scripts/build-web.sh
RUN sh scripts/build-web.sh --wasm-only && mv target/eye-web /bundles && rm -rf target

FROM --platform=$BUILDPLATFORM ${RUST_IMAGE} AS server
ARG BUILDARCH TARGETARCH
WORKDIR /src
# Run rustc natively, including when building an amd64 release on Apple Silicon.
RUN case "$TARGETARCH" in \
        amd64) arch=x86_64 ;; arm64) arch=aarch64 ;; *) exit 1 ;; \
    esac && \
    echo "${arch}-unknown-linux-gnu" > /rust-target && \
    if [ "$TARGETARCH" != "$BUILDARCH" ]; then \
        rustup target add "$(cat /rust-target)" && apt-get update && \
        apt-get install -y --no-install-recommends \
            "gcc-$(echo "$arch" | tr _ -)-linux-gnu" "libc6-dev-${TARGETARCH}-cross"; \
    fi
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
COPY Cargo.toml Cargo.lock ./
COPY src/main.rs src/main.rs
COPY server/ server/
RUN target="$(cat /rust-target)" && cargo build --locked --release -p eye-server --target "$target" && \
    mv "target/$target/release/eye-server" /eye-server && rm -rf /src/target

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
ENV PORT=8080 EYE_WASM_DIR=/app/wasm EYE_DATA_DIR=/app/data
COPY --from=server /eye-server /app/eye-server
COPY --from=browser /bundles /app/wasm
COPY --from=controls /src/target/eye-web/ui /app/wasm/ui
COPY data/portfolio.csv /app/data/portfolio.csv
COPY data/prices/*.csv /app/data/prices/
COPY data/events/*.csv /app/data/events/
COPY assets/fonts/Inter-LICENSE /app/licenses/Inter-LICENSE
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/app/eye-server"]
