package mage.bridge;

import com.google.gson.JsonObject;
import mage.bridge.protocol.ProtocolJson;
import mage.bridge.translator.PendingChoiceTracker;
import mage.bridge.translator.ViewTranslator;
import mage.interfaces.MageClient;
import mage.interfaces.callback.ClientCallback;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.interfaces.callback.ClientCallbackType;
import mage.utils.MageVersion;
import mage.view.AbilityPickerView;
import mage.view.ChatMessage;
import mage.view.GameClientMessage;
import mage.view.GameEndView;
import mage.view.GameView;
import mage.view.PlayerView;
import mage.view.TableClientMessage;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;

/**
 * Headless implementation of XMage's {@link MageClient} callback interface.
 * Receives callbacks from {@link mage.remote.SessionImpl}, translates them into
 * {@code mage-protocol} JSON messages, and emits them to the WebSocket sink.
 */
public class BridgeMageClient implements MageClient {

    private static final Logger LOGGER = LoggerFactory.getLogger(BridgeMageClient.class);
    private static final int MAX_LOG_HISTORY = 200;

    private final MageVersion version;
    private final Consumer<JsonObject> messageSink;
    private final PendingChoiceTracker choiceTracker;
    private final Runnable onConnectedHook;
    private final Consumer<String> onDisconnectedHook;

    private final Map<ClientCallbackType, Integer> lastMessageIds = new ConcurrentHashMap<>();
    private final Map<UUID, UUID> gameToTable = new ConcurrentHashMap<>();
    private final Map<UUID, UUID> gameToViewerPlayer = new ConcurrentHashMap<>();
    private final Map<UUID, GameView> lastGameView = new ConcurrentHashMap<>();
    private final Map<UUID, Deque<JsonObject>> gameLogs = new ConcurrentHashMap<>();
    private final Map<UUID, String> chatIdToChannel = new ConcurrentHashMap<>();
    private final AtomicLong logSeq = new AtomicLong(1);

    private final Set<UUID> activeGames = ConcurrentHashMap.newKeySet();
    private final Set<UUID> unwatchedGames = ConcurrentHashMap.newKeySet();

    private volatile UUID mainRoomChatId;
    private final Map<UUID, Boolean> gameStartedEmitted = new ConcurrentHashMap<>();

    public BridgeMageClient(
            Consumer<JsonObject> messageSink,
            PendingChoiceTracker choiceTracker,
            Runnable onConnectedHook,
            Consumer<String> onDisconnectedHook
    ) {
        this.version = new MageVersion(BridgeMageClient.class);
        this.messageSink = messageSink;
        this.choiceTracker = choiceTracker;
        this.onConnectedHook = onConnectedHook;
        this.onDisconnectedHook = onDisconnectedHook;
    }

    public void registerChatChannel(UUID chatId, String channel) {
        if (chatId != null && channel != null) {
            chatIdToChannel.put(chatId, channel);
            if ("lobby".equals(channel)) {
                this.mainRoomChatId = chatId;
            }
        }
    }

    public void unregisterChatChannel(String channel) {
        if (channel != null) {
            chatIdToChannel.entrySet().removeIf(entry -> channel.equals(entry.getValue()));
        }
    }

    public void registerWatchedGame(UUID gameId) {
        if (gameId != null) {
            unwatchedGames.remove(gameId);
            activeGames.add(gameId);
            gameStartedEmitted.put(gameId, false);
        }
    }

    public void unregisterWatchedGame(UUID gameId) {
        if (gameId != null) {
            activeGames.remove(gameId);
            unwatchedGames.add(gameId);
            gameStartedEmitted.remove(gameId);
            lastGameView.remove(gameId);
            gameLogs.remove(gameId);
            gameToTable.remove(gameId);
            gameToViewerPlayer.remove(gameId);
            choiceTracker.clear(gameId);
            unregisterChatChannel(gameId.toString());
        }
    }

    public boolean isGameActive(UUID gameId) {
        return gameId != null && !unwatchedGames.contains(gameId) && activeGames.contains(gameId);
    }

    public UUID getViewerPlayerId(UUID gameId) {
        return gameId != null ? gameToViewerPlayer.get(gameId) : null;
    }

    public GameView getLastGameView(UUID gameId) {
        return gameId != null ? lastGameView.get(gameId) : null;
    }

    @Override
    public MageVersion getVersion() {
        return version;
    }

    @Override
    public void connected(String message) {
        LOGGER.info("Connected to XMage server: {}", message);
        if (onConnectedHook != null) {
            onConnectedHook.run();
        }
    }

    @Override
    public void disconnected(boolean askToReconnect, boolean keepMySessionActive) {
        LOGGER.info("Disconnected from XMage server (askToReconnect={}, keepSession={})",
                askToReconnect, keepMySessionActive);
        activeGames.clear();
        unwatchedGames.clear();
        choiceTracker.clearAll();
        String reason = askToReconnect
                ? "Connection to remote XMage server was lost"
                : "Disconnected from remote XMage server";
        emit(ProtocolJson.remoteDisconnected(reason));
        if (onDisconnectedHook != null) {
            onDisconnectedHook.accept(reason);
        }
    }

    @Override
    public void showMessage(String message) {
        if (message == null || message.isBlank()) {
            return;
        }
        String clean = ViewTranslator.stripHtml(message);
        LOGGER.info("XMage server message: {}", clean);
        emit(ProtocolJson.chatMessage("lobby", "System", clean, System.currentTimeMillis() / 1000L));
    }

    @Override
    public void showError(String message) {
        String clean = ViewTranslator.stripHtml(message != null ? message : "Remote server error");
        LOGGER.warn("XMage server error: {}", clean);
        emit(ProtocolJson.error("xmage_error", clean));
    }

    @Override
    public void onNewConnection() {
        lastMessageIds.clear();
        gameToTable.clear();
        gameToViewerPlayer.clear();
        lastGameView.clear();
        gameLogs.clear();
        gameStartedEmitted.clear();
        activeGames.clear();
        unwatchedGames.clear();
        choiceTracker.clearAll();
    }

    @Override
    public synchronized void onCallback(ClientCallback callback) {
        if (callback == null || callback.getMethod() == null) {
            return;
        }
        try {
            callback.decompressData();
        } catch (Exception ex) {
            LOGGER.warn("Failed to decompress XMage callback {}: {}", callback.getMethod(), ex.getMessage());
            return;
        }

        ClientCallbackMethod method = callback.getMethod();
        if (isOutdatedUpdate(callback)) {
            LOGGER.debug("Ignoring outdated XMage callback {} (msgId={})", method, callback.getMessageId());
            return;
        }

        UUID objectId = callback.getObjectId();
        Object data = callback.getData();

        try {
            switch (method) {
                case START_GAME -> handleStartGame(objectId, data);
                case WATCHGAME -> handleWatchGame(objectId, data);
                case GAME_INIT -> handleGameInit(objectId, data);
                case GAME_UPDATE -> handleGameUpdate(objectId, data, null, false);
                case GAME_UPDATE_AND_INFORM -> handleGameUpdateAndInform(objectId, data);
                case GAME_SELECT -> handleGameSelect(objectId, data);
                case GAME_ASK -> handleGameAsk(objectId, data);
                case GAME_TARGET -> handleGameTarget(objectId, data);
                case GAME_CHOOSE_ABILITY -> handleChooseAbility(objectId, data);
                case GAME_CHOOSE_CHOICE -> handleChooseChoice(objectId, data);
                case GAME_CHOOSE_PILE -> handleChoosePile(objectId, data);
                case GAME_GET_AMOUNT, GAME_PLAY_XMANA, GAME_GET_MULTI_AMOUNT -> handleGetAmount(objectId, method, data);
                case GAME_PLAY_MANA -> handlePlayMana(objectId, data);
                case GAME_OVER -> handleGameOver(objectId, data);
                case END_GAME_INFO -> handleEndGameInfo(objectId, data);
                case GAME_ERROR -> emit(ProtocolJson.error("game_error",
                        data != null ? ViewTranslator.stripHtml(data.toString()) : "Game error"));
                case GAME_INFORM_PERSONAL -> handlePersonalInform(objectId, data);
                case CHATMESSAGE -> handleChatMessage(objectId, data);
                case SERVER_MESSAGE -> handleServerMessage(data);
                case SHOW_USERMESSAGE -> handleShowUserMessage(data);
                case JOINED_TABLE -> handleJoinedTable(data);
                default -> LOGGER.debug("Unhandled XMage callback method: {}", method);
            }
        } catch (Exception ex) {
            LOGGER.error("Error processing XMage callback {}: {}", method, ex.getMessage(), ex);
            emit(ProtocolJson.error("callback_error", "Error handling " + method + ": " + ex.getMessage()));
        }
    }

    private boolean isOutdatedUpdate(ClientCallback callback) {
        ClientCallbackType type = callback.getMethod().getType();
        if (type == null || type == ClientCallbackType.CLIENT_SIDE_EVENT) {
            return false;
        }
        int lastAny = lastMessageIds.values().stream().mapToInt(Integer::intValue).max().orElse(0);
        if (lastAny > callback.getMessageId() && type.mustIgnoreOnOutdated()) {
            return true;
        }
        if (!type.canComeInAnyOrder()) {
            lastMessageIds.put(type, callback.getMessageId());
        }
        return false;
    }

    private void handleStartGame(UUID objectId, Object data) {
        UUID gameId = objectId;
        UUID tableId = null;
        UUID playerId = null;
        if (data instanceof TableClientMessage tcm) {
            if (tcm.getGameId() != null) {
                gameId = tcm.getGameId();
            }
            tableId = tcm.getCurrentTableId();
            playerId = tcm.getPlayerId();
        }
        if (gameId != null) {
            unwatchedGames.remove(gameId);
            activeGames.add(gameId);
            if (tableId != null) {
                gameToTable.put(gameId, tableId);
            }
            if (playerId != null) {
                gameToViewerPlayer.put(gameId, playerId);
            }
            gameStartedEmitted.put(gameId, false);
        }
    }

    private void handleWatchGame(UUID objectId, Object data) {
        UUID gameId = objectId;
        UUID tableId = null;
        if (data instanceof TableClientMessage tcm) {
            tableId = tcm.getCurrentTableId();
            if (tcm.getGameId() != null) {
                gameId = tcm.getGameId();
            }
        }
        if (gameId != null && !unwatchedGames.contains(gameId)) {
            activeGames.add(gameId);
            if (tableId != null) {
                gameToTable.put(gameId, tableId);
            }
            gameStartedEmitted.putIfAbsent(gameId, false);
        }
    }

    private void handleGameInit(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameView gv)) {
            return;
        }
        updateViewerFromGameView(gameId, gv);
        lastGameView.put(gameId, gv);
        JsonObject translated = ViewTranslator.translateGameView(
                gameId, gv, choiceTracker.getActiveView(gameId), snapshotLogs(gameId), false, null);
        UUID tableId = gameToTable.get(gameId);
        UUID viewerId = gameToViewerPlayer.get(gameId);
        gameStartedEmitted.put(gameId, true);
        emit(ProtocolJson.gameStarted(
                gameId.toString(),
                tableId != null ? tableId.toString() : "",
                viewerId != null ? viewerId.toString() : null,
                translated
        ));
    }

    private void handleGameUpdateAndInform(UUID gameId, Object data) {
        if (!isGameActive(gameId)) {
            return;
        }
        if (data instanceof GameClientMessage msg) {
            if (msg.getMessage() != null && !msg.getMessage().isBlank()) {
                appendGameLogAndEmit(gameId, msg.getGameView(), msg.getMessage());
            }
            handleGameUpdate(gameId, msg.getGameView(), null, false);
        }
    }

    private void handleGameUpdate(UUID gameId, Object data, JsonObject pendingChoiceOverride, boolean keepExistingChoice) {
        if (!isGameActive(gameId)) {
            return;
        }
        GameView gv = (data instanceof GameView) ? (GameView) data : lastGameView.get(gameId);
        if (gv != null) {
            updateViewerFromGameView(gameId, gv);
            lastGameView.put(gameId, gv);
        }
        JsonObject pendingChoice = pendingChoiceOverride != null
                ? pendingChoiceOverride
                : (keepExistingChoice ? choiceTracker.getActiveView(gameId) : null);

        JsonObject translated = ViewTranslator.translateGameView(
                gameId, gv, pendingChoice, snapshotLogs(gameId), false, null);

        if (!Boolean.TRUE.equals(gameStartedEmitted.get(gameId))) {
            gameStartedEmitted.put(gameId, true);
            UUID tableId = gameToTable.get(gameId);
            UUID viewerId = gameToViewerPlayer.get(gameId);
            emit(ProtocolJson.gameStarted(
                    gameId.toString(),
                    tableId != null ? tableId.toString() : "",
                    viewerId != null ? viewerId.toString() : null,
                    translated
            ));
        } else {
            emit(ProtocolJson.gameState(gameId.toString(), translated));
        }
    }

    private void handleGameSelect(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordGameSelect(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleGameAsk(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordGameAsk(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleGameTarget(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordGameTarget(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleChooseAbility(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof AbilityPickerView picker)) {
            return;
        }
        updateViewerFromGameView(gameId, picker.getGameView());
        String playerId = resolvePlayerId(gameId, picker.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordChooseAbility(gameId, playerId, picker);
        handleGameUpdate(gameId, picker.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleChooseChoice(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordChooseChoice(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleChoosePile(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordChoosePile(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleGetAmount(UUID gameId, ClientCallbackMethod method, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordGetAmount(gameId, playerId, method, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handlePlayMana(UUID gameId, Object data) {
        if (!isGameActive(gameId) || !(data instanceof GameClientMessage msg)) {
            return;
        }
        updateViewerFromGameView(gameId, msg.getGameView());
        String playerId = resolvePlayerId(gameId, msg.getGameView());
        PendingChoiceTracker.PendingPrompt prompt = choiceTracker.recordPlayMana(gameId, playerId, msg);
        handleGameUpdate(gameId, msg.getGameView(), prompt.getPendingChoiceView(), true);
    }

    private void handleGameOver(UUID gameId, Object data) {
        if (!isGameActive(gameId)) {
            return;
        }
        choiceTracker.clear(gameId);
        GameView gv = lastGameView.get(gameId);
        String reason = "Game Over";
        if (data instanceof GameClientMessage msg) {
            if (msg.getGameView() != null) {
                gv = msg.getGameView();
                lastGameView.put(gameId, gv);
            }
            if (msg.getMessage() != null && !msg.getMessage().isBlank()) {
                reason = ViewTranslator.stripHtml(msg.getMessage());
            }
        }
        String winnerId = null;
        String winnerName = null;
        if (gv != null && gv.getPlayers() != null) {
            for (PlayerView pv : gv.getPlayers()) {
                if (pv != null && !pv.hasLeft() && pv.getLife() > 0) {
                    winnerId = pv.getPlayerId() != null ? pv.getPlayerId().toString() : null;
                    winnerName = pv.getName();
                    break;
                }
            }
        }
        JsonObject translated = ViewTranslator.translateGameView(
                gameId, gv, null, snapshotLogs(gameId), true, winnerId);
        emit(ProtocolJson.gameOver(gameId.toString(), winnerId, winnerName, reason, translated));
    }

    private void handleEndGameInfo(UUID gameId, Object data) {
        if (!(data instanceof GameEndView endView)) {
            return;
        }
        String info = endView.getGameInfo() != null ? ViewTranslator.stripHtml(endView.getGameInfo()) : "Game ended";
        if (gameId != null) {
            if (!isGameActive(gameId)) {
                return;
            }
            appendGameLogAndEmit(gameId, lastGameView.get(gameId), info);
        } else {
            emit(ProtocolJson.chatMessage("lobby", "System", info, System.currentTimeMillis() / 1000L));
        }
    }

    private void handlePersonalInform(UUID gameId, Object data) {
        if (!isGameActive(gameId)) {
            return;
        }
        if (data instanceof GameClientMessage msg && msg.getMessage() != null) {
            appendGameLogAndEmit(gameId, msg.getGameView(), msg.getMessage());
        }
    }

    private void handleChatMessage(UUID chatId, Object data) {
        if (!(data instanceof ChatMessage chat)) {
            return;
        }
        String channel = (chatId != null && chatIdToChannel.containsKey(chatId))
                ? chatIdToChannel.get(chatId)
                : ((chatId != null && chatId.equals(mainRoomChatId)) ? "lobby" : "lobby");

        if (chat.getMessageType() == ChatMessage.MessageType.GAME && !"lobby".equals(channel)) {
            try {
                UUID gameId = UUID.fromString(channel);
                if (!isGameActive(gameId)) {
                    return;
                }
                appendGameLogAndEmit(gameId, lastGameView.get(gameId), chat.getMessage());
                return;
            } catch (IllegalArgumentException ignored) {
                // fall through to chat_message
            }
        }
        emit(ViewTranslator.translateChatMessage(channel, chat));
    }

    private void handleServerMessage(Object data) {
        if (data instanceof ChatMessage chat) {
            emit(ViewTranslator.translateChatMessage("lobby", chat));
        } else if (data != null) {
            emit(ProtocolJson.chatMessage("lobby", "Server", ViewTranslator.stripHtml(data.toString()),
                    System.currentTimeMillis() / 1000L));
        }
    }

    @SuppressWarnings("unchecked")
    private void handleShowUserMessage(Object data) {
        if (data instanceof List<?> list && list.size() >= 2) {
            String title = ViewTranslator.stripHtml(String.valueOf(list.get(0)));
            String body = ViewTranslator.stripHtml(String.valueOf(list.get(1)));
            emit(ProtocolJson.chatMessage("lobby", title.isEmpty() ? "Server" : title, body,
                    System.currentTimeMillis() / 1000L));
        }
    }

    private void handleJoinedTable(Object data) {
        if (data instanceof TableClientMessage tcm && tcm.getCurrentTableId() != null) {
            LOGGER.info("Joined XMage table {}", tcm.getCurrentTableId());
        }
    }

    private void updateViewerFromGameView(UUID gameId, GameView gv) {
        if (gameId == null || gv == null) {
            return;
        }
        PlayerView me = gv.getMyPlayer();
        if (me != null && me.getPlayerId() != null) {
            gameToViewerPlayer.put(gameId, me.getPlayerId());
        }
    }

    private String resolvePlayerId(UUID gameId, GameView gv) {
        if (gv != null && gv.getMyPlayer() != null && gv.getMyPlayer().getPlayerId() != null) {
            return gv.getMyPlayer().getPlayerId().toString();
        }
        UUID known = gameToViewerPlayer.get(gameId);
        return known != null ? known.toString() : "";
    }

    private void appendGameLogAndEmit(UUID gameId, GameView gv, String rawText) {
        if (gameId == null || rawText == null || rawText.isBlank()) {
            return;
        }
        String text = ViewTranslator.stripHtml(rawText);
        if (text.isEmpty()) {
            return;
        }
        int turn = gv != null ? Math.max(0, gv.getTurn()) : 0;
        String phase = gv != null ? ViewTranslator.translatePhase(gv.getPhase()) : "";
        long seq = logSeq.getAndIncrement();

        JsonObject entry = ProtocolJson.gameLogEntry(seq, turn, phase, text);
        Deque<JsonObject> deque = gameLogs.computeIfAbsent(gameId, k -> new ArrayDeque<>());
        synchronized (deque) {
            deque.addLast(entry);
            while (deque.size() > MAX_LOG_HISTORY) {
                deque.removeFirst();
            }
        }
        emit(ProtocolJson.gameEvent(gameId.toString(), seq, turn, phase, text));
    }

    private List<JsonObject> snapshotLogs(UUID gameId) {
        Deque<JsonObject> deque = gameLogs.get(gameId);
        if (deque == null) {
            return List.of();
        }
        synchronized (deque) {
            return new ArrayList<>(deque);
        }
    }

    private void emit(JsonObject msg) {
        if (messageSink != null && msg != null) {
            messageSink.accept(msg);
        }
    }
}
