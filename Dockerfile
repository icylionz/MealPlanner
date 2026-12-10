FROM docker.io/library/rust:1-bookworm AS build
WORKDIR /src
# Cache dependencies: build once with stub sources, then with the real ones.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin && echo 'fn main() {}' > src/main.rs && echo 'fn main() {}' > src/bin/seed_foods.rs \
 && touch src/lib.rs && cargo build --release --locked && rm -rf src
COPY . .
RUN touch src/main.rs src/lib.rs src/bin/seed_foods.rs && cargo build --release --locked

FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
 && useradd --system --no-create-home app
WORKDIR /app
COPY --from=build /src/target/release/server /src/target/release/seed-foods ./
USER app
EXPOSE 8080
CMD ["./server"]
