# Architecture & Règles — Ketsuna V1

- **Backend** : Rust (`axum`, `tokio`, `sqlx` SQLite WAL). Toute la logique métier (frontières, énergie, cooldowns, boucliers, Boss, paiements) est strictement côté serveur pour garantir la compatibilité avec la future V2 Flutter.
- **SQLx** : Utiliser uniquement des requêtes runtime (`sqlx::query` / `sqlx::query_as`) sans macros compile-time pour permettre le build Docker sans base existante.
- **Frontend** : React + Vite + TypeScript + Tailwind CSS v4 + HTML5 Canvas. Utiliser des chemins relatifs (`/api/...` et `/ws`) pour fonctionner indifféremment en dev local, Docker Compose et production derrière Cloudflare.
- **Déploiement** : `docker compose up -d` doit fonctionner immédiatement sans configuration manuelle grâce aux valeurs par défaut.
