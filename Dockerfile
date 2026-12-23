# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183

# The builder runs natively on the build machine and cross-compiles a static musl binary for the
# target platform. No dependency compiles C code, so Rust's bundled linker is all that is needed.
FROM --platform=$BUILDPLATFORM docker.io/library/rust:1.100-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS builder

ARG TARGETARCH
WORKDIR /src

RUN case "$TARGETARCH" in \
        amd64) target=x86_64-unknown-linux-musl ;; \
        arm64) target=aarch64-unknown-linux-musl ;; \
        *) echo "Unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
    && echo "$target" > /target \
    && rustup target add "$target"

# Embeds the dependency list in the binary, so that SBOM generators and scanners can see the
# crates it was built from.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo install --locked cargo-auditable@0.7.8

ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld

# rust-toolchain.toml is not copied: the image already provides the pinned Rust version, and the
# file would make rustup download additional components.
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY tests ./tests

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,sharing=locked \
    target="$(cat /target)" \
    && cargo auditable build --release --locked --target "$target" \
    && cp "target/$target/release/rekordcrate" /rekordcrate

FROM gcr.io/distroless/static-debian13:nonroot@sha256:8ce6dd87e9823c5b48dcfb2c8604714ccb351ce59607327bcc4957448da279b5

COPY --from=builder /rekordcrate /usr/local/bin/rekordcrate

# Fail the build instead of production if the binary cannot run on this base.
RUN ["/usr/local/bin/rekordcrate", "--version"]

# Mount the files to inspect here, so that they can be passed as relative paths.
WORKDIR /data
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/rekordcrate"]
CMD ["--help"]
