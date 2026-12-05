# RustMage

A modern **Rust + React/TypeScript** reimagining of [XMage](https://github.com/magefree/mage), featuring an arena-indexed MTG rules engine, a data-driven 32,866-card catalog with Rhai scripting, on-demand Scryfall artwork caching, a 1080p-optimized 4-player Commander tabletop UI, a headless Java bridge for connecting to official XMage servers, and turnkey Docker + Caddy hosting.

---

## Key Features

* **Arena-Indexed Rules Engine (`crates/mage-core`):** Zero-singleton `SlotMap`-backed `GameState` with fast `Clone` isolation, deterministic `ChaCha8Rng` replay, LIFO stack & fizzling, Rule 613 7-layer continuous effects (timestamps & dependencies), Rule 704 State-Based Actions, APNAP triggers, replacement effects, watchers, and non-blocking `PendingChoice` prompts.
* **Data-Driven Card DSL & Migrator (`crates/mage-dsl`, `crates/mage-migrator`, `data/sets/`):** 32,866 cards migrated from XMage across 600 sets (95,125 printings) into sharded JSON/TOML definitions with a curated vertical slice and sandboxed Rhai script hooks.
* **Heuristic & MCTS AI (`crates/mage-ai`):** Three difficulty tiers (`Easy` greedy heuristic, `Medium` minimax lookahead, `Hard` UCT Monte Carlo Tree Search) powered by fast `GameState::clone()` rollouts.
* **Single-Port Async Server & Scryfall Cache (`crates/mage-server`):** `tokio` + `axum` server on port **`2060`** serving WebSockets (`/ws`), REST API (`/api/*`), built frontend SPA (`client/dist/`), and rate-limited Scryfall card & token artwork (`/api/cards/image`) with automatic fallback to the earliest available printing and atomic disk caching (`data/images/`).
* **Modern Tabletop Web UI (`client/`):** Vite + React + TypeScript client with Lobby, 32.8k-card Deckbuilder (curve, legality checks, MTGO/Arena/`.dck` import), Match Table (1080p 4-player Commander 2×2 grid, horizontal colored-dot mana costs, Card Inspector, `F2`/`F4`/`F6` auto-pass controls), Replay & Log viewer, Offline Demo mode, and a Server/Bridge Connection Switcher.
* **Official XMage Server Bridge (`bridge/`):** Headless Java 17 sidecar (`mage-bridge.jar` on port **`2061`**) built on `Mage.Common` (`SessionImpl` + `MageClient`) translating native XMage `bisocket://` RPCs and `mage.view.*` callbacks to `mage-protocol` WebSocket JSON so you can play or spectate on official servers like `beta.xmage.today:17171`.

---

## Repository Layout

| Path | Description |
| :--- | :--- |
| `crates/mage-core` | Core MTG rules engine, arena `GameState`, stack, 7-layer pipeline, SBAs |
| `crates/mage-dsl` | Card schema (TOML/JSON), `CardPool` search/verification, Rhai scripting, `mage-core` bridge |
| `crates/mage-migrator` | Parallel `Mage.Sets` Java-to-DSL migrator CLI |
| `crates/mage-protocol` | Shared `serde` JSON WebSocket & REST wire types with hidden-zone redaction |
| `crates/mage-ai` | Heuristic evaluator, legal candidate generator, minimax & UCT MCTS AI |
| `crates/mage-server` | Async WebSocket/REST server (`:2060`), Scryfall image cache, static UI serving |
| `client/` | Vite + React + TypeScript tabletop client |
| `bridge/` | Headless Java 17 WebSocket-to-XMage `bisocket` bridge (`:2061`) |
| `data/sets/` | Migrated card catalog (`catalog/`), curated vertical slice (`curated/`), set index & report |
| `deploy/` | Ready-to-use Caddy reverse proxy config ([Caddyfile.mtg.z8lab.net](deploy/Caddyfile.mtg.z8lab.net)) |
| `docs/` | Deployment & hosting guide ([HOSTING.md](docs/HOSTING.md)) and bridge guide ([BRIDGE.md](docs/BRIDGE.md)) |
| `Mage/`, `Mage.Common/`, `repository/` | Upstream XMage Java core/protocol modules required to build `bridge/` |

---

## Quick Start (Docker + Caddy)

Build and start both `xmage-server` (`:2060`) and `xmage-bridge` (`:2061`) with persistent Scryfall image caching:

```bash
docker compose up -d --build
```

Once running:
* Open **`http://localhost:2060`** locally, or put it behind Caddy for HTTPS + `wss://` (see [deploy/Caddyfile.mtg.z8lab.net](deploy/Caddyfile.mtg.z8lab.net) and [docs/HOSTING.md](docs/HOSTING.md)):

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

When accessed over HTTPS (e.g. `https://mtg.z8lab.net`), the UI automatically connects to `wss://mtg.z8lab.net/ws` for the hosted Rust server and `wss://mtg.z8lab.net/bridge/ws` for the Official XMage Bridge.

---

## Local Development

### Prerequisites
* **Rust** (`cargo`, edition 2021)
* **Node.js 22+** (`npm`)
* **Java 17 & Maven 3.9+** *(only needed if building/running `bridge/`)*

### Run the Rust Server & Web Client
```bash
# Terminal 1: Start Rust server + Scryfall cache on port 2060
cargo run -p mage-server

# Terminal 2: Start Vite dev server (proxies /api, /ws, and /bridge)
cd client
npm install
npm run dev
```

### Run the Official XMage Java Bridge (Optional)
```bash
mvn -N install -B
mvn -f Mage/pom.xml install -DskipTests -B
mvn -f Mage.Common/pom.xml install -DskipTests -B
mvn -f bridge/pom.xml package -DskipTests -B

java -Djava.awt.headless=true \
  --add-opens=java.base/java.io=ALL-UNNAMED \
  --add-opens=java.base/java.lang=ALL-UNNAMED \
  --add-opens=java.base/java.util=ALL-UNNAMED \
  -jar bridge/target/mage-bridge.jar
```

### Run Tests & Lints
```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
mvn -f bridge/pom.xml test -B
cd client && npx tsc --noEmit && npm run build
```

---

## Acknowledgments

* Upstream rules and card corpus adapted from [XMage (`magefree/mage`)](https://github.com/magefree/mage).
* Card artwork fetched on demand via the [Scryfall API](https://scryfall.com/docs/api).
