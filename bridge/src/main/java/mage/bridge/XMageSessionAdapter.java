package mage.bridge;

import com.google.gson.JsonObject;
import com.google.gson.JsonSyntaxException;
import mage.bridge.protocol.ProtocolJson;
import mage.bridge.translator.ActionTranslator;
import mage.bridge.translator.PendingChoiceTracker;
import mage.bridge.translator.ViewTranslator;
import mage.cards.decks.DeckCardLists;
import mage.constants.MatchTimeLimit;
import mage.constants.RangeOfInfluence;
import mage.constants.SkillLevel;
import mage.game.match.MatchOptions;
import mage.interfaces.MageClient;
import mage.players.PlayerType;
import mage.players.net.UserData;
import mage.remote.Connection;
import mage.remote.MageRemoteException;
import mage.remote.Session;
import mage.remote.SessionImpl;
import mage.view.RoomUsersView;
import mage.view.TableView;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.util.Collection;
import java.util.Collections;
import java.util.Map;
import java.util.Optional;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * Per-WebSocket-client adapter wrapping an official XMage {@link Session} ({@link SessionImpl})
 * and {@link BridgeMageClient}. Routes {@code mage-protocol} + {@code connect_remote} JSON
 * commands to XMage JBoss Remoting RPCs on a dedicated per-session executor thread.
 */
public class XMageSessionAdapter implements AutoCloseable {

    private static final Logger LOGGER = LoggerFactory.getLogger(XMageSessionAdapter.class);
    public static final int DEFAULT_XMAGE_PORT = 17171;

    private final Consumer<JsonObject> messageSink;
    private final Function<MageClient, Session> sessionFactory;
    private final PendingChoiceTracker choiceTracker = new PendingChoiceTracker();
    private final ActionTranslator actionTranslator = new ActionTranslator(choiceTracker);
    private final ExecutorService rpcExecutor;
    private final boolean asyncRpc;

    private final BridgeMageClient mageClient;
    private volatile Session session;
    private volatile String connectedHost;
    private volatile int connectedPort = DEFAULT_XMAGE_PORT;
    private volatile String connectedUsername;
    private volatile UUID mainRoomId;
    private volatile UUID mainRoomChatId;
    private volatile UUID watchedGameId;
    private final Map<String, UUID> channelToChatId = new ConcurrentHashMap<>();

    public XMageSessionAdapter(Consumer<JsonObject> messageSink) {
        this(messageSink, SessionImpl::new, true);
    }

    /**
     * Package/test constructor allowing injection of a mock {@link Session} and synchronous execution.
     */
    public XMageSessionAdapter(
            Consumer<JsonObject> messageSink,
            Function<MageClient, Session> sessionFactory,
            boolean asyncRpc
    ) {
        this.messageSink = messageSink;
        this.sessionFactory = sessionFactory;
        this.asyncRpc = asyncRpc;
        this.rpcExecutor = asyncRpc
                ? Executors.newSingleThreadExecutor(r -> {
                    Thread t = new Thread(r, "xmage-bridge-rpc");
                    t.setDaemon(true);
                    return t;
                })
                : null;
        this.mageClient = new BridgeMageClient(
                messageSink,
                choiceTracker,
                this::onRemoteConnectedCallback,
                reason -> {
                    this.connectedHost = null;
                    this.watchedGameId = null;
                }
        );
    }

    public BridgeMageClient getMageClient() {
        return mageClient;
    }

    public PendingChoiceTracker getChoiceTracker() {
        return choiceTracker;
    }

    public boolean isRemoteConnected() {
        Session s = this.session;
        return s != null && s.isConnected();
    }

    /**
     * Parses and dispatches an incoming WebSocket text frame.
     */
    public void handleRawMessage(String rawJson) {
        JsonObject msg;
        try {
            msg = ProtocolJson.parseObject(rawJson);
        } catch (JsonSyntaxException ex) {
            emit(ProtocolJson.error("invalid_json", "Malformed JSON: " + ex.getMessage()));
            return;
        }
        String type = ProtocolJson.getString(msg, "type", "");
        if ("ping".equals(type)) {
            long seq = ProtocolJson.getLong(msg, "seq", 0L);
            emit(ProtocolJson.pong(seq));
            return;
        }
        dispatch(() -> handleMessageInternal(type, msg));
    }

    private void handleMessageInternal(String type, JsonObject msg) {
        try {
            switch (type) {
                case "connect_remote" -> handleConnectRemote(msg);
                case "disconnect_remote" -> handleDisconnectRemote("Client requested disconnect");
                case "authenticate" -> handleAuthenticate(msg);
                case "get_lobby" -> handleGetLobby();
                case "create_table" -> handleCreateTable(msg);
                case "join_table" -> handleJoinTable(msg);
                case "leave_table" -> handleLeaveTable(msg);
                case "submit_deck" -> handleSubmitDeck(msg);
                case "start_table" -> handleStartTable(msg);
                case "spectate_game" -> handleSpectateGame(msg);
                case "stop_spectating" -> handleStopSpectating(msg);
                case "game_action" -> handleGameAction(msg);
                case "chat" -> handleChat(msg);
                default -> emit(ProtocolJson.error("unknown_message", "Unsupported message type: " + type));
            }
        } catch (IllegalArgumentException ex) {
            emit(ProtocolJson.error("invalid_request", ex.getMessage()));
        } catch (Exception ex) {
            LOGGER.error("Failed handling bridge message '{}': {}", type, ex.getMessage(), ex);
            emit(ProtocolJson.error("bridge_error", ex.getMessage() != null ? ex.getMessage() : ex.getClass().getSimpleName()));
        }
    }

    private void handleConnectRemote(JsonObject msg) {
        String host = ProtocolJson.getString(msg, "host", "").trim();
        int port = ProtocolJson.getInt(msg, "port", DEFAULT_XMAGE_PORT);
        String username = ProtocolJson.getString(msg, "username", "").trim();
        String password = ProtocolJson.getString(msg, "password", "");
        boolean register = ProtocolJson.getBoolean(msg, "register", false);
        String email = ProtocolJson.getString(msg, "email", "");

        if (host.isEmpty()) {
            emit(ProtocolJson.error("invalid_request", "connect_remote requires a non-empty host"));
            return;
        }
        if (port <= 0 || port > 65535) {
            emit(ProtocolJson.error("invalid_request", "connect_remote port must be between 1 and 65535"));
            return;
        }
        if (username.isEmpty()) {
            emit(ProtocolJson.error("invalid_request", "connect_remote requires a non-empty username"));
            return;
        }

        // Cleanly disconnect any prior remote XMage session
        disconnectQuietly();

        Connection conn = buildConnection(host, port, username, password, email);
        Session newSession = sessionFactory.apply(mageClient);
        this.session = newSession;
        this.connectedHost = host;
        this.connectedPort = port;
        this.connectedUsername = username;

        if (register) {
            boolean registered = newSession.sendAuthRegister(conn);
            if (!registered) {
                String err = nonEmpty(newSession.getLastError(), "Registration failed on " + host + ":" + port);
                emit(ProtocolJson.error("remote_register_failed", err));
                return;
            }
        }

        boolean connected = newSession.connectStart(conn);
        if (!connected) {
            String err = nonEmpty(newSession.getLastError(),
                    "Could not connect to XMage server at " + host + ":" + port);
            this.session = null;
            this.connectedHost = null;
            emit(ProtocolJson.error("remote_connect_failed", err));
            return;
        }

        String serverVersion = nonEmpty(newSession.getVersionInfo(), mageClient.getVersion().toString(false));
        emit(ProtocolJson.remoteConnected(host, port, username, serverVersion));
        emit(ProtocolJson.authenticated(nonEmpty(newSession.getSessionId(), UUID.randomUUID().toString()), username));

        // Join main room chat and push initial lobby snapshot
        initializeRoomAndLobby(newSession);
    }

    private void onRemoteConnectedCallback() {
        // Primary emission happens deterministically after connectStart returns true.
        LOGGER.debug("MageClient connected hook invoked for {}@{}:{}", connectedUsername, connectedHost, connectedPort);
    }

    private void initializeRoomAndLobby(Session activeSession) {
        try {
            UUID roomId = activeSession.getMainRoomId();
            this.mainRoomId = roomId;
            if (roomId != null) {
                Optional<UUID> chatOpt = activeSession.getRoomChatId(roomId);
                if (chatOpt.isPresent()) {
                    UUID chatId = chatOpt.get();
                    this.mainRoomChatId = chatId;
                    channelToChatId.put("lobby", chatId);
                    mageClient.registerChatChannel(chatId, "lobby");
                    activeSession.joinChat(chatId);
                }
            }
            pushLobbyState(activeSession);
        } catch (Exception ex) {
            LOGGER.warn("Post-connect lobby initialization warning: {}", ex.getMessage());
        }
    }

    private void handleDisconnectRemote(String reason) {
        boolean wasConnected = isRemoteConnected();
        disconnectQuietly();
        if (wasConnected) {
            emit(ProtocolJson.remoteDisconnected(reason));
        }
    }

    private void handleAuthenticate(JsonObject msg) {
        String username = ProtocolJson.getString(msg, "username", "").trim();
        if (isRemoteConnected()) {
            emit(ProtocolJson.authenticated(
                    nonEmpty(session.getSessionId(), ""),
                    nonEmpty(connectedUsername, username)));
        } else {
            emit(ProtocolJson.error("not_connected",
                    "Bridge is not connected to a remote XMage server yet. Send connect_remote first."));
        }
    }

    private void handleGetLobby() {
        Session activeSession = requireConnectedSession();
        pushLobbyState(activeSession);
    }

    private void pushLobbyState(Session activeSession) {
        UUID roomId = resolveMainRoomId(activeSession);
        Collection<RoomUsersView> users = Collections.emptyList();
        Collection<TableView> tables = Collections.emptyList();
        if (roomId != null) {
            try {
                Collection<RoomUsersView> fetchedUsers = activeSession.getRoomUsers(roomId);
                if (fetchedUsers != null) {
                    users = fetchedUsers;
                }
            } catch (MageRemoteException ex) {
                LOGGER.warn("getRoomUsers failed: {}", ex.getMessage());
            }
            try {
                Collection<TableView> fetchedTables = activeSession.getTables(roomId);
                if (fetchedTables != null) {
                    tables = fetchedTables;
                }
            } catch (MageRemoteException ex) {
                LOGGER.warn("getTables failed: {}", ex.getMessage());
            }
        }
        emit(ProtocolJson.lobbyState(ViewTranslator.translateLobbyState(users, tables)));
    }

    private void handleCreateTable(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID roomId = resolveMainRoomId(activeSession);
        if (roomId == null) {
            emit(ProtocolJson.error("room_unavailable", "Remote server main room ID is unavailable"));
            return;
        }

        String name = ProtocolJson.getString(msg, "name", "Bridge Table");
        String format = ProtocolJson.getString(msg, "format", "freeform");
        int maxPlayers = Math.max(2, Math.min(10, ProtocolJson.getInt(msg, "max_players", 2)));
        boolean vsAi = ProtocolJson.getBoolean(msg, "vs_ai", false);

        String gameType = ViewTranslator.mapDeckFormatToXMageGameType(format, maxPlayers);
        String deckType = ViewTranslator.mapDeckFormatToXMageDeckType(format);

        MatchOptions options = new MatchOptions(name, gameType, maxPlayers > 2);
        options.setDeckType(deckType);
        options.setWinsNeeded(1);
        options.setMatchTimeLimit(MatchTimeLimit.MIN__25);
        options.setRange(RangeOfInfluence.ALL);
        options.setSkillLevel(SkillLevel.CASUAL);
        options.setSpectatorsAllowed(true);
        options.setRollbackTurnsAllowed(false);

        options.getPlayerTypes().add(PlayerType.HUMAN);
        for (int i = 1; i < maxPlayers; i++) {
            options.getPlayerTypes().add(vsAi ? PlayerType.COMPUTER_MAD : PlayerType.HUMAN);
        }

        TableView created = activeSession.createTable(roomId, options);
        if (created == null) {
            emit(ProtocolJson.error("create_table_failed",
                    nonEmpty(activeSession.getLastError(), "Remote server rejected create_table")));
            return;
        }

        JsonObject deckJson = ProtocolJson.getObject(msg, "deck");
        if (deckJson != null) {
            DeckCardLists deck = ViewTranslator.translateDeckList(deckJson);
            activeSession.joinTable(roomId, created.getTableId(), connectedUsername, PlayerType.HUMAN, 1, deck, "");
            if (vsAi) {
                activeSession.joinTable(roomId, created.getTableId(), "Computer", PlayerType.COMPUTER_MAD, 5, deck, "");
            }
        }

        emit(ProtocolJson.tableUpdated(ViewTranslator.translateTableView(created)));
        pushLobbyState(activeSession);
    }

    private void handleJoinTable(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID roomId = resolveMainRoomId(activeSession);
        UUID tableId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "table_id", null), "table_id");
        JsonObject deckJson = ProtocolJson.getObject(msg, "deck");
        DeckCardLists deck = deckJson != null ? ViewTranslator.translateDeckList(deckJson) : new DeckCardLists();
        String password = ProtocolJson.getString(msg, "password", "");

        boolean ok = activeSession.joinTable(roomId, tableId, connectedUsername, PlayerType.HUMAN, 1, deck, password);
        if (!ok) {
            emit(ProtocolJson.error("join_table_failed",
                    nonEmpty(activeSession.getLastError(), "Failed to join table " + tableId)));
            return;
        }
        activeSession.getTable(roomId, tableId)
                .ifPresent(tv -> emit(ProtocolJson.tableUpdated(ViewTranslator.translateTableView(tv))));
        pushLobbyState(activeSession);
    }

    private void handleLeaveTable(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID roomId = resolveMainRoomId(activeSession);
        UUID tableId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "table_id", null), "table_id");
        boolean ok = activeSession.leaveTable(roomId, tableId);
        if (!ok) {
            emit(ProtocolJson.error("leave_table_failed",
                    nonEmpty(activeSession.getLastError(), "Failed to leave table " + tableId)));
            return;
        }
        pushLobbyState(activeSession);
    }

    private void handleSubmitDeck(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID tableId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "table_id", null), "table_id");
        JsonObject deckJson = ProtocolJson.getObject(msg, "deck");
        if (deckJson == null) {
            throw new IllegalArgumentException("submit_deck requires a deck object");
        }
        DeckCardLists deck = ViewTranslator.translateDeckList(deckJson);
        boolean ok = activeSession.submitDeck(tableId, deck);
        if (!ok) {
            emit(ProtocolJson.error("submit_deck_failed",
                    nonEmpty(activeSession.getLastError(), "Remote server rejected deck submission")));
        }
    }

    private void handleStartTable(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID roomId = resolveMainRoomId(activeSession);
        UUID tableId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "table_id", null), "table_id");
        boolean ok = activeSession.startMatch(roomId, tableId);
        if (!ok) {
            emit(ProtocolJson.error("start_table_failed",
                    nonEmpty(activeSession.getLastError(), "Failed to start match for table " + tableId)));
        }
    }

    private void handleSpectateGame(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID gameId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "game_id", null), "game_id");

        UUID previousWatched = this.watchedGameId;
        if (previousWatched != null && !previousWatched.equals(gameId)) {
            stopWatchingInternal(activeSession, previousWatched);
        }

        this.watchedGameId = gameId;
        mageClient.registerWatchedGame(gameId);

        boolean ok = activeSession.watchGame(gameId);
        if (!ok) {
            if (gameId.equals(this.watchedGameId)) {
                this.watchedGameId = null;
            }
            mageClient.unregisterWatchedGame(gameId);
            emit(ProtocolJson.error("spectate_failed",
                    nonEmpty(activeSession.getLastError(), "Failed to spectate game " + gameId)));
            return;
        }
        activeSession.getGameChatId(gameId).ifPresent(chatId -> {
            channelToChatId.put(gameId.toString(), chatId);
            mageClient.registerChatChannel(chatId, gameId.toString());
            activeSession.joinChat(chatId);
        });
    }

    private void handleStopSpectating(JsonObject msg) {
        String rawGameId = ProtocolJson.getString(msg, "game_id", null);
        UUID targetGameId = (rawGameId != null && !rawGameId.isBlank())
                ? ActionTranslator.parseUuid(rawGameId, "game_id")
                : this.watchedGameId;
        if (targetGameId == null) {
            return;
        }
        Session activeSession = this.session;
        stopWatchingInternal(activeSession, targetGameId);
    }

    private void stopWatchingInternal(Session activeSession, UUID gameId) {
        if (gameId == null) {
            return;
        }
        if (gameId.equals(this.watchedGameId)) {
            this.watchedGameId = null;
        }
        mageClient.unregisterWatchedGame(gameId);
        UUID chatId = channelToChatId.remove(gameId.toString());
        if (activeSession != null && activeSession.isConnected()) {
            if (chatId != null) {
                try {
                    activeSession.leaveChat(chatId);
                } catch (Exception ex) {
                    LOGGER.debug("leaveChat failed while stopping spectate for {}: {}", gameId, ex.getMessage());
                }
            }
            try {
                activeSession.stopWatching(gameId);
            } catch (Exception ex) {
                LOGGER.debug("stopWatching failed for {}: {}", gameId, ex.getMessage());
            }
        }
    }

    private void handleGameAction(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        UUID gameId = ActionTranslator.parseUuid(ProtocolJson.getString(msg, "game_id", null), "game_id");
        JsonObject actionObj = ProtocolJson.getObject(msg, "action");
        UUID playerId = mageClient.getViewerPlayerId(gameId);
        boolean ok = actionTranslator.executeAction(activeSession, gameId, playerId, actionObj);
        if (!ok) {
            emit(ProtocolJson.error("game_action_failed",
                    nonEmpty(activeSession.getLastError(), "Failed to send game action")));
        }
    }

    private void handleChat(JsonObject msg) {
        Session activeSession = requireConnectedSession();
        String channel = ProtocolJson.getString(msg, "channel", "lobby");
        String text = ProtocolJson.getString(msg, "text", "");
        if (text.isBlank()) {
            return;
        }
        UUID chatId = resolveChatId(activeSession, channel);
        if (chatId == null) {
            emit(ProtocolJson.error("chat_unavailable", "No XMage chat room available for channel: " + channel));
            return;
        }
        activeSession.sendChatMessage(chatId, text);
    }

    private UUID resolveChatId(Session activeSession, String channel) {
        UUID cached = channelToChatId.get(channel);
        if (cached != null) {
            return cached;
        }
        if ("lobby".equals(channel)) {
            if (mainRoomChatId != null) {
                return mainRoomChatId;
            }
            UUID roomId = resolveMainRoomId(activeSession);
            if (roomId != null) {
                Optional<UUID> roomChat = activeSession.getRoomChatId(roomId);
                if (roomChat.isPresent()) {
                    mainRoomChatId = roomChat.get();
                    channelToChatId.put("lobby", mainRoomChatId);
                    mageClient.registerChatChannel(mainRoomChatId, "lobby");
                    return mainRoomChatId;
                }
            }
            return null;
        }
        try {
            UUID gameOrTableId = UUID.fromString(channel);
            Optional<UUID> gameChat = activeSession.getGameChatId(gameOrTableId);
            if (gameChat.isPresent()) {
                channelToChatId.put(channel, gameChat.get());
                mageClient.registerChatChannel(gameChat.get(), channel);
                return gameChat.get();
            }
            Optional<UUID> tableChat = activeSession.getTableChatId(gameOrTableId);
            if (tableChat.isPresent()) {
                channelToChatId.put(channel, tableChat.get());
                mageClient.registerChatChannel(tableChat.get(), channel);
                return tableChat.get();
            }
        } catch (IllegalArgumentException ignored) {
            // channel is not a UUID
        }
        return mainRoomChatId;
    }

    private UUID resolveMainRoomId(Session activeSession) {
        if (mainRoomId == null) {
            mainRoomId = activeSession.getMainRoomId();
        }
        return mainRoomId;
    }

    private Session requireConnectedSession() {
        Session active = this.session;
        if (active == null || !active.isConnected()) {
            throw new IllegalStateException("Not connected to a remote XMage server. Send connect_remote first.");
        }
        return active;
    }

    public static Connection buildConnection(String host, int port, String username, String password, String email) {
        Connection conn = new Connection();
        conn.setHost(host);
        conn.setPort(port);
        conn.setUsername(username);
        conn.setPassword(password != null ? password : "");
        conn.setEmail(email != null ? email : "");
        conn.setProxyType(Connection.ProxyType.NONE);
        conn.setUserData(UserData.getDefaultUserDataView());
        conn.setUserIdStr("mage-bridge-" + UUID.nameUUIDFromBytes(username.getBytes()));
        return conn;
    }

    private void disconnectQuietly() {
        Session old = this.session;
        UUID oldWatched = this.watchedGameId;
        this.session = null;
        this.connectedHost = null;
        this.mainRoomId = null;
        this.mainRoomChatId = null;
        this.watchedGameId = null;
        this.channelToChatId.clear();
        this.choiceTracker.clearAll();
        if (oldWatched != null) {
            mageClient.unregisterWatchedGame(oldWatched);
        }
        if (old != null) {
            try {
                old.connectStop(false, false);
            } catch (Exception ex) {
                LOGGER.debug("Error closing XMage session: {}", ex.getMessage());
            }
        }
    }

    private void dispatch(Runnable task) {
        if (asyncRpc && rpcExecutor != null) {
            rpcExecutor.submit(task);
        } else {
            task.run();
        }
    }

    private void emit(JsonObject obj) {
        if (messageSink != null && obj != null) {
            messageSink.accept(obj);
        }
    }

    private static String nonEmpty(String value, String fallback) {
        return (value != null && !value.isBlank()) ? value : fallback;
    }

    @Override
    public void close() {
        disconnectQuietly();
        if (rpcExecutor != null) {
            rpcExecutor.shutdownNow();
        }
    }
}
