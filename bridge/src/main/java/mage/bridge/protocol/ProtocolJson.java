package mage.bridge.protocol;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonSyntaxException;

/**
 * Wire JSON builders and helpers matching the Rust {@code mage-protocol} schema
 * ({@code #[serde(tag = "type", rename_all = "snake_case")}) plus bridge extension messages.
 */
public final class ProtocolJson {

    public static final Gson GSON = new GsonBuilder()
            .disableHtmlEscaping()
            .serializeNulls()
            .create();

    private ProtocolJson() {
    }

    public static JsonObject parseObject(String rawJson) {
        if (rawJson == null || rawJson.isBlank()) {
            throw new JsonSyntaxException("Empty JSON message");
        }
        JsonElement el = JsonParser.parseString(rawJson);
        if (!el.isJsonObject()) {
            throw new JsonSyntaxException("Expected JSON object");
        }
        return el.getAsJsonObject();
    }

    public static String toJson(JsonObject obj) {
        return GSON.toJson(obj);
    }

    // --- Bridge Extension Server Messages ---

    public static JsonObject remoteConnected(String host, int port, String username, String serverVersion) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "remote_connected");
        msg.addProperty("host", host);
        msg.addProperty("port", port);
        msg.addProperty("username", username);
        msg.addProperty("server_version", serverVersion != null ? serverVersion : "");
        return msg;
    }

    public static JsonObject remoteDisconnected(String reason) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "remote_disconnected");
        msg.addProperty("reason", reason != null ? reason : "Disconnected");
        return msg;
    }

    // --- Standard mage-protocol ServerMessage Builders ---

    public static JsonObject authenticated(String sessionId, String username) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "authenticated");
        msg.addProperty("session_id", sessionId != null ? sessionId : "");
        msg.addProperty("username", username != null ? username : "");
        return msg;
    }

    public static JsonObject lobbyState(JsonObject lobby) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "lobby_state");
        msg.add("lobby", lobby);
        return msg;
    }

    public static JsonObject tableUpdated(JsonObject table) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "table_updated");
        msg.add("table", table);
        return msg;
    }

    public static JsonObject gameStarted(String gameId, String tableId, String viewerPlayerId, JsonObject view) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "game_started");
        msg.addProperty("game_id", gameId);
        msg.addProperty("table_id", tableId != null ? tableId : "");
        if (viewerPlayerId != null) {
            msg.addProperty("viewer_player_id", viewerPlayerId);
        } else {
            msg.add("viewer_player_id", null);
        }
        msg.add("view", view);
        return msg;
    }

    public static JsonObject gameState(String gameId, JsonObject view) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "game_state");
        msg.addProperty("game_id", gameId);
        msg.add("view", view);
        return msg;
    }

    public static JsonObject gameEvent(String gameId, long seq, int turn, String phase, String text) {
        JsonObject entry = gameLogEntry(seq, turn, phase, text);
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "game_event");
        msg.addProperty("game_id", gameId);
        msg.add("entry", entry);
        return msg;
    }

    public static JsonObject gameLogEntry(long seq, int turn, String phase, String text) {
        JsonObject entry = new JsonObject();
        entry.addProperty("seq", seq);
        entry.addProperty("turn", turn);
        entry.addProperty("phase", phase != null ? phase : "");
        entry.addProperty("text", text != null ? text : "");
        return entry;
    }

    public static JsonObject gameOver(String gameId, String winnerId, String winnerName, String reason, JsonObject view) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "game_over");
        msg.addProperty("game_id", gameId);
        if (winnerId != null) {
            msg.addProperty("winner_id", winnerId);
        } else {
            msg.add("winner_id", null);
        }
        if (winnerName != null) {
            msg.addProperty("winner_name", winnerName);
        } else {
            msg.add("winner_name", null);
        }
        msg.addProperty("reason", reason != null ? reason : "Game over");
        msg.add("view", view);
        return msg;
    }

    public static JsonObject chatMessage(String channel, String sender, String text, long timestamp) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "chat_message");
        msg.addProperty("channel", channel != null ? channel : "lobby");
        msg.addProperty("sender", sender != null ? sender : "");
        msg.addProperty("text", text != null ? text : "");
        msg.addProperty("timestamp", timestamp);
        return msg;
    }

    public static JsonObject error(String code, String message) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "error");
        msg.addProperty("code", code != null ? code : "internal_error");
        msg.addProperty("message", message != null ? message : "Unknown error");
        return msg;
    }

    public static JsonObject pong(long seq) {
        JsonObject msg = new JsonObject();
        msg.addProperty("type", "pong");
        msg.addProperty("seq", seq);
        return msg;
    }

    public static JsonObject health(String version, int activeSessions) {
        JsonObject obj = new JsonObject();
        obj.addProperty("status", "ok");
        obj.addProperty("bridge", true);
        obj.addProperty("version", version);
        obj.addProperty("active_sessions", activeSessions);
        return obj;
    }

    // --- Safe JSON field extractors ---

    public static String getString(JsonObject obj, String key, String defaultValue) {
        if (obj == null || !obj.has(key) || obj.get(key).isJsonNull()) {
            return defaultValue;
        }
        return obj.get(key).getAsString();
    }

    public static int getInt(JsonObject obj, String key, int defaultValue) {
        if (obj == null || !obj.has(key) || obj.get(key).isJsonNull()) {
            return defaultValue;
        }
        return obj.get(key).getAsInt();
    }

    public static long getLong(JsonObject obj, String key, long defaultValue) {
        if (obj == null || !obj.has(key) || obj.get(key).isJsonNull()) {
            return defaultValue;
        }
        return obj.get(key).getAsLong();
    }

    public static boolean getBoolean(JsonObject obj, String key, boolean defaultValue) {
        if (obj == null || !obj.has(key) || obj.get(key).isJsonNull()) {
            return defaultValue;
        }
        return obj.get(key).getAsBoolean();
    }

    public static JsonObject getObject(JsonObject obj, String key) {
        if (obj == null || !obj.has(key) || !obj.get(key).isJsonObject()) {
            return null;
        }
        return obj.getAsJsonObject(key);
    }
}
