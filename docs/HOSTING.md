# Hosting XMage Rust with Docker

This guide covers running the XMage Rust server (`2060`), React web client, and Java XMage bridge (`2061`) together with a single `docker compose up -d --build`, plus reverse-proxying with Caddy for **`https://mtg.z8lab.net`**.

---

## Turnkey Setup: `mtg.z8lab.net` + Caddy Reverse Proxy

1. **Build and launch both containers** (`xmage-server` on `:2060` and `xmage-bridge` on `:2061`):
   ```bash
   mkdir -p data/images
   docker compose up -d --build
   ```
2. **Add the Caddy reverse proxy block:** Copy the `mtg.z8lab.net` block from [`deploy/Caddyfile.mtg.z8lab.net`](../deploy/Caddyfile.mtg.z8lab.net) into your `Caddyfile` (e.g. `/etc/caddy/Caddyfile`) and reload Caddy:
   ```bash
   sudo systemctl reload caddy
   # or: caddy reload --config /etc/caddy/Caddyfile
   ```
   ```caddyfile
   mtg.z8lab.net {
       encode zstd gzip

       handle_path /bridge/* {
           reverse_proxy 127.0.0.1:2061
       }

       handle {
           reverse_proxy 127.0.0.1:2060
       }
   }
   ```
   *(If Caddy itself runs inside Docker on a shared network, use the commented `xmage-bridge:2061` / `xmage-server:2060` alternative block in [`deploy/Caddyfile.mtg.z8lab.net`](../deploy/Caddyfile.mtg.z8lab.net).)*
3. **Play at `https://mtg.z8lab.net`:**
   - The web client automatically detects HTTPS and connects to **`wss://mtg.z8lab.net/ws`** for your hosted Rust server.
   - Switching to **Official XMage Server (via Java Bridge)** automatically defaults the bridge URL to **`wss://mtg.z8lab.net/bridge/ws`** (ready for `beta.xmage.today:17171`, `xmage.today:17171`, or `xmage.de:17171`).

---

## Architecture Overview

`docker-compose.yml` runs two services on a dedicated bridge network (`xmage-net`):

- **`xmage-server` (port `2060`)** — built from [`Dockerfile`](../Dockerfile) (`node:22-alpine` -> `rust:1-bookworm` -> non-root `debian:bookworm-slim`, UID/GID `1000`):
  - `/` — Compiled React/TypeScript web UI (`client/dist/`) with SPA fallback
  - `/ws` — WebSocket lobby & real-time match protocol (`ws://` over HTTP, `wss://` over HTTPS)
  - `/api/*` — REST API (`/api/health`, `/api/cards`, `/api/cards/image`, `/api/formats`, `/api/decks/*`, `/api/lobby`, `/api/games/{id}/replay`)
  - `/app/data/images` — Persistent Scryfall card art cache bind-mounted to `./data/images` (automatically falls back to the earliest available printing when a specific set/collector image is missing)
- **`xmage-bridge` (port `2061`)** — built from [`bridge/Dockerfile`](../bridge/Dockerfile) (`maven:3.9-eclipse-temurin-17` -> non-root `eclipse-temurin:17-jre`, UID/GID `10001`):
  - `/ws` — WebSocket-to-XMage JBoss Remoting bridge for connecting to official XMage servers
  - `/api/health` — Bridge health endpoint

---

## Quick Start (Local Docker Compose)

### Prerequisites

- [Docker Engine](https://docs.docker.com/engine/install/) with Compose v2 (`docker compose`) and BuildKit (enabled by default in Docker Engine 23+ / Docker Desktop).

### Start Both Services

From the repository root:

```bash
mkdir -p data/images
docker compose up -d --build
```

> **First build note:** The initial build compiles the React frontend, Rust release binary (`mage-server`), and Java bridge uber-jar (`mage-bridge.jar`). Subsequent rebuilds reuse cached npm, Cargo, and Maven layers. To run only the Rust server without the bridge, use `docker compose up -d --build xmage-server`.

### Play Locally & Verify Health

Open your browser to:

```text
http://localhost:2060
```

Verify both services are healthy:

```bash
curl http://localhost:2060/api/health
curl http://localhost:2061/api/health
```

### Common Operations

```bash
# Follow logs for both services
docker compose logs -f

# Stop both containers (preserves cached card images in ./data/images)
docker compose down

# Rebuild and restart after pulling updates
docker compose up -d --build
```

---

## Configuration

### Environment Variables (`xmage-server`)

| Variable | Default (Docker) | Description |
| --- | --- | --- |
| `MAGE_HOST_PORT` | `2060` | Host port mapped to container port `2060` in `docker-compose.yml`. |
| `MAGE_PORT` | `2060` | TCP port `mage-server` listens on inside the container (also falls back to `PORT`). |
| `MAGE_BIND` | `0.0.0.0` | Bind interface inside the container. |
| `MAGE_DATA_DIR` | `/app/data/sets` | Directory containing the compiled card set catalog. |
| `MAGE_IMAGE_CACHE_DIR` | `/app/data/images` | Persistent on-disk cache directory for Scryfall card art. |
| `MAGE_STATIC_DIR` | `/app/client/dist` | Directory containing the built React frontend served at `/`. |
| `RUST_LOG` | `info` | Tracing filter (e.g., `mage_server=debug,tower_http=info`). |

### Environment Variables (`xmage-bridge`)

| Variable | Default (Docker) | Description |
| --- | --- | --- |
| `MAGE_BRIDGE_HOST_PORT` | `2061` | Host port mapped to container port `2061` in `docker-compose.yml`. |
| `MAGE_BRIDGE_PORT` | `2061` | TCP port `xmage-bridge` listens on inside the container. |
| `MAGE_BRIDGE_BIND` | `0.0.0.0` | Bind interface inside the container. |

### Persistent Image Cache (`./data/images`)

`docker-compose.yml` bind-mounts `./data/images:/app/data/images`. Because `xmage-server` runs as UID/GID `1000`, create the directory before starting (`mkdir -p data/images`). On Linux hosts where your user UID is not `1000`, run:

```bash
mkdir -p data/images
sudo chown -R 1000:1000 data/images
```

---

## Other Ways to Share with Friends

### Option 1: LAN or Home Router Port-Forwarding (TCP `2060`)

1. **Same local network (LAN):** Share `http://<your-lan-ip>:2060` (e.g. `http://192.168.1.42:2060`).
2. **Direct port-forwarding:** Open TCP `2060` in your host firewall (`sudo ufw allow 2060/tcp` on Linux) and forward external TCP `2060` -> host LAN IP `2060` on your router. Share `http://<your-public-ip>:2060`.

> For public internet hosting, HTTPS (`https://` + `wss://`) via Caddy, Nginx, or a tunnel is strongly recommended.

### Option 2: Nginx Reverse Proxy (HTTPS + `wss://`)

```nginx
server {
    listen 443 ssl http2;
    server_name mtg.z8lab.net;

    ssl_certificate     /etc/letsencrypt/live/mtg.z8lab.net/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/mtg.z8lab.net/privkey.pem;

    # Official XMage Java Bridge (/bridge/ws, /bridge/api/health)
    location /bridge/ {
        proxy_pass http://127.0.0.1:2061/;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # XMage Rust Server WebSocket (/ws)
    location /ws {
        proxy_pass http://127.0.0.1:2060/ws;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # REST API + React frontend
    location / {
        proxy_pass http://127.0.0.1:2060;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

### Option 3: No Port-Forwarding (Tailscale or Cloudflare Tunnel)

- **Tailscale:** Install [Tailscale](https://tailscale.com/), invite friends to your tailnet, and share `http://<host-tailscale-ip>:2060` (or enable MagicDNS HTTPS with `tailscale serve 2060`).
- **Cloudflare Tunnel (`cloudflared`):** Run `cloudflared tunnel --url http://localhost:2060` for a quick temporary `https://*.trycloudflare.com` URL (or configure a named tunnel routing `/bridge/*` -> `http://localhost:2061` and default -> `http://localhost:2060`).

---

## Using the Official XMage Server Bridge

In the web UI:
1. Open the **Server Connection** switcher in the header or Lobby.
2. Select **Official XMage Server (via Java Bridge)**.
3. Verify the fields:
   - **Bridge WS URL**: auto-fills `wss://mtg.z8lab.net/bridge/ws` over HTTPS (or `ws://localhost:2061/ws` locally)
   - **Official XMage Host**: e.g. `beta.xmage.today`, `xmage.today`, or `xmage.de`
   - **Port**: `17171`
   - **Username** (and **Password** if registered on that server)
4. Click **Connect**.

> **Note:** Building `xmage-bridge` requires Docker BuildKit (enabled by default in Docker Compose v2 / Docker Engine 23+) so [`bridge/Dockerfile.dockerignore`](../bridge/Dockerfile.dockerignore) is applied to its build context.

---

## Running Without Docker (Bare Metal)

```bash
# 1. Build the React frontend
cd client
npm ci
npm run build
cd ..

# 2. Build and run the Rust server (serves UI + API + WS on port 2060)
cargo run --release -p mage-server
```

Then open `http://localhost:2060`. See [`docs/BRIDGE.md`](./BRIDGE.md) for running the Java bridge natively on port `2061`.

---

## Troubleshooting

- **Port `2060` or `2061` already in use:** Stop the conflicting process or override host ports: `MAGE_HOST_PORT=2065 MAGE_BRIDGE_HOST_PORT=2066 docker compose up -d`.
- **Card images fail to load or save:**
  - Verify the container has outbound HTTPS access to `api.scryfall.com` and `cards.scryfall.io`.
  - Check permissions on `./data/images` (`sudo chown -R 1000:1000 data/images` on Linux if `EACCES` appears in `docker compose logs xmage-server`).
- **WebSocket drops during long games behind Nginx:** Ensure `proxy_read_timeout 3600s;` and `Upgrade`/`Connection` headers are configured on `/ws` and `/bridge/` as shown above.
- **Healthcheck shows `unhealthy`:** Inspect logs with `docker compose logs xmage-server xmage-bridge`.
