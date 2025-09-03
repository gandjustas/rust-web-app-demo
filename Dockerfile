FROM rust AS builder
RUN apt-get install -y libssl-dev pkg-config
RUN rustup target add x86_64-unknown-linux-musl

WORKDIR /usr/src/app
COPY Cargo.toml Cargo.lock ./
COPY src/main.rs src
RUN cargo update
COPY . .
ENV OPENSSL_DIR=/usr/local/openssl
RUN cargo build --target x86_64-unknown-linux-musl --release

FROM alpine
COPY --from=builder /usr/src/app/target/x86_64-unknown-linux-musl/release/* /usr/local/bin/
COPY public public

ENV RUST_LOG=trace

EXPOSE 80
CMD ["rust-web-app"]