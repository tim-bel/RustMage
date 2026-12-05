package mage.bridge.translator;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import mage.ObjectColor;
import mage.bridge.protocol.ProtocolJson;
import mage.cards.decks.DeckCardInfo;
import mage.cards.decks.DeckCardLists;
import mage.constants.CardType;
import mage.constants.ManaType;
import mage.constants.PhaseStep;
import mage.constants.SubType;
import mage.constants.SuperType;
import mage.constants.TableState;
import mage.constants.TurnPhase;
import mage.players.PlayerType;
import mage.view.CardView;
import mage.view.CardsView;
import mage.view.ChatMessage;
import mage.view.CombatGroupView;
import mage.view.CommandObjectView;
import mage.view.CommanderView;
import mage.view.CounterView;
import mage.view.GameView;
import mage.view.ManaPoolView;
import mage.view.PermanentView;
import mage.view.PlayerView;
import mage.view.RoomUsersView;
import mage.view.SeatView;
import mage.view.StackAbilityView;
import mage.view.TableView;
import mage.view.UsersView;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.regex.Pattern;

/**
 * Translates official XMage view objects ({@link GameView}, {@link PlayerView},
 * {@link CardView}, {@link PermanentView}, {@link StackAbilityView}, {@link TableView},
 * {@link ChatMessage}) into {@code mage-protocol} JSON payloads, and translates
 * {@code mage-protocol} {@code DeckList} JSON into XMage {@link DeckCardLists}.
 */
public final class ViewTranslator {

    private static final Pattern HTML_TAG_PATTERN = Pattern.compile("<[^>]*>");
    private static final Pattern WHITESPACE_PATTERN = Pattern.compile("\\s+");

    private static final List<String> KNOWN_KEYWORDS = List.of(
            "Flying", "First strike", "Double strike", "Deathtouch", "Haste",
            "Hexproof", "Indestructible", "Lifelink", "Menace", "Reach",
            "Trample", "Vigilance", "Defender", "Flash", "Ward", "Shroud",
            "Protection", "Prowess", "Toxic", "Infect", "Wither", "Convoke",
            "Delve", "Cascade", "Kicker", "Flashback", "Cycling"
    );

    private ViewTranslator() {
    }

    /**
     * Translates an XMage {@link GameView} to a {@code mage-protocol} {@code GameView} JSON object.
     */
    public static JsonObject translateGameView(
            UUID gameId,
            GameView xmageView,
            JsonObject pendingChoice,
            List<JsonObject> logEntries,
            boolean gameOver,
            String winnerId
    ) {
        JsonObject out = new JsonObject();
        out.addProperty("game_id", gameId != null ? gameId.toString() : "");

        if (xmageView == null) {
            out.addProperty("turn_number", 0);
            out.addProperty("phase", "beginning");
            out.addProperty("step", "untap");
            out.addProperty("active_player_id", "");
            out.add("priority_player_id", JsonNull.INSTANCE);
            out.add("viewer_player_id", JsonNull.INSTANCE);
            out.add("players", new JsonArray());
            out.add("stack", new JsonArray());
            out.add("combat", new JsonArray());
            out.add("pending_choice", pendingChoice != null ? pendingChoice : JsonNull.INSTANCE);
            out.addProperty("game_over", gameOver);
            addNullableString(out, "winner_id", winnerId);
            out.add("log", toJsonArray(logEntries));
            return out;
        }

        out.addProperty("turn_number", Math.max(0, xmageView.getTurn()));
        out.addProperty("phase", translatePhase(xmageView.getPhase()));
        out.addProperty("step", translateStep(xmageView.getStep()));
        out.addProperty("active_player_id",
                xmageView.getActivePlayerId() != null ? xmageView.getActivePlayerId().toString() : "");

        // Collect combat attacker & blocker IDs and map player names to IDs
        Set<UUID> attackingIds = new HashSet<>();
        Set<UUID> blockingIds = new HashSet<>();
        JsonArray combatArray = translateCombat(xmageView.getCombat(), attackingIds, blockingIds);

        String priorityPlayerId = null;
        String viewerPlayerId = null;
        Map<String, String> nameToPlayerId = new HashMap<>();

        List<PlayerView> xmagePlayers = xmageView.getPlayers() != null
                ? xmageView.getPlayers()
                : Collections.emptyList();

        for (PlayerView pv : xmagePlayers) {
            if (pv == null || pv.getPlayerId() == null) {
                continue;
            }
            String pid = pv.getPlayerId().toString();
            if (pv.getName() != null) {
                nameToPlayerId.put(pv.getName(), pid);
            }
            if (pv.hasPriority()) {
                priorityPlayerId = pid;
            }
            if (pv.getControlled()) {
                viewerPlayerId = pid;
            }
        }
        if (priorityPlayerId == null
                && xmageView.getPriorityPlayerName() != null
                && !xmageView.getPriorityPlayerName().isEmpty()) {
            priorityPlayerId = nameToPlayerId.get(xmageView.getPriorityPlayerName());
        }
        if (viewerPlayerId == null && xmageView.getMyPlayer() != null && xmageView.getMyPlayer().getPlayerId() != null) {
            viewerPlayerId = xmageView.getMyPlayer().getPlayerId().toString();
        }

        addNullableString(out, "priority_player_id", priorityPlayerId);
        addNullableString(out, "viewer_player_id", viewerPlayerId);

        JsonArray playersArray = new JsonArray();
        for (PlayerView pv : xmagePlayers) {
            if (pv != null) {
                playersArray.add(translatePlayerView(pv, xmageView, viewerPlayerId, attackingIds, blockingIds));
            }
        }
        out.add("players", playersArray);

        JsonArray stackArray = new JsonArray();
        CardsView stackView = xmageView.getStack();
        if (stackView != null) {
            String fallbackController = priorityPlayerId != null
                    ? priorityPlayerId
                    : (xmageView.getActivePlayerId() != null ? xmageView.getActivePlayerId().toString() : "");
            for (Map.Entry<UUID, CardView> entry : stackView.entrySet()) {
                if (entry.getValue() != null) {
                    stackArray.add(translateStackObject(entry.getKey(), entry.getValue(), fallbackController));
                }
            }
        }
        out.add("stack", stackArray);
        out.add("combat", combatArray);

        // Enforce hidden-choice redaction invariant: only include pendingChoice if it matches viewer
        JsonObject redactedChoice = pendingChoice;
        if (redactedChoice != null && viewerPlayerId != null) {
            String choicePlayer = ProtocolJson.getString(redactedChoice, "player_id", null);
            if (choicePlayer != null && !choicePlayer.isEmpty() && !viewerPlayerId.equals(choicePlayer)) {
                redactedChoice = null;
            }
        }
        out.add("pending_choice", redactedChoice != null ? redactedChoice : JsonNull.INSTANCE);
        out.addProperty("game_over", gameOver);
        addNullableString(out, "winner_id", winnerId);
        out.add("log", toJsonArray(logEntries));
        return out;
    }

    public static JsonObject translatePlayerView(
            PlayerView pv,
            GameView parentGameView,
            String viewerPlayerId,
            Set<UUID> attackingIds,
            Set<UUID> blockingIds
    ) {
        String pid = pv.getPlayerId() != null ? pv.getPlayerId().toString() : "";
        JsonObject out = new JsonObject();
        out.addProperty("player_id", pid);
        out.addProperty("name", pv.getName() != null ? pv.getName() : "");
        out.addProperty("is_ai", !pv.isHuman());
        out.addProperty("life", pv.getLife());
        out.addProperty("poison", extractPoisonCounters(pv.getCounters()));
        out.addProperty("has_lost", pv.hasLeft());
        out.addProperty("library_count", Math.max(0, pv.getLibraryCount()));
        out.addProperty("hand_count", Math.max(0, pv.getHandCount()));

        // Hand: only populated for the controlled viewer player
        JsonArray handArray = new JsonArray();
        boolean isViewer = pv.getControlled() || (viewerPlayerId != null && viewerPlayerId.equals(pid));
        if (isViewer && parentGameView != null && parentGameView.getMyHand() != null) {
            for (CardView cv : parentGameView.getMyHand().values()) {
                if (cv != null) {
                    handArray.add(translateCardView(cv, pid, pid));
                }
            }
        }
        out.add("hand", handArray);

        // Battlefield
        JsonArray battlefieldArray = new JsonArray();
        if (pv.getBattlefield() != null) {
            for (PermanentView perm : pv.getBattlefield().values()) {
                if (perm != null) {
                    boolean attacking = perm.getId() != null && attackingIds.contains(perm.getId());
                    boolean blocking = perm.getId() != null && blockingIds.contains(perm.getId());
                    battlefieldArray.add(translatePermanentView(perm, pid, pid, attacking, blocking));
                }
            }
        }
        out.add("battlefield", battlefieldArray);

        // Graveyard
        JsonArray graveyardArray = new JsonArray();
        if (pv.getGraveyard() != null) {
            for (CardView cv : pv.getGraveyard().values()) {
                if (cv != null) {
                    graveyardArray.add(translateCardView(cv, pid, pid));
                }
            }
        }
        out.add("graveyard", graveyardArray);

        // Exile
        JsonArray exileArray = new JsonArray();
        if (pv.getExile() != null) {
            for (CardView cv : pv.getExile().values()) {
                if (cv != null) {
                    exileArray.add(translateCardView(cv, pid, pid));
                }
            }
        }
        out.add("exile", exileArray);

        // Command zone
        JsonArray commandArray = new JsonArray();
        if (pv.getCommandObjectList() != null) {
            for (CommandObjectView cmd : pv.getCommandObjectList()) {
                if (cmd instanceof CommanderView commanderView) {
                    commandArray.add(translateCardView(commanderView, pid, pid));
                } else if (cmd != null) {
                    commandArray.add(translateCommandObjectFallback(cmd, pid));
                }
            }
        }
        out.add("command", commandArray);

        out.add("mana_pool", translateManaPool(pv.getManaPool()));
        out.addProperty("lands_played_this_turn", 0);
        out.addProperty("max_lands_per_turn", 1);
        return out;
    }

    public static JsonObject translateCardView(CardView cv, String ownerId, String controllerId) {
        JsonObject out = new JsonObject();
        out.addProperty("object_id", cv.getId() != null ? cv.getId().toString() : "");
        out.addProperty("name", safeCardName(cv));
        out.addProperty("mana_cost", safeManaCost(cv));
        out.addProperty("cmc", Math.max(0, cv.getManaValue()));
        out.add("colors", translateManaColors(cv.getColor()));
        out.add("card_types", translateCardTypes(cv.getCardTypes()));
        out.add("subtypes", translateSubTypes(cv.getSubTypes()));
        out.add("supertypes", translateSuperTypes(cv.getSuperTypes()));

        String rulesText = joinRules(cv.getRules());
        out.addProperty("rules_text", rulesText);
        out.add("keywords", extractKeywords(cv.getRules()));

        addNullableInt(out, "power", parseOptionalInt(cv.getPower()));
        addNullableInt(out, "toughness", parseOptionalInt(cv.getToughness()));
        addNullableInt(out, "loyalty", parseOptionalInt(cv.getLoyalty()));
        String setCode = cv.getExpansionSetCode();
        addNullableString(out, "set_code", (setCode != null && !setCode.isBlank()) ? setCode : null);
        out.addProperty("owner_id", ownerId != null ? ownerId : "");
        out.addProperty("controller_id", controllerId != null ? controllerId : "");
        return out;
    }

    public static JsonObject translatePermanentView(
            PermanentView pv,
            String ownerId,
            String controllerId,
            boolean attacking,
            boolean blocking
    ) {
        JsonObject out = new JsonObject();
        out.addProperty("object_id", pv.getId() != null ? pv.getId().toString() : "");
        out.addProperty("name", safeCardName(pv));
        out.addProperty("mana_cost", safeManaCost(pv));
        out.addProperty("cmc", Math.max(0, pv.getManaValue()));
        out.add("colors", translateManaColors(pv.getColor()));
        out.add("card_types", translateCardTypes(pv.getCardTypes()));
        out.add("subtypes", translateSubTypes(pv.getSubTypes()));
        out.add("supertypes", translateSuperTypes(pv.getSuperTypes()));

        out.addProperty("rules_text", joinRules(pv.getRules()));
        out.add("keywords", extractKeywords(pv.getRules()));

        Integer power = parseOptionalInt(pv.getPower());
        Integer toughness = parseOptionalInt(pv.getToughness());
        Integer basePower = pv.getOriginalPower() != null ? pv.getOriginalPower().getValue() : power;
        Integer baseToughness = pv.getOriginalToughness() != null ? pv.getOriginalToughness().getValue() : toughness;

        addNullableInt(out, "power", power);
        addNullableInt(out, "toughness", toughness);
        addNullableInt(out, "base_power", basePower);
        addNullableInt(out, "base_toughness", baseToughness);
        out.addProperty("damage", Math.max(0, pv.getDamage()));
        addNullableInt(out, "loyalty", parseOptionalInt(pv.getLoyalty()));
        out.addProperty("tapped", pv.isTapped());
        out.addProperty("summoning_sick", pv.hasSummoningSickness());
        out.addProperty("attacking", attacking);
        out.addProperty("blocking", blocking);

        JsonArray countersArray = new JsonArray();
        if (pv.getCounters() != null) {
            for (CounterView c : pv.getCounters()) {
                if (c != null) {
                    JsonObject cObj = new JsonObject();
                    cObj.addProperty("kind", c.getName() != null ? c.getName() : "");
                    cObj.addProperty("count", Math.max(0, c.getCount()));
                    countersArray.add(cObj);
                }
            }
        }
        out.add("counters", countersArray);

        addNullableString(out, "attached_to", pv.getAttachedTo() != null ? pv.getAttachedTo().toString() : null);

        JsonArray attachmentsArray = new JsonArray();
        if (pv.getAttachments() != null) {
            for (UUID attId : pv.getAttachments()) {
                if (attId != null) {
                    attachmentsArray.add(attId.toString());
                }
            }
        }
        out.add("attachments", attachmentsArray);

        out.addProperty("owner_id", ownerId != null ? ownerId : "");
        out.addProperty("controller_id", controllerId != null ? controllerId : "");
        out.addProperty("is_token", pv.isToken());
        return out;
    }

    public static JsonObject translateStackObject(UUID stackId, CardView stackItem, String fallbackControllerId) {
        JsonObject out = new JsonObject();
        UUID effectiveId = stackId != null ? stackId : stackItem.getId();
        out.addProperty("object_id", effectiveId != null ? effectiveId.toString() : "");

        boolean isAbility = (stackItem instanceof StackAbilityView) || stackItem.isAbility();
        String sourceObjectId = null;
        String displayName = safeCardName(stackItem);

        if (stackItem instanceof StackAbilityView sav && sav.getSourceCard() != null) {
            if (sav.getSourceCard().getId() != null) {
                sourceObjectId = sav.getSourceCard().getId().toString();
            }
            if (sav.getSourceCard().getName() != null && !sav.getSourceCard().getName().isBlank()) {
                displayName = sav.getSourceCard().getName() + " (Ability)";
            }
        } else if (stackItem.getParentId() != null && !stackItem.getParentId().equals(effectiveId)) {
            sourceObjectId = stackItem.getParentId().toString();
        }

        addNullableString(out, "source_object_id", sourceObjectId);
        out.addProperty("name", displayName);
        out.addProperty("controller_id", fallbackControllerId != null ? fallbackControllerId : "");
        out.addProperty("is_ability", isAbility);
        out.addProperty("rules_text", joinRules(stackItem.getRules()));
        out.addProperty("mana_cost", safeManaCost(stackItem));

        JsonArray targetsArray = new JsonArray();
        if (stackItem.getTargets() != null) {
            for (UUID targetId : stackItem.getTargets()) {
                if (targetId != null) {
                    targetsArray.add(targetId.toString());
                }
            }
        }
        out.add("targets", targetsArray);
        return out;
    }

    public static JsonArray translateCombat(
            List<CombatGroupView> combatGroups,
            Set<UUID> attackingIdsOut,
            Set<UUID> blockingIdsOut
    ) {
        JsonArray combatArray = new JsonArray();
        if (combatGroups == null) {
            return combatArray;
        }
        for (CombatGroupView group : combatGroups) {
            if (group == null) {
                continue;
            }
            String defenderId = group.getDefenderId() != null ? group.getDefenderId().toString() : "";
            JsonArray blockerIds = new JsonArray();
            if (group.getBlockers() != null) {
                for (UUID blockerId : group.getBlockers().keySet()) {
                    if (blockerId != null) {
                        blockerIds.add(blockerId.toString());
                        if (blockingIdsOut != null) {
                            blockingIdsOut.add(blockerId);
                        }
                    }
                }
            }
            if (group.getAttackers() != null) {
                for (UUID attackerId : group.getAttackers().keySet()) {
                    if (attackerId != null) {
                        if (attackingIdsOut != null) {
                            attackingIdsOut.add(attackerId);
                        }
                        JsonObject pair = new JsonObject();
                        pair.addProperty("attacker_id", attackerId.toString());
                        pair.addProperty("defender_id", defenderId);
                        pair.add("blocker_ids", blockerIds.deepCopy());
                        combatArray.add(pair);
                    }
                }
            }
        }
        return combatArray;
    }

    public static JsonObject translateLobbyState(
            Collection<RoomUsersView> roomUsers,
            Collection<TableView> tables
    ) {
        JsonObject lobby = new JsonObject();
        JsonArray onlineUsers = new JsonArray();
        Set<String> seenUsers = new HashSet<>();
        if (roomUsers != null) {
            for (RoomUsersView ruv : roomUsers) {
                if (ruv != null && ruv.getUsersView() != null) {
                    for (UsersView uv : ruv.getUsersView()) {
                        if (uv != null && uv.getUserName() != null && seenUsers.add(uv.getUserName())) {
                            onlineUsers.add(uv.getUserName());
                        }
                    }
                }
            }
        }
        lobby.add("online_users", onlineUsers);

        JsonArray tablesArray = new JsonArray();
        if (tables != null) {
            for (TableView tv : tables) {
                if (tv != null) {
                    tablesArray.add(translateTableView(tv));
                }
            }
        }
        lobby.add("tables", tablesArray);
        return lobby;
    }

    public static JsonObject translateTableView(TableView tv) {
        JsonObject out = new JsonObject();
        out.addProperty("table_id", tv.getTableId() != null ? tv.getTableId().toString() : "");
        out.addProperty("name", tv.getTableName() != null && !tv.getTableName().isBlank()
                ? tv.getTableName()
                : (tv.getGameType() != null ? tv.getGameType() : "XMage Table"));

        String host = tv.getControllerName() != null ? tv.getControllerName() : "";
        int commaIdx = host.indexOf(',');
        if (commaIdx > 0) {
            host = host.substring(0, commaIdx).trim();
        }
        out.addProperty("host", host);
        out.addProperty("format", mapDeckFormat(tv.getDeckType(), tv.getGameType()));
        out.addProperty("status", mapTableStatus(tv.getTableState()));

        List<SeatView> xmageSeats = tv.getSeats() != null ? tv.getSeats() : Collections.emptyList();
        out.addProperty("max_players", Math.max(2, xmageSeats.size()));

        JsonArray seatsArray = new JsonArray();
        for (int i = 0; i < xmageSeats.size(); i++) {
            SeatView sv = xmageSeats.get(i);
            JsonObject seatObj = new JsonObject();
            seatObj.addProperty("seat_index", i);
            String playerName = (sv != null && sv.getPlayerName() != null && !sv.getPlayerName().isBlank())
                    ? sv.getPlayerName()
                    : null;
            addNullableString(seatObj, "player_name", playerName);
            boolean isAi = sv != null && sv.getPlayerType() != null && sv.getPlayerType().isAI();
            seatObj.addProperty("is_ai", isAi);
            addNullableString(seatObj, "ai_difficulty", isAi ? "medium" : null);
            seatObj.addProperty("deck_ready", playerName != null);
            seatsArray.add(seatObj);
        }
        out.add("seats", seatsArray);

        String gameId = null;
        if (tv.getGames() != null && !tv.getGames().isEmpty() && tv.getGames().get(0) != null) {
            gameId = tv.getGames().get(0).toString();
        }
        addNullableString(out, "game_id", gameId);
        long createdAt = tv.getCreateTime() != null
                ? tv.getCreateTime().getTime() / 1000L
                : System.currentTimeMillis() / 1000L;
        out.addProperty("created_at", createdAt);
        return out;
    }

    public static JsonObject translateChatMessage(String channel, ChatMessage chat) {
        String sender = (chat != null && chat.getUsername() != null && !chat.getUsername().isBlank())
                ? chat.getUsername()
                : "System";
        String rawText = (chat != null && chat.getMessage() != null) ? chat.getMessage() : "";
        String cleanText = stripHtml(rawText);
        long timestamp = (chat != null && chat.getTime() != null)
                ? chat.getTime().getTime() / 1000L
                : System.currentTimeMillis() / 1000L;
        return ProtocolJson.chatMessage(channel, sender, cleanText, timestamp);
    }

    /**
     * Translates a {@code mage-protocol} {@code DeckList} JSON object into XMage's {@link DeckCardLists}.
     */
    public static DeckCardLists translateDeckList(JsonObject deckJson) {
        DeckCardLists deck = new DeckCardLists();
        if (deckJson == null) {
            return deck;
        }
        deck.setName(ProtocolJson.getString(deckJson, "name", "Bridge Deck"));

        List<DeckCardInfo> mainboard = new ArrayList<>();
        if (deckJson.has("mainboard") && deckJson.get("mainboard").isJsonArray()) {
            for (JsonElement el : deckJson.getAsJsonArray("mainboard")) {
                if (el.isJsonObject()) {
                    addDeckEntry(mainboard, el.getAsJsonObject());
                }
            }
        }
        deck.setCards(mainboard);

        List<DeckCardInfo> sideboard = new ArrayList<>();
        if (deckJson.has("sideboard") && deckJson.get("sideboard").isJsonArray()) {
            for (JsonElement el : deckJson.getAsJsonArray("sideboard")) {
                if (el.isJsonObject()) {
                    addDeckEntry(sideboard, el.getAsJsonObject());
                }
            }
        }
        String commander = ProtocolJson.getString(deckJson, "commander", null);
        if (commander != null && !commander.isBlank()) {
            // XMage puts commander(s) in the sideboard list for Commander decks
            boolean alreadyInSideboard = sideboard.stream()
                    .anyMatch(c -> commander.equalsIgnoreCase(c.getCardName()));
            if (!alreadyInSideboard) {
                sideboard.add(new DeckCardInfo(commander, "", ""));
            }
        }
        deck.setSideboard(sideboard);
        return deck;
    }

    private static void addDeckEntry(List<DeckCardInfo> target, JsonObject entry) {
        String cardName = ProtocolJson.getString(entry, "name", null);
        if (cardName == null || cardName.isBlank()) {
            return;
        }
        int qty = Math.max(1, Math.min(99, ProtocolJson.getInt(entry, "quantity", 1)));
        String setCode = ProtocolJson.getString(entry, "set_code", "");
        // XMage stores 1 DeckCardInfo per physical copy in DeckCardLists
        for (int i = 0; i < qty; i++) {
            target.add(new DeckCardInfo(cardName, "", setCode));
        }
    }

    public static String mapDeckFormat(String deckType, String gameType) {
        String combined = ((deckType != null ? deckType : "") + " " + (gameType != null ? gameType : ""))
                .toLowerCase(Locale.ROOT);
        if (combined.contains("commander") || combined.contains("edh") || combined.contains("brawl")) {
            return "commander";
        }
        if (combined.contains("standard")) {
            return "standard";
        }
        if (combined.contains("modern")) {
            return "modern";
        }
        if (combined.contains("limited") || combined.contains("draft") || combined.contains("sealed")) {
            return "limited";
        }
        return "freeform";
    }

    public static String mapDeckFormatToXMageDeckType(String format) {
        if (format == null) {
            return "Constructed - Freeform";
        }
        return switch (format.toLowerCase(Locale.ROOT)) {
            case "standard" -> "Constructed - Standard";
            case "modern" -> "Constructed - Modern";
            case "commander" -> "Variant Magic - Commander";
            case "limited" -> "Limited";
            default -> "Constructed - Freeform";
        };
    }

    public static String mapDeckFormatToXMageGameType(String format, int maxPlayers) {
        if ("commander".equalsIgnoreCase(format)) {
            return maxPlayers > 2 ? "Commander Free For All" : "Commander Two Player Duel";
        }
        return maxPlayers > 2 ? "Free For All" : "Two Player Duel";
    }

    public static String mapTableStatus(TableState state) {
        if (state == null) {
            return "waiting";
        }
        return switch (state) {
            case WAITING -> "waiting";
            case READY_TO_START, STARTING -> "ready";
            case DRAFTING, CONSTRUCTING, DUELING, SIDEBOARDING -> "in_progress";
            case FINISHED -> "finished";
        };
    }

    public static String translatePhase(TurnPhase phase) {
        if (phase == null) {
            return "beginning";
        }
        return phase.name().toLowerCase(Locale.ROOT);
    }

    public static String translateStep(PhaseStep step) {
        if (step == null) {
            return "untap";
        }
        return step.name().toLowerCase(Locale.ROOT);
    }

    public static JsonArray translateManaColors(ObjectColor color) {
        JsonArray arr = new JsonArray();
        if (color == null) {
            return arr;
        }
        if (color.isWhite()) arr.add("W");
        if (color.isBlue()) arr.add("U");
        if (color.isBlack()) arr.add("B");
        if (color.isRed()) arr.add("R");
        if (color.isGreen()) arr.add("G");
        return arr;
    }

    public static ManaType parseManaType(String color) {
        if (color == null || color.isBlank()) {
            return ManaType.COLORLESS;
        }
        return switch (color.trim().toUpperCase(Locale.ROOT)) {
            case "W", "WHITE" -> ManaType.WHITE;
            case "U", "BLUE" -> ManaType.BLUE;
            case "B", "BLACK" -> ManaType.BLACK;
            case "R", "RED" -> ManaType.RED;
            case "G", "GREEN" -> ManaType.GREEN;
            default -> ManaType.COLORLESS;
        };
    }

    public static String manaColorToXMageColorName(String color) {
        if (color == null) {
            return "White";
        }
        return switch (color.trim().toUpperCase(Locale.ROOT)) {
            case "W", "WHITE" -> "White";
            case "U", "BLUE" -> "Blue";
            case "B", "BLACK" -> "Black";
            case "R", "RED" -> "Red";
            case "G", "GREEN" -> "Green";
            case "C", "COLORLESS" -> "Colorless";
            default -> color;
        };
    }

    public static String stripHtml(String text) {
        if (text == null || text.isEmpty()) {
            return "";
        }
        String withoutTags = HTML_TAG_PATTERN.matcher(text).replaceAll(" ");
        return WHITESPACE_PATTERN.matcher(withoutTags).replaceAll(" ").trim();
    }

    private static JsonObject translateManaPool(ManaPoolView pool) {
        JsonObject obj = new JsonObject();
        obj.addProperty("w", pool != null ? Math.max(0, pool.getWhite()) : 0);
        obj.addProperty("u", pool != null ? Math.max(0, pool.getBlue()) : 0);
        obj.addProperty("b", pool != null ? Math.max(0, pool.getBlack()) : 0);
        obj.addProperty("r", pool != null ? Math.max(0, pool.getRed()) : 0);
        obj.addProperty("g", pool != null ? Math.max(0, pool.getGreen()) : 0);
        obj.addProperty("c", pool != null ? Math.max(0, pool.getColorless()) : 0);
        return obj;
    }

    private static int extractPoisonCounters(List<CounterView> counters) {
        if (counters == null) {
            return 0;
        }
        for (CounterView c : counters) {
            if (c != null && c.getName() != null && c.getName().toLowerCase(Locale.ROOT).contains("poison")) {
                return Math.max(0, c.getCount());
            }
        }
        return 0;
    }

    private static JsonObject translateCommandObjectFallback(CommandObjectView cmd, String pid) {
        JsonObject out = new JsonObject();
        out.addProperty("object_id", cmd.getId() != null ? cmd.getId().toString() : "");
        out.addProperty("name", cmd.getName() != null ? cmd.getName() : "Command Object");
        out.addProperty("mana_cost", "");
        out.addProperty("cmc", 0);
        out.add("colors", new JsonArray());
        out.add("card_types", new JsonArray());
        out.add("subtypes", new JsonArray());
        out.add("supertypes", new JsonArray());
        out.addProperty("rules_text", joinRules(cmd.getRules()));
        out.add("keywords", new JsonArray());
        out.add("power", JsonNull.INSTANCE);
        out.add("toughness", JsonNull.INSTANCE);
        out.add("loyalty", JsonNull.INSTANCE);
        out.add("set_code", JsonNull.INSTANCE);
        out.addProperty("owner_id", pid);
        out.addProperty("controller_id", pid);
        return out;
    }

    private static JsonArray translateCardTypes(List<CardType> types) {
        JsonArray arr = new JsonArray();
        if (types != null) {
            for (CardType ct : types) {
                if (ct != null) {
                    arr.add(ct.toString());
                }
            }
        }
        return arr;
    }

    private static JsonArray translateSubTypes(Collection<SubType> subTypes) {
        JsonArray arr = new JsonArray();
        if (subTypes != null) {
            for (SubType st : subTypes) {
                if (st != null) {
                    arr.add(st.toString());
                }
            }
        }
        return arr;
    }

    private static JsonArray translateSuperTypes(List<SuperType> superTypes) {
        JsonArray arr = new JsonArray();
        if (superTypes != null) {
            for (SuperType st : superTypes) {
                if (st != null) {
                    arr.add(st.toString());
                }
            }
        }
        return arr;
    }

    private static String safeCardName(CardView cv) {
        if (cv.getDisplayName() != null && !cv.getDisplayName().isBlank()) {
            return cv.getDisplayName();
        }
        return cv.getName() != null ? cv.getName() : "";
    }

    private static String safeManaCost(CardView cv) {
        try {
            String cost = cv.getManaCostStr();
            return cost != null ? cost : "";
        } catch (Exception ignored) {
            return "";
        }
    }

    private static String joinRules(List<String> rules) {
        if (rules == null || rules.isEmpty()) {
            return "";
        }
        List<String> cleaned = new ArrayList<>(rules.size());
        for (String line : rules) {
            if (line != null && !line.isBlank()) {
                String s = stripHtml(line);
                if (!s.isEmpty()) {
                    cleaned.add(s);
                }
            }
        }
        return String.join("\n", cleaned);
    }

    private static JsonArray extractKeywords(List<String> rules) {
        JsonArray arr = new JsonArray();
        if (rules == null || rules.isEmpty()) {
            return arr;
        }
        Set<String> found = new HashSet<>();
        for (String line : rules) {
            if (line == null) {
                continue;
            }
            String clean = stripHtml(line);
            for (String kw : KNOWN_KEYWORDS) {
                if (clean.equalsIgnoreCase(kw)
                        || clean.toLowerCase(Locale.ROOT).startsWith(kw.toLowerCase(Locale.ROOT) + " ")
                        || clean.toLowerCase(Locale.ROOT).startsWith(kw.toLowerCase(Locale.ROOT) + ",")
                        || clean.toLowerCase(Locale.ROOT).startsWith(kw.toLowerCase(Locale.ROOT) + "(")) {
                    if (found.add(kw)) {
                        arr.add(kw);
                    }
                }
            }
        }
        return arr;
    }

    private static Integer parseOptionalInt(String raw) {
        if (raw == null || raw.isBlank()) {
            return null;
        }
        try {
            return Integer.parseInt(raw.trim());
        } catch (NumberFormatException ignored) {
            return null;
        }
    }

    private static void addNullableString(JsonObject obj, String key, String value) {
        if (value != null) {
            obj.addProperty(key, value);
        } else {
            obj.add(key, JsonNull.INSTANCE);
        }
    }

    private static void addNullableInt(JsonObject obj, String key, Integer value) {
        if (value != null) {
            obj.addProperty(key, value);
        } else {
            obj.add(key, JsonNull.INSTANCE);
        }
    }

    private static JsonArray toJsonArray(List<JsonObject> items) {
        JsonArray arr = new JsonArray();
        if (items != null) {
            for (JsonObject item : items) {
                arr.add(item);
            }
        }
        return arr;
    }
}
