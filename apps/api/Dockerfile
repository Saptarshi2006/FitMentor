FROM rust:1.89-slim AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY apps/api/Cargo.toml apps/api/Cargo.lock ./
# Create dummy src to cache dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release 2>/dev/null || true
RUN rm -rf src

COPY apps/api/src ./src
COPY apps/api/migrations ./migrations
RUN touch src/main.rs && cargo build --release

FROM python:3.12-slim

RUN apt-get update && apt-get install -y libssl3 ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/fitmentor-api /usr/local/bin/
COPY microservices/daily-planner/requirements.txt /app/planner-requirements.txt
RUN pip install --no-cache-dir -r /app/planner-requirements.txt
COPY microservices/daily-planner/main.py /app/planner.py
COPY apps/api/start.sh /app/start.sh
RUN chmod +x /app/start.sh

EXPOSE 3000
CMD ["/app/start.sh"]
