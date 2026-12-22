## 1. Server
- [x] 1.1 Serve the web app (`HOMY_WEB_DIR`) with SPA fallback and cache headers; `healthcheck` subcommand

## 2. Image & deploy
- [x] 2.1 Dockerfile, .dockerignore; web app defaults to its own origin
- [x] 2.2 deploy/compose.yml (+ ollama, https profiles), .env.example, Caddyfile
- [x] 2.3 backup.sh / restore.sh
- [x] 2.4 GitHub Actions multi-arch build

## 3. Docs
- [x] 3.1 docs/self-hosting.md, README

## 4. Verification
- [x] 4.1 Build the image, run the compose stack, register, back up, restore
