<div align="center">

# 🏋️ FitMentor

**AI-powered fitness coach built for Indian beginners** — personalized workouts,
affordable Indian meal plans, daily habit tracking and an AI coach chat.
Ships as a **PWA** with an installable **Android APK**.

[![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?logo=typescript&logoColor=white&style=flat-square)](https://www.typescriptlang.org/)
[![React](https://img.shields.io/badge/React-61DAFB?logo=react&logoColor=black&style=flat-square)](https://react.dev/)
[![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white&style=flat-square)](https://www.rust-lang.org/)
[![Redis](https://img.shields.io/badge/Redis-FF4438?logo=redis&logoColor=white&style=flat-square)](https://redis.io/)
[![Docker](https://img.shields.io/badge/Docker-2496ED?logo=docker&logoColor=white&style=flat-square)](https://www.docker.com/)

[**Live →**](https://fitmentor-ey9.pages.dev) · [**Architecture →**](docs/ARCHITECTURE.md)

</div>

---

## ✨ Features

- **Personalized workout plans** — built around equipment, schedule and experience level
- **Affordable Indian meal plans** — real grocery lists, real rupee budgets, regional food
- **Daily habit tracking** — streaks, check-ins and progress you can actually see
- **AI coach** — profile-aware chat with quota controls (request/response over HTTPS)
- **PWA + Android APK** — installable on any phone; APK built via Capacitor in CI
- **Payments** — subscription flows via Polar.sh
- **Community** — server backend exists; UI is coming soon

## 🏗️ Architecture

A polyglot monorepo — right tool for each job, one `docker-compose up` to run it all.

```
FitMentor/
├── apps/
│   ├── web/        # TanStack Start · Vite · React — PWA + Capacitor APK
│   ├── mobile/     # React Native app (prototype — not wired to the API yet)
│   ├── api/        # REST API (Rust · Axum · SQLx)
│   └── ws/         # Gleam gateway — community API, ingest, realtime events
├── microservices/
│   └── daily-planner/   # AI plan-generation service
├── packages/
│   └── shared/     # shared types & contracts
├── docs/
│   └── ARCHITECTURE.md   # schemas, endpoints, flows (partially stale)
└── docker-compose.yml
```

**Stack:** Rust (Axum, SQLx) · TypeScript (React, TanStack Start) · Gleam · Redis · PostgreSQL

## 🚀 Quickstart

```bash
git clone https://github.com/Saptarshi2006/FitMentor.git
cd FitMentor
cp .env.example .env        # fill in your keys
docker compose up           # builds and runs the whole system
```

Individual apps (install deps once from the repo root — it's an npm workspaces monorepo):

```bash
npm install                              # root — installs all workspaces
cd apps/web && npm run dev               # PWA  → localhost
cd apps/api && cargo run                 # REST → api port
```

## 📚 Docs

| Doc | What's inside |
|---|---|
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Service topology, DB schemas, Redis structures, auth, REST spec, WebSocket protocol, payment & AI-coach flows |

## 🚀 Production deployment

**Primary path (current): AWS EC2 + Docker Compose + Cloudflare Pages.**

- **Web** deploys to Cloudflare Pages from `apps/web/dist` (CI does this on every push to `main`). Configure `APP_URL`, `API_URL`, `API_SHARED_SECRET`, `SESSION_SECRET`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, plus the KV session binding and Workers AI binding. Add `APP_URL/auth/google/callback` to the Google OAuth client’s authorized redirect URIs.
- **Backend** (API + Gleam WS + daily planner + Postgres + Redis + Caddy) runs on EC2. One-shot: `bash deploy/ec2-deploy.sh` on the instance (installs Docker, adds swap, pulls the repo, installs `deploy/env.prod` as `.env`, builds and starts everything, waits for `https://40-192-40-60.sslip.io/v1/health`). Manual path: copy `docker-compose.prod.yml.example` → `docker-compose.prod.yml`, `cp deploy/env.prod .env`, then `docker compose -f docker-compose.prod.yml up -d --build`. Caddy terminates TLS; only :80/:443 are public. `deploy/env.prod` is gitignored and carries the rotated `API_SHARED_SECRET` (kept in sync with the Pages secret).
- **APK**: the `Build Android APK` workflow wraps the PWA with Capacitor and uploads `FitMentor-APK` as an artifact.

Fly.io configs (`apps/api/fly.toml`, `apps/ws/fly.toml`, `infra/redis/fly.toml`) exist as an alternative target; Fly machines and managed data services are billable — check pricing before enabling.

## 🗄️ Data layer

- **PostgreSQL** — relational core (users, plans, subscriptions)
- **Redis** — sessions, rate limits, realtime state
- **Axum + SQLx** — compile-checked queries, no ORM magic

---

<div align="center">

Built with ❤️ by [Saptarshi Mukherjee](https://github.com/Saptarshi2006)

</div>
