# Rust compiler with the checks used in development. Also the base of the release build. It runs on
# the processor of this computer, also when the image is for another one.
FROM --platform=$BUILDPLATFORM rust:1.99-bookworm AS toolchain
RUN rustup component add clippy rustfmt

FROM toolchain AS server
ARG BUILDARCH TARGETARCH
RUN case "$BUILDARCH-$TARGETARCH" in \
        amd64-arm64) name=aarch64-linux-gnu; rust=aarch64-unknown-linux-gnu ;; \
        arm64-amd64) name=x86-64-linux-gnu; rust=x86_64-unknown-linux-gnu ;; \
        *) rust=$(rustc -vV | sed -n 's/^host: //p') ;; \
    esac \
    && printf '[build]\ntarget = "%s"\ntarget-dir = "/target"\n' "$rust" > "$CARGO_HOME/config.toml" \
    && ln -s "/target/$rust/release/budget" /budget \
    && if [ -n "$name" ]; then \
        apt-get update && apt-get install -y --no-install-recommends "g++-$name" \
        && rm -rf /var/lib/apt/lists/* && rustup target add "$rust" \
        && printf '[target.%s]\nlinker = "%s-gcc"\n' "$rust" "$(echo $name | sed 's/^x86-64/x86_64/')" >> "$CARGO_HOME/config.toml"; \
    fi
WORKDIR /src/server
COPY server/Cargo.toml server/Cargo.lock ./
# Compiles the libraries first, so a change in our code does not compile them again.
RUN mkdir src && echo "fn main() {}" > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked && rm -r src
COPY server/ ./
RUN touch src/main.rs src/lib.rs && cargo build --release --locked && cp -L /budget /usr/local/bin/budget

FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS web
WORKDIR /src/web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY api/ ../api/
COPY web/ ./
RUN npm run build

FROM debian:bookworm-slim
LABEL org.opencontainers.image.title="BudgetApp" \
    org.opencontainers.image.description="A budget for your household that stays at home" \
    org.opencontainers.image.source="https://github.com/dvsmir/BudgetApp" \
    org.opencontainers.image.licenses="MIT"
RUN useradd --uid 1000 --no-create-home budget && install -d -o budget -g budget -m 700 /data
COPY --from=server /usr/local/bin/budget /usr/local/bin/budget
COPY --from=web /src/web/dist /app/web
ENV BUDGET_DATA_DIR=/data BUDGET_WEB_DIR=/app/web
USER budget
VOLUME /data
EXPOSE 8443
ENTRYPOINT ["budget"]
