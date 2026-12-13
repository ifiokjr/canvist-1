# canvist on LeptosKit Cloud

canvist's hosted services run on [LeptosKit Cloud](https://cloud.leptoskit.dev) under the `canvist` organization as three independently deployed projects composed in [`leptoskit.workspace.toml`](../../../leptoskit.workspace.toml), each with `staging` and `production` environments:

| Workspace app | Directory            | LeptosKit Cloud project | Processes                                              | Production domain       |
| ------------- | -------------------- | ----------------------- | ------------------------------------------------------ | ----------------------- |
| `cloud`       | `services/cloud`     | `canvist-cloud`         | `app` (`sync`, 1 replica) + `convert` (1–4 replicas)   | `cloud.canvist.dev`     |
| `dictation`   | `services/dictation` | `canvist-dictation`     | `app` (`canvist-dictation`, 1–4 replicas)              | `dictation.canvist.dev` |
| `website`     | `website`            | `canvist-website`       | `app` (`canvist-website` LeptosKit SSR + islands, 1–3) | `canvist.dev`           |

Validate the entire workspace manifest and check for project or custom-domain collisions across apps before deploying:

```sh
lk workspace check
lk workspace explain
```

## Architecture & process topology

### `canvist-cloud` (`services/cloud/leptoskit.toml`)

- **Shared image, split roles:** Both `app` (Sync) and `[services.convert]` (Convert) build from the single multi-stage image at `services/cloud/Dockerfile` with build context `../..` (the repository root). Root `.leptoskitignore` trims non-cloud platform trees, build outputs, and signing/keystore files from uploaded source archives.
- **Routing:** `app` answers `/` (including `/v1/sync`, `/v1/hocuspocus`, `/v1/tokens`, `/v1/documents`, `/v1/webhook`, `/v1/usage`, `/v1/events`, `/v1/stripe/webhook`, `/v1/billing/*`, and `/v1/admin/*`). `[services.convert]` declares `public = true` and `routes = ["/v1/convert"]` so LeptosKit Cloud's ingress routes document conversion traffic straight to the horizontally scaled Convert replicas on the same origin.
- **Role scoping:** Set `CANVIST_ROLE=sync` as an environment variable (`lk cloud var set CANVIST_ROLE sync`). `[services.convert.env]` overrides `CANVIST_ROLE = "convert"` on the companion service. Only the Sync role starts the room flush loop and Stripe usage reporter, so environment-wide secrets do not spawn duplicate reporters on Convert replicas.
- **Single-replica Sync:** `app` runs `min = 1, max = 1` in production because active Yjs rooms stay in process memory until cross-instance fan-out exists. Scale vertically (`size = "m"` → `"l"` → `"xl"`) rather than adding replicas.
- **Managed Postgres with TLS and pool caps:** `[db] dialect = "postgres"` provisions a managed Postgres database (`[cloud.database] size = "shared", backups = "daily"`), and `[services.convert]` sets `share_database = true` and `pool = 4` so both Sync and Convert share one `DATABASE_URL` secret while respecting the cluster's connection budget via `LEPTOSKIT_DB_MAX_CONNECTIONS`. `PgStore` uses `tokio-postgres-rustls` whenever `sslmode` is not `disable`, trusting webpki roots, system roots, and any private CloudNativePG CA passed through `PGSSLROOTCERT` or `sslrootcert=`.
- **Health probes & graceful shutdown:** Built on `leptoskit_axum` (`Readiness`, `GracefulShutdown`, `serve_listener_with`, `shutdown_signal`). `/healthz` returns `200 ok` with `Cache-Control: no-store`. `/readyz` returns `200 {"ready":true,"failing":[]}` when ready and `503 {"ready":false,"failing":[...]}` when shutting down or when Postgres cannot be reached. On `SIGTERM`, readiness fails immediately for `GracefulShutdown::DEFAULT_DRAIN_DELAY` (5 seconds) so ingress stops routing traffic before WebSockets close with `1012`, rooms flush and compact, and queued webhooks/Stripe usage drain.

### `canvist-dictation` (`services/dictation/leptoskit.toml`)

- Builds from `services/dictation/Dockerfile` with context `../..`.
- Exposes `GET /v1/dictation`, `GET /healthz`, and `GET /readyz` via `leptoskit_axum::Readiness` and `serve_listener_with`.
- Stateless WebSocket relay; scales horizontally (`min = 1, max = 4` in production; sleeps when idle in staging).

### `canvist-website` (`website/leptoskit.toml`)

- Pure-Rust LeptosKit `0.5.0` application (`crates` workspace member `canvist_website`) built from `website/Dockerfile` with context `..` using `lk build --release --platform web` — zero Astro, Deno, Node, or Caddy layers.
- Runs `/usr/local/bin/canvist-website` on `gcr.io/distroless/cc-debian13:nonroot` as numeric UID/GID `65532:65532` (satisfying Kubernetes PodSecurity `runAsNonRoot: true` and `readOnlyRootFilesystem: true`).
- Renders every marketing page, `/pricing`, `/services/*`, `/changelog`, `/playground`, `/admin`, `/docs/**` (via `leptoskit_docs` with Arborium syntax highlighting, `/docs/search-index.json`, `/llms.txt`, `/llms-full.txt`, and `/sitemap.xml`), and 404 nearest-route recovery from memory, and hydrates interactive `wasm32` islands (including native `canvist_headless` + `canvist_layout` Canvas2D editors and live multi-peer CRDT sync) from precompressed `/pkg/*`.
- Exposes `/healthz` and `/readyz` with `Cache-Control: no-store` and 5-second graceful drain via `leptoskit_axum`.
- Reverse-proxies `/v1/events`, `/v1/admin`, and `/v1/admin/*` in Rust (`reqwest` + Axum) to `CANVIST_CLOUD_URL` (e.g. `https://cloud.canvist.dev` in production or `https://staging-canvist-cloud-canvist.apps.leptoskit.dev` in staging), rewriting `Host` and forwarding cookies and `X-Forwarded-For` so admin sessions remain first-party on `canvist.dev`.

## First-time provisioning & secrets

Secrets live only in LeptosKit Cloud (sealed per environment) or in local Monosecret providers (`services/cloud/monosecret.toml`, `services/dictation/monosecret.toml`) — never in the repository.

1. **Authenticate and create projects** (once per project, from each app directory):

   ```sh
   lk cloud login
   (cd services/cloud     && lk cloud launch -e staging --yes && lk cloud env create production)
   (cd services/dictation && lk cloud launch -e staging --yes && lk cloud env create production)
   (cd website            && lk cloud launch -e staging --yes && lk cloud env create production)
   ```

2. **Set variables and secrets for `canvist-cloud`** (repeat with `-e production`):

   ```sh
   cd services/cloud
   lk cloud var set CANVIST_ROLE sync -e staging
   lk cloud var set CANVIST_ADMIN_EMAILS "owner@canvist.dev" -e staging
   lk cloud var set CANVIST_ADMIN_URL "https://staging-canvist-website-canvist.apps.leptoskit.dev/admin" -e staging
   lk cloud var set CANVIST_MAIL_FROM "canvist <admin@canvist.dev>" -e staging

   openssl rand -hex 32 | lk cloud secret set CANVIST_TOKEN_SECRET -e staging
   openssl rand -hex 32 | lk cloud secret set CANVIST_ADMIN_TOKEN -e staging
   # Optional for email admin sign-in and staging Stripe test-mode billing:
   printf '%s' "$RESEND_API_KEY" | lk cloud secret set RESEND_API_KEY -e staging
   printf '%s' "$STRIPE_SECRET_KEY" | lk cloud secret set STRIPE_SECRET_KEY -e staging
   ```

   `DATABASE_URL` and `LEPTOSKIT_DB_MAX_CONNECTIONS` are injected automatically by LeptosKit Cloud.

3. **Set variables and secrets for `canvist-dictation`**:

   ```sh
   cd services/dictation
   lk cloud var set CANVIST_DICTATION_PROVIDER deepgram -e staging
   openssl rand -hex 32 | lk cloud secret set CANVIST_DICTATION_TOKEN_SECRET -e staging
   printf '%s' "$DEEPGRAM_API_KEY" | lk cloud secret set CANVIST_DICTATION_PROVIDER_KEY -e staging
   ```

4. **Set variables for `canvist-website`**:

   ```sh
   cd website
   lk cloud var set CANVIST_CLOUD_URL "https://staging-canvist-cloud-canvist.apps.leptoskit.dev" -e staging
   lk cloud var set CANVIST_CLOUD_URL "https://cloud.canvist.dev" -e production
   ```

5. **Attach and verify custom production domains**:

   ```sh
   (cd services/cloud     && lk cloud domain add cloud.canvist.dev -e production)
   (cd services/dictation && lk cloud domain add dictation.canvist.dev -e production)
   (cd website            && lk cloud domain add canvist.dev -e production)
   ```

   Publish the DNS records each command prints, then run `lk cloud domain verify <hostname> -e production`.

6. **Mint scoped CI tokens** and save `LEPTOSKIT_CLOUD_TOKEN` in the GitHub `staging` and `publisher` environments (`lk cloud token create`).

## How changes ship

- **Staging** deploys automatically on pushes to `main` touching app, website, or crate paths via [`.github/workflows/deploy-staging.yml`](../../../.github/workflows/deploy-staging.yml) (`lk cloud deploy -e staging`), or manually via workflow dispatch.
- **Production** deploys only from `app/v<version>` releases. When a release pull request merges, `release-pr.yml` tags it and dispatches [`.github/workflows/publish.yml`](../../../.github/workflows/publish.yml). Once dry-run image builds and checks pass, the `release` job deploys `canvist-cloud`, `canvist-dictation`, and `canvist-website` in dependency order with `lk cloud deploy -e production` before publishing the GitHub release draft. A failed deploy leaves the release a draft; roll back with `lk cloud rollback <deployment> -e production`.
- **Targeting LeptosKit 0.5.0:** `Cargo.toml` depends on `leptoskit_axum` `^0.5` from crates.io, `deny.toml` keeps `allow-git = []` because every LeptosKit crate resolves from crates.io, and [`.github/actions/setup-leptoskit/action.yml`](../../../.github/actions/setup-leptoskit/action.yml) installs the published `v0.5.0` release binary after verifying its SHA-256 checksum.

## Smoke & load testing

Check a deployment end to end with the smoke test (which creates a throwaway project, syncs real y-websocket and Hocuspocus clients, converts a document, and checks usage):

```sh
monosecret run -- \
	deno run --allow-net --allow-env services/cloud/tests/js/smoke.ts \
	https://staging-canvist-cloud-canvist.apps.leptoskit.dev
```

Run the multi-room load test against staging:

```sh
monosecret run -- \
	deno run --allow-net --allow-env services/cloud/tests/js/load.ts \
	https://staging-canvist-cloud-canvist.apps.leptoskit.dev 20 5 30 5
```

Preview cost and resolved process scale locally before deploying:

```sh
(cd services/cloud     && lk cloud estimate -e staging && lk cloud estimate -e production)
(cd services/dictation && lk cloud estimate -e staging && lk cloud estimate -e production)
(cd website            && lk cloud estimate -e staging && lk cloud estimate -e production)
```

## Spending controls & sizing

- Staging environments use `min = 0, sleep = "when-idle"` across all three projects so idle staging costs stay near zero.
- Production environments cap maximum replicas (`canvist-cloud`: Sync `1`, Convert `1–4`; `canvist-dictation`: `1–4`; `canvist-website`: `1–3`) with fixed per-replica memory and CPU limits from `[cloud.environments.production]`.
- Inspect monthly cloud usage with `lk cloud usage` and database backups with `lk cloud db backups -e production`.
- What keeps Sync cheap and fast remains unchanged: no caret echo, one batched Postgres flush per 250 ms tick (~17 KiB per socket, ~2.4 KiB per block in memory, 60 s idle eviction). See [self-hosting](../../src/cloud/self-hosting.md#scaling) for the underlying measurements.

## Website architecture (`leptoskit_web` + `leptoskit_axum` + `leptoskit_docs`)

`website/` (`canvist_website`) runs completely on LeptosKit `0.5.0`:

1. **App shell & routing (`leptoskit_web` + `leptoskit_axum`):** One Rust binary renders every route, serves precompressed `/pkg/*` and brand/font/docs assets, answers `/healthz` and `/readyz`, and reverse-proxies `/v1/events` and `/v1/admin/*` to `canvist-cloud`.
2. **Documentation & search (`leptoskit_docs`):** `docs/src/**/*.md`, `crates/*/readme.md`, and `packages/*/readme.md` render at startup with Arborium syntax highlighting, typographic transforms, dark-twin `<picture>` sizing, `/docs/search-index.json`, `/llms.txt`, `/llms-full.txt`, and `/sitemap.xml`.
3. **Interactive islands & live editors (`wasm32`):** `SiteChrome`, `PixelDemo`, `Everywhere`, `Together`, `Pricing`, `DocsPage`, `Playground` (all 51 extensions and multi-peer CRDT sync over `canvist_headless` + `canvist_layout`), and `AdminConsole` hydrate directly in WebAssembly with no Astro, Deno, Node, or Caddy layers.

## Decommissioning Railway

All repository configuration, Dockerfiles, and GitHub Actions workflows target LeptosKit Cloud. To stop Railway from posting legacy failing commit statuses (`canvist - sync`, `canvist - convert`) on GitHub commits, disconnect or uninstall the external Railway GitHub App from the `canvist/canvist` repository settings after verifying the LeptosKit Cloud environments are live.
