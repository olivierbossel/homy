# syntax=docker/dockerfile:1.7
# Homy: API server + web app in one image. Multi-arch:
#   docker buildx build --platform linux/amd64,linux/arm64 -t homy .

# ---- web app ---------------------------------------------------------------
FROM node:24-bookworm-slim AS web
WORKDIR /src
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml tsconfig.base.json ./
COPY apps/homy/package.json apps/homy/
COPY packages/api-client/package.json packages/api-client/
COPY packages/core/package.json packages/core/
RUN --mount=type=cache,id=pnpm,target=/root/.local/share/pnpm/store \
    pnpm install --frozen-lockfile --filter @homy/app...
COPY packages packages
COPY apps/homy apps/homy
RUN pnpm --filter @homy/app exec vite build

# ---- server ----------------------------------------------------------------
FROM rust:1-bookworm AS server
WORKDIR /src
COPY deploy/onnxruntime.env /onnx/deploy/
COPY scripts/fetch-onnxruntime.sh /onnx/scripts/
RUN /onnx/scripts/fetch-onnxruntime.sh "$(uname -m)-unknown-linux-gnu" /onnx/libonnxruntime.so
COPY server ./
# Shown in the logs, to know which code ran.
ARG HOMY_COMMIT=unknown
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=homy-target,target=/src/target \
    HOMY_ONNXRUNTIME_LIB=/onnx/libonnxruntime.so HOMY_COMMIT=$HOMY_COMMIT \
    cargo build --release --locked -p homy-api --bin homy-server --features bundled-onnx \
 && cp target/release/homy-server /homy-server

# ---- runtime ---------------------------------------------------------------
# Debian 13: llama.cpp's arm64 build, which Homy downloads for language models, needs glibc 2.38.
FROM debian:trixie-slim
# libheif-examples: heif-convert, to show iPhone (HEIC) photos. ffmpeg: video posters, and
# H.264 copies of HEVC videos and Live Photos for browsers that can't play HEVC. poppler-utils:
# pdftoppm, to read scanned PDFs with a local OCR model. postgresql-client-17: pg_dump, for the
# database backup Homy makes before an update changes the database. libgomp1, and libvulkan1 with
# mesa-vulkan-drivers for graphics cards: llama.cpp, which runs language models.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates tzdata libheif-examples ffmpeg \
    poppler-utils postgresql-common libgomp1 libvulkan1 mesa-vulkan-drivers \
 && /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y \
 && apt-get install -y --no-install-recommends postgresql-client-17 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /data homy \
 && mkdir -p /data && chown homy /data
COPY --from=server /homy-server /usr/local/bin/homy-server
COPY --from=web /src/apps/homy/dist /app/web
# Not served: to read the stack of a crash in the app (docs/debugging.md).
COPY --from=web /src/apps/homy/dist-maps /app/source-maps
ENV HOMY_BIND=0.0.0.0:8787 \
    HOMY_DATA_DIR=/data \
    HOMY_WEB_DIR=/app/web \
    HOMY_PG_BIN=/usr/lib/postgresql/17/bin \
    RUST_LOG=info
USER homy
VOLUME /data
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD ["homy-server", "healthcheck"]
ENTRYPOINT ["homy-server"]
