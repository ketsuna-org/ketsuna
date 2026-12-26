# Stage 1: Build Frontend
FROM node:22-alpine AS frontend-builder
WORKDIR /app/frontend
COPY frontend/package.json frontend/package-lock.json* ./
RUN npm install
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Backend
FROM rust:1-bookworm AS backend-builder
WORKDIR /app/backend
COPY backend/Cargo.toml backend/Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release || true
COPY backend/migrations ./migrations
COPY backend/src ./src
RUN touch src/main.rs && cargo build --release

# Stage 3: Single Runtime Image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
RUN mkdir -p /data /app/public
COPY --from=backend-builder /app/backend/target/release/ketsuna-backend /usr/local/bin/ketsuna-backend
COPY --from=frontend-builder /app/frontend/dist /app/public
ENV STATIC_DIR=/app/public
EXPOSE 8080
CMD ["ketsuna-backend"]
