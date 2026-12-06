# syntax=docker/dockerfile:1
ARG RUST_IMAGE=rust:1.100.0-bookworm

# The browser artifacts are identical for every Linux server architecture.
FROM --platform=$BUILDPLATFORM ${RUST_IMAGE} AS browser
WORKDIR /src
ENV CARGO_BUILD_JOBS=4
RUN rustup target add wasm32-unknown-unknown
COPY Cargo.lock ./
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    version="$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/, "", $3); print $3; exit}' Cargo.lock)" && \
    cargo install --locked wasm-bindgen-cli --version "=${version}"
COPY Cargo.toml ./
COPY server/ server/
COPY assets/ assets/
COPY src/ src/
COPY scripts/build-web.sh scripts/build-web.sh
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=eye-wasm-target,sharing=locked \
    sh scripts/build-web.sh && cp -R target/eye-web /bundles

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
COPY web/ web/
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=eye-server-${TARGETARCH},sharing=locked \
    target="$(cat /rust-target)" && cargo build --locked --release -p eye-server --target "$target" && \
    cp "target/$target/release/eye-server" /eye-server

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
ENV PORT=8080 EYE_WASM_DIR=/app/wasm EYE_DATA_DIR=/app/data
COPY --from=server /eye-server /app/eye-server
COPY --from=browser /bundles /app/wasm
COPY data/portfolio.csv /app/data/portfolio.csv
COPY data/prices/*.csv /app/data/prices/
COPY assets/fonts/Inter-LICENSE /app/licenses/Inter-LICENSE
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/app/eye-server"]
