# Rust compiler with the checks used in development. Also the base of the release build.
FROM rust:1.99-bookworm AS toolchain
RUN rustup component add clippy rustfmt

FROM toolchain AS server
WORKDIR /src/server
COPY server/Cargo.toml server/Cargo.lock ./
# Compiles the libraries first, so a change in our code does not compile them again.
RUN mkdir src && echo "fn main() {}" > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked && rm -r src
COPY server/ ./
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM node:24-bookworm-slim AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY api/ ../api/
COPY web/ ./
RUN npm run build

FROM debian:bookworm-slim
RUN useradd --uid 1000 --no-create-home budget && install -d -o budget -g budget -m 700 /data
COPY --from=server /src/server/target/release/budget /usr/local/bin/budget
COPY --from=web /src/web/dist /app/web
ENV BUDGET_DATA_DIR=/data BUDGET_WEB_DIR=/app/web
USER budget
VOLUME /data
EXPOSE 8443
ENTRYPOINT ["budget"]
