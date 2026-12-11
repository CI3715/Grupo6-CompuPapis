# server/Dockerfile: construye y empaqueta el servidor HTTP de Cuentas Claras en una imagen ligera

# Compila el binario de producción con Rust compatible con la edición 2024 y Debian Bookworm
FROM rust:1.90-slim-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src

RUN cargo build --release

# Crea la imagen final ligera con certificados raíz para validar TLS hacia Neon
FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/server /usr/local/bin/server

ENV HOST=0.0.0.0

EXPOSE 8000

ENTRYPOINT ["/usr/local/bin/server"]
