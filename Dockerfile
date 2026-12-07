FROM rust:1.94-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src/ ./src/
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --create-home --shell /usr/sbin/nologin puzzle
COPY --from=builder /build/target/release/puzzlebox /usr/local/bin/puzzlebox
COPY entrypoint.sh makesamples.sh /usr/local/bin/
USER puzzle
WORKDIR /home/puzzle
VOLUME ["/home/puzzle/samples"]
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
LABEL org.opencontainers.image.authors="slash5toaster@gmail.com" \
      org.opencontainers.image.vendor=slash5toaster \
      org.opencontainers.image.ref.name=puzzlebox \
      org.opencontainers.image.version=1.1.0
