# Ketsuna (`ketsuna.com`) — V1

<p align="center">
  <img src="docs/preview.jpg" alt="Ketsuna preview" width="100%" />
</p>

Micro-wargame territorial en temps réel sur navigateur (mobile-first), inspiré de **Pixel War** et **Call of War**.

## Démarrage rapide (Docker Compose)

Aucune configuration préalable requise :

```bash
docker compose up -d
```

L'application est immédiatement accessible sur **http://localhost:8080** (configurable via `APP_PORT`).
En mode par défaut :
- **Turnstile** est bypassé (`DEV_BYPASS_TURNSTILE=true`).
- **Stripe** fonctionne en mode simulateur local si `STRIPE_SECRET_KEY` est vide.
- **Rewarded Ads** bascule automatiquement sur la Carte Sponsor 10s si AppLixir/H5 ne sont pas configurés.

Pour personnaliser en production, copiez `.env.example` vers `.env`.

## Développement local

### Backend (Rust / Axum)
```bash
cd backend
cargo run
```
Écoute sur `http://127.0.0.1:8080`.

### Frontend (React / Vite / TypeScript)
```bash
cd frontend
npm install
npm run dev
```
Écoute sur `http://localhost:5173` avec proxy automatique `/api` et `/ws` vers `127.0.0.1:8080`.

## Tests
```bash
cd backend && cargo test
cd frontend && npm run build
```

## Endpoint MoneyMaker
`GET /api/internal/metrics` avec header `Authorization: Bearer <MONEYMAKER_METRICS_TOKEN>`.
