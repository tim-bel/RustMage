package mage.bridge.translator;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import mage.bridge.protocol.ProtocolJson;
import mage.constants.ManaType;
import mage.constants.PlayerAction;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.remote.Session;

import java.util.UUID;

/**
 * Translates {@code mage-protocol} {@code PlayerAction} and {@code ChoiceResponse} JSON
 * payloads into official XMage {@link Session} RPC calls.
 */
public class ActionTranslator {

    private final PendingChoiceTracker choiceTracker;

    public ActionTranslator(PendingChoiceTracker choiceTracker) {
        this.choiceTracker = choiceTracker;
    }

    /**
     * Executes a {@code mage-protocol} {@code PlayerAction} JSON object against an XMage {@link Session}.
     *
     * @throws IllegalArgumentException if the action type or required fields are invalid
     */
    public boolean executeAction(Session session, UUID gameId, UUID playerId, JsonObject actionObj) {
        if (session == null) {
            throw new IllegalStateException("No active XMage session");
        }
        if (gameId == null) {
            throw new IllegalArgumentException("Missing game_id");
        }
        if (actionObj == null) {
            throw new IllegalArgumentException("Missing action object");
        }

        String actionType = ProtocolJson.getString(actionObj, "type", "");
        return switch (actionType) {
            case "pass_priority" -> {
                choiceTracker.clear(gameId);
                yield session.sendPlayerBoolean(gameId, false);
            }
            case "play_land", "cast_spell", "activate_ability" -> {
                UUID objectId = parseUuid(ProtocolJson.getString(actionObj, "object_id", null), "object_id");
                choiceTracker.clear(gameId);
                yield session.sendPlayerUUID(gameId, objectId);
            }
            case "tap_for_mana" -> {
                String objectIdStr = ProtocolJson.getString(actionObj, "object_id", null);
                String colorStr = ProtocolJson.getString(actionObj, "color", null);
                choiceTracker.clear(gameId);
                if (objectIdStr != null && !objectIdStr.isBlank()) {
                    yield session.sendPlayerUUID(gameId, parseUuid(objectIdStr, "object_id"));
                } else if (colorStr != null && playerId != null) {
                    yield session.sendPlayerManaType(gameId, playerId, ViewTranslator.parseManaType(colorStr));
                } else {
                    throw new IllegalArgumentException("tap_for_mana requires object_id or color");
                }
            }
            case "declare_attackers" -> handleDeclareAttackers(session, gameId, actionObj);
            case "declare_blockers" -> handleDeclareBlockers(session, gameId, actionObj);
            case "submit_choice" -> handleSubmitChoice(session, gameId, playerId, actionObj);
            case "concede" -> {
                choiceTracker.clear(gameId);
                yield session.sendPlayerAction(PlayerAction.CONCEDE, gameId, null);
            }
            default -> throw new IllegalArgumentException("Unsupported player action type: " + actionType);
        };
    }

    private boolean handleDeclareAttackers(Session session, UUID gameId, JsonObject actionObj) {
        boolean ok = true;
        if (actionObj.has("attackers") && actionObj.get("attackers").isJsonArray()) {
            JsonArray attackers = actionObj.getAsJsonArray("attackers");
            for (JsonElement el : attackers) {
                if (!el.isJsonObject()) {
                    continue;
                }
                JsonObject decl = el.getAsJsonObject();
                UUID attackerId = parseUuid(ProtocolJson.getString(decl, "attacker_id", null), "attacker_id");
                ok = session.sendPlayerUUID(gameId, attackerId) && ok;
            }
        }
        choiceTracker.clear(gameId);
        // Confirm attacker declarations (FeedbackPanel btnRight -> false)
        return session.sendPlayerBoolean(gameId, false) && ok;
    }

    private boolean handleDeclareBlockers(Session session, UUID gameId, JsonObject actionObj) {
        boolean ok = true;
        if (actionObj.has("blockers") && actionObj.get("blockers").isJsonArray()) {
            JsonArray blockers = actionObj.getAsJsonArray("blockers");
            for (JsonElement el : blockers) {
                if (!el.isJsonObject()) {
                    continue;
                }
                JsonObject decl = el.getAsJsonObject();
                UUID blockerId = parseUuid(ProtocolJson.getString(decl, "blocker_id", null), "blocker_id");
                UUID attackerId = parseUuid(ProtocolJson.getString(decl, "attacker_id", null), "attacker_id");
                ok = session.sendPlayerUUID(gameId, blockerId) && ok;
                ok = session.sendPlayerUUID(gameId, attackerId) && ok;
            }
        }
        choiceTracker.clear(gameId);
        // Confirm blocker declarations (FeedbackPanel btnRight -> false)
        return session.sendPlayerBoolean(gameId, false) && ok;
    }

    private boolean handleSubmitChoice(Session session, UUID gameId, UUID playerId, JsonObject actionObj) {
        JsonObject response = ProtocolJson.getObject(actionObj, "response");
        if (response == null) {
            throw new IllegalArgumentException("submit_choice missing response");
        }
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.getActive(gameId);
        String responseType = ProtocolJson.getString(response, "type", "");

        boolean result = switch (responseType) {
            case "yes_no" -> {
                boolean accepted = ProtocolJson.getBoolean(response, "accepted", false);
                yield session.sendPlayerBoolean(gameId, accepted);
            }
            case "mulligan" -> {
                // XMage asks "Do you want to mulligan?" so keep=true -> send false (do not mulligan)
                boolean keep = ProtocolJson.getBoolean(response, "keep", true);
                boolean ok = session.sendPlayerBoolean(gameId, !keep);
                if (keep && response.has("bottom_card_ids") && response.get("bottom_card_ids").isJsonArray()) {
                    for (JsonElement el : response.getAsJsonArray("bottom_card_ids")) {
                        if (!el.isJsonNull()) {
                            ok = session.sendPlayerUUID(gameId, parseUuid(el.getAsString(), "bottom_card_id")) && ok;
                        }
                    }
                }
                yield ok;
            }
            case "select_targets" -> sendSelectedIds(session, gameId, response, "target_ids");
            case "select_objects" -> sendSelectedIds(session, gameId, response, "object_ids");
            case "select_option" -> handleSelectOption(session, gameId, prompt, response);
            case "choose_color" -> handleChooseColor(session, gameId, playerId, prompt, response);
            case "choose_number" -> {
                int value = ProtocolJson.getInt(response, "value", 0);
                if (prompt != null && prompt.getMethod() == ClientCallbackMethod.GAME_GET_MULTI_AMOUNT) {
                    yield session.sendPlayerString(gameId, Integer.toString(value));
                }
                yield session.sendPlayerInteger(gameId, value);
            }
            default -> throw new IllegalArgumentException("Unsupported choice response type: " + responseType);
        };

        choiceTracker.clear(gameId);
        return result;
    }

    private boolean sendSelectedIds(Session session, UUID gameId, JsonObject response, String arrayField) {
        JsonArray ids = (response.has(arrayField) && response.get(arrayField).isJsonArray())
                ? response.getAsJsonArray(arrayField)
                : new JsonArray();
        if (ids.isEmpty()) {
            return session.sendPlayerBoolean(gameId, false);
        }
        boolean ok = true;
        for (JsonElement el : ids) {
            if (!el.isJsonNull()) {
                UUID id = parseUuid(el.getAsString(), arrayField);
                ok = session.sendPlayerUUID(gameId, id) && ok;
            }
        }
        return ok;
    }

    private boolean handleSelectOption(
            Session session,
            UUID gameId,
            PendingChoiceTracker.PendingPrompt prompt,
            JsonObject response
    ) {
        int index = ProtocolJson.getInt(response, "index", 0);
        if (prompt == null) {
            return session.sendPlayerInteger(gameId, index);
        }
        if (prompt.isPilePrompt()) {
            // Pile 1 = true (index 0), Pile 2 = false (index 1)
            return session.sendPlayerBoolean(gameId, index == 0);
        }
        if (prompt.getMethod() == ClientCallbackMethod.GAME_CHOOSE_ABILITY) {
            if (index >= 0 && index < prompt.getOptionUuids().size()) {
                return session.sendPlayerUUID(gameId, prompt.getOptionUuids().get(index));
            }
            return session.sendPlayerBoolean(gameId, false);
        }
        if (!prompt.getOptionKeys().isEmpty()) {
            if (index >= 0 && index < prompt.getOptionKeys().size()) {
                return session.sendPlayerString(gameId, prompt.getOptionKeys().get(index));
            }
            return session.sendPlayerBoolean(gameId, false);
        }
        return session.sendPlayerInteger(gameId, index);
    }

    private boolean handleChooseColor(
            Session session,
            UUID gameId,
            UUID playerId,
            PendingChoiceTracker.PendingPrompt prompt,
            JsonObject response
    ) {
        String color = ProtocolJson.getString(response, "color", "W");
        if (prompt != null && prompt.getMethod() == ClientCallbackMethod.GAME_PLAY_MANA && playerId != null) {
            ManaType manaType = ViewTranslator.parseManaType(color);
            return session.sendPlayerManaType(gameId, playerId, manaType);
        }
        return session.sendPlayerString(gameId, ViewTranslator.manaColorToXMageColorName(color));
    }

    public static UUID parseUuid(String raw, String fieldName) {
        if (raw == null || raw.isBlank()) {
            throw new IllegalArgumentException("Missing UUID field: " + fieldName);
        }
        try {
            return UUID.fromString(raw.trim());
        } catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("Invalid UUID for " + fieldName + ": " + raw, ex);
        }
    }
}
