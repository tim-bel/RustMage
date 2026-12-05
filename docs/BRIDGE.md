# Java XMage WebSocket Bridge (`bridge/`)

The XMage WebSocket Bridge is a standalone headless Java 17 service that lets the React/TypeScript web client (`client/`) connect to official Java XMage servers (such as `beta.xmage.today:17171`, `xmage.today:17171`, or `xmage.de:17171`) over WebSockets.

Official XMage servers communicate over **JBoss Remoting (`bisocket` + Java object serialization)**, which browsers cannot speak directly. This bridge wraps XMage's own `Mage.Common` (`mage.remote.SessionImpl`, `mage.remote.Connection`, and `mage.interfaces.MageClient`) and translates official server callbacks and views to/from the `mage-protocol` WebSocket JSON format.

## Architecture

| Component | Path | Responsibility |
| --- | --- | --- |
| Entrypoint | `bridge/src/main/java/mage/bridge/BridgeMain.java` | Reads `MAGE_BRIDGE_PORT` (default `2061`) & `MAGE_BRIDGE_BIND` (default `0.0.0.0`), forces headless AWT, starts `BridgeServer`. |
| HTTP + WS Server | `bridge/src/main/java/mage/bridge/BridgeServer.java` | Embedded Javalin/Jetty server exposing `GET /api/health` and `WS /ws` on a single port with CORS enabled. |
| Session Adapter | `bridge/src/main/java/mage/bridge/XMageSessionAdapter.java` | Per-WS-client controller managing `SessionImpl`, `connect_remote` / `disconnect_remote`, lobby/table/chat RPCs, and a dedicated RPC executor thread. |
| Headless Client | `bridge/src/main/java/mage/bridge/BridgeMageClient.java` | Implements `MageClient` (`onCallback`, `connected`, `disconnected`, `showMessage`, `showError`) and pushes translated JSON to the browser WS. |
| View Translator | `bridge/src/main/java/mage/bridge/translator/ViewTranslator.java` | Translates XMage `GameView`, `PlayerView`, `CardView`, `PermanentView`, `StackAbilityView`, `TableView`, `ChatMessage`, and `DeckList` <-> `DeckCardLists`. |
| Choice Tracker | `bridge/src/main/java/mage/bridge/translator/PendingChoiceTracker.java` | Tracks active XMage interactive prompts (`GAME_SELECT`, `GAME_ASK`, `GAME_TARGET`, `GAME_CHOOSE_*`, `GAME_GET_AMOUNT`, `GAME_PLAY_MANA`) as `PendingChoiceView`. |
| Action Translator | `bridge/src/main/java/mage/bridge/translator/ActionTranslator.java` | Translates `mage-protocol` `PlayerAction` & `ChoiceResponse` messages back into XMage `sendPlayer*` / `sendPlayerAction` RPC calls. |

## Prerequisites

- **Java 17+** (e.g. Microsoft OpenJDK 17 or Eclipse Temurin 17; `JAVA_HOME` set)
- **Apache Maven 3.9+** (`mvn`)

On Windows, if Maven is not yet on `PATH`, you can install portable Apache Maven 3.9.9:

```powershell
$env:JAVA_HOME = "C:\Program Files\Microsoft\jdk-17.0.21.102-hotspot"
$mvnDir = "$env:LOCALAPPDATA\apache-maven-3.9.9"
Invoke-WebRequest "https://archive.apache.org/dist/maven/maven-3/3.9.9/binaries/apache-maven-3.9.9-bin.zip" -OutFile "$env:TEMP\maven.zip"
Expand-Archive "$env:TEMP\maven.zip" -DestinationPath $env:LOCALAPPDATA -Force
$env:PATH = "$mvnDir\bin;$env:PATH"
```

## Build, Test, and Run

1. **Install local XMage `Mage` & `Mage.Common` modules into your local Maven repository (`~/.m2`):**

```bash
mvn -pl Mage,Mage.Common -am install -DskipTests -B
```

2. **Run bridge unit & live HTTP/WebSocket tests:**

```bash
mvn -f bridge/pom.xml test -B
```

3. **Package the executable shaded JAR (`bridge/target/mage-bridge.jar`):**

```bash
mvn -f bridge/pom.xml package -B
```

4. **Run the bridge (Java 17+ requires `--add-opens` for JBoss Remoting's `ClearableObjectOutputStream` reflection on `java.io.ObjectOutputStream.clear()`):**

```bash
java -Djava.awt.headless=true \
  --add-opens=java.base/java.io=ALL-UNNAMED \
  --add-opens=java.base/java.lang=ALL-UNNAMED \
  --add-opens=java.base/java.util=ALL-UNNAMED \
  -jar bridge/target/mage-bridge.jar
```

On Windows PowerShell (single line):

```powershell
java -Djava.awt.headless=true --add-opens=java.base/java.io=ALL-UNNAMED --add-opens=java.base/java.lang=ALL-UNNAMED --add-opens=java.base/java.util=ALL-UNNAMED -jar bridge/target/mage-bridge.jar
```

Verify it is running:

```bash
curl http://localhost:2061/api/health
# {"status":"ok","bridge":true,"version":"1.4.63-V2","active_sessions":0}
```

### Running with Docker Compose

From the repository root:

```bash
docker compose --profile bridge up -d --build
```

## Environment Variables

| Variable | Default | Description |
| --- | --- | --- |
| `MAGE_BRIDGE_PORT` | `2061` | HTTP + WebSocket listen port |
| `MAGE_BRIDGE_BIND` | `0.0.0.0` | Network interface bind address |

## WebSocket & HTTP Contract

- **Health:** `GET /api/health` -> `{ "status": "ok", "bridge": true, "version": "1.4.63-V2", "active_sessions": 0 }`
- **WebSocket:** `ws://localhost:2061/ws` (also accepts `ws://localhost:2061/`)

### Bridge Extension Messages

**Client -> Bridge:**

```json
{
  "type": "connect_remote",
  "host": "xmage.today",
  "port": 17171,
  "username": "Planeswalker",
  "password": "",
  "register": false,
  "email": ""
}
```

```json
{ "type": "disconnect_remote" }
```

**Bridge -> Client:**

```json
{
  "type": "remote_connected",
  "host": "xmage.today",
  "port": 17171,
  "username": "Planeswalker",
  "server_version": "1.4.63-V2"
}
```

*(Immediately followed by standard `authenticated` and initial `lobby_state` messages.)*

```json
{
  "type": "remote_disconnected",
  "reason": "Disconnected from remote XMage server"
}
```

All other messages follow the standard `mage-protocol` WebSocket JSON schema (`get_lobby`, `create_table`, `join_table`, `leave_table`, `submit_deck`, `start_table`, `spectate_game`, `stop_spectating`, `game_action`, `chat`, `ping` / `authenticated`, `lobby_state`, `table_updated`, `game_started`, `game_state`, `game_event`, `game_over`, `chat_message`, `error`, `pong`).
