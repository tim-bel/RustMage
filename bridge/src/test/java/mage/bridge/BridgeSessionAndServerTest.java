package mage.bridge;

import com.google.gson.JsonObject;
import mage.bridge.protocol.ProtocolJson;
import mage.constants.TableState;
import mage.interfaces.callback.ClientCallback;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.remote.Connection;
import mage.remote.Session;
import mage.view.GameClientMessage;
import mage.view.GameView;
import mage.view.PlayerView;
import mage.view.TableClientMessage;
import mage.view.TableView;
import org.junit.jupiter.api.Test;
import org.mockito.InOrder;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.TimeUnit;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.*;

class BridgeSessionAndServerTest {

    @Test
    void sessionAdapterConnectsRoutesLobbyAndHandlesGameCallbacks() throws Exception {
        List<JsonObject> emitted = new ArrayList<>();
        Session mockSession = mock(Session.class);
        UUID mainRoomId = UUID.randomUUID();
        UUID roomChatId = UUID.randomUUID();
        UUID tableId = UUID.randomUUID();
        UUID gameId = UUID.randomUUID();
        UUID playerId = UUID.randomUUID();

        when(mockSession.connectStart(any(Connection.class))).thenReturn(true);
        when(mockSession.isConnected()).thenReturn(true);
        when(mockSession.getSessionId()).thenReturn("xmage-sess-42");
        when(mockSession.getVersionInfo()).thenReturn("1.4.63-V2");
        when(mockSession.getMainRoomId()).thenReturn(mainRoomId);
        when(mockSession.getRoomChatId(mainRoomId)).thenReturn(Optional.of(roomChatId));
        when(mockSession.getRoomUsers(mainRoomId)).thenReturn(List.of());

        TableView mockTable = mock(TableView.class);
        when(mockTable.getTableId()).thenReturn(tableId);
        when(mockTable.getTableName()).thenReturn("Friday Duel");
        when(mockTable.getControllerName()).thenReturn("Planeswalker");
        when(mockTable.getDeckType()).thenReturn("Constructed - Standard");
        when(mockTable.getGameType()).thenReturn("Two Player Duel");
        when(mockTable.getTableState()).thenReturn(TableState.WAITING);
        when(mockTable.getSeats()).thenReturn(List.of());
        when(mockTable.getGames()).thenReturn(List.of());
        when(mockSession.getTables(mainRoomId)).thenReturn(List.of(mockTable));
        when(mockSession.sendPlayerUUID(any(), any())).thenReturn(true);

        try (XMageSessionAdapter adapter = new XMageSessionAdapter(emitted::add, client -> mockSession, false)) {
            // 1. connect_remote -> remote_connected + authenticated + lobby_state
            adapter.handleRawMessage("""
                    {"type":"connect_remote","host":"xmage.today","port":17171,"username":"Planeswalker","password":""}
                    """);

            assertTrue(emitted.size() >= 3);
            assertEquals("remote_connected", emitted.get(0).get("type").getAsString());
            assertEquals("xmage.today", emitted.get(0).get("host").getAsString());
            assertEquals(17171, emitted.get(0).get("port").getAsInt());
            assertEquals("1.4.63-V2", emitted.get(0).get("server_version").getAsString());
            assertEquals("authenticated", emitted.get(1).get("type").getAsString());
            assertEquals("lobby_state", emitted.get(2).get("type").getAsString());
            assertEquals(1, emitted.get(2).getAsJsonObject("lobby").getAsJsonArray("tables").size());

            // 2. Simulate XMage START_GAME + GAME_INIT + GAME_TARGET callbacks
            emitted.clear();
            TableClientMessage startMsg = new TableClientMessage()
                    .withTable(tableId, null)
                    .withGame(gameId)
                    .withPlayer(playerId);
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.START_GAME, gameId, startMsg, false));

            PlayerView pv = mock(PlayerView.class);
            when(pv.getPlayerId()).thenReturn(playerId);
            when(pv.getName()).thenReturn("Planeswalker");
            when(pv.getControlled()).thenReturn(true);
            when(pv.isHuman()).thenReturn(true);
            when(pv.getLife()).thenReturn(20);
            when(pv.getBattlefield()).thenReturn(java.util.Map.of());

            GameView gv = mock(GameView.class);
            when(gv.getTurn()).thenReturn(1);
            when(gv.getPlayers()).thenReturn(List.of(pv));
            when(gv.getMyPlayer()).thenReturn(pv);
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameId, gv, false));

            assertEquals(1, emitted.size());
            assertEquals("game_started", emitted.get(0).get("type").getAsString());
            assertEquals(tableId.toString(), emitted.get(0).get("table_id").getAsString());
            assertEquals(playerId.toString(), emitted.get(0).get("viewer_player_id").getAsString());

            UUID targetId = UUID.randomUUID();
            GameClientMessage targetMsg = new GameClientMessage(gv, null, "Choose target creature", null, Set.of(targetId), true);
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_TARGET, gameId, targetMsg, false));

            assertEquals(2, emitted.size());
            assertEquals("game_state", emitted.get(1).get("type").getAsString());
            JsonObject pending = emitted.get(1).getAsJsonObject("view").getAsJsonObject("pending_choice");
            assertEquals("choose_targets", pending.get("type").getAsString());
            assertEquals(targetId.toString(), pending.getAsJsonArray("valid_target_ids").get(0).getAsString());

            // 3. Submit target choice back via game_action
            String choiceId = pending.get("choice_id").getAsString();
            adapter.handleRawMessage("""
                    {
                      "type": "game_action",
                      "game_id": "%s",
                      "action": {
                        "type": "submit_choice",
                        "choice_id": "%s",
                        "response": { "type": "select_targets", "target_ids": ["%s"] }
                      }
                    }
                    """.formatted(gameId, choiceId, targetId));
            verify(mockSession).sendPlayerUUID(gameId, targetId);

            // 4. disconnect_remote -> remote_disconnected
            emitted.clear();
            adapter.handleRawMessage("""
                    {"type":"disconnect_remote"}
                    """);
            assertEquals(1, emitted.size());
            assertEquals("remote_disconnected", emitted.get(0).get("type").getAsString());
        }
    }

    @Test
    void switchingWatchedGamesStopsOldGameBeforeWatchingNewAndDropsStaleUpdates() throws Exception {
        List<JsonObject> emitted = new ArrayList<>();
        Session mockSession = mock(Session.class);
        UUID mainRoomId = UUID.randomUUID();
        UUID gameA = UUID.randomUUID();
        UUID gameB = UUID.randomUUID();
        UUID chatA = UUID.randomUUID();
        UUID chatB = UUID.randomUUID();

        when(mockSession.connectStart(any(Connection.class))).thenReturn(true);
        when(mockSession.isConnected()).thenReturn(true);
        when(mockSession.getSessionId()).thenReturn("xmage-spectate-1");
        when(mockSession.getVersionInfo()).thenReturn("1.4.63-V2");
        when(mockSession.getMainRoomId()).thenReturn(mainRoomId);
        when(mockSession.getRoomChatId(mainRoomId)).thenReturn(Optional.empty());
        when(mockSession.getRoomUsers(mainRoomId)).thenReturn(List.of());
        when(mockSession.getTables(mainRoomId)).thenReturn(List.of());
        when(mockSession.watchGame(gameA)).thenReturn(true);
        when(mockSession.watchGame(gameB)).thenReturn(true);
        when(mockSession.stopWatching(any())).thenReturn(true);
        when(mockSession.getGameChatId(gameA)).thenReturn(Optional.of(chatA));
        when(mockSession.getGameChatId(gameB)).thenReturn(Optional.of(chatB));

        GameView gvA = mock(GameView.class);
        when(gvA.getTurn()).thenReturn(2);
        when(gvA.getPlayers()).thenReturn(List.of());

        GameView gvB = mock(GameView.class);
        when(gvB.getTurn()).thenReturn(5);
        when(gvB.getPlayers()).thenReturn(List.of());

        try (XMageSessionAdapter adapter = new XMageSessionAdapter(emitted::add, client -> mockSession, false)) {
            adapter.handleRawMessage("""
                    {"type":"connect_remote","host":"beta.xmage.today","port":17171,"username":"Watcher","password":""}
                    """);
            emitted.clear();

            // Watch game A
            adapter.handleRawMessage("""
                    {"type":"spectate_game","game_id":"%s"}
                    """.formatted(gameA));
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameA, gvA, false));
            assertEquals(1, emitted.size());
            assertEquals("game_started", emitted.get(0).get("type").getAsString());
            assertEquals(gameA.toString(), emitted.get(0).get("game_id").getAsString());

            // Switch to game B
            emitted.clear();
            adapter.handleRawMessage("""
                    {"type":"spectate_game","game_id":"%s"}
                    """.formatted(gameB));

            InOrder order = inOrder(mockSession);
            order.verify(mockSession).watchGame(gameA);
            order.verify(mockSession).leaveChat(chatA);
            order.verify(mockSession).stopWatching(gameA);
            order.verify(mockSession).watchGame(gameB);

            // Stale callbacks for game A must all be dropped
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameA, gvA, false));
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_UPDATE, gameA, gvA, false));
            adapter.getMageClient().onCallback(new ClientCallback(
                    ClientCallbackMethod.GAME_UPDATE_AND_INFORM, gameA, new GameClientMessage(gvA, null, "Stale log"), false));
            adapter.getMageClient().onCallback(new ClientCallback(
                    ClientCallbackMethod.GAME_OVER, gameA, new GameClientMessage(gvA, null, "Old game over"), false));
            assertTrue(emitted.isEmpty(), "Expected all stale callbacks for unwatched game A to be dropped");

            // Callbacks for game B must still be forwarded
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameB, gvB, false));
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_UPDATE, gameB, gvB, false));
            assertEquals(2, emitted.size());
            assertEquals("game_started", emitted.get(0).get("type").getAsString());
            assertEquals(gameB.toString(), emitted.get(0).get("game_id").getAsString());
            assertEquals("game_state", emitted.get(1).get("type").getAsString());
            assertEquals(gameB.toString(), emitted.get(1).get("game_id").getAsString());
        }
    }

    @Test
    void stopSpectatingCallsStopWatchingAndDropsSubsequentUpdatesGracefully() throws Exception {
        List<JsonObject> emitted = new ArrayList<>();
        Session mockSession = mock(Session.class);
        UUID mainRoomId = UUID.randomUUID();
        UUID gameId = UUID.randomUUID();
        UUID chatId = UUID.randomUUID();

        when(mockSession.connectStart(any(Connection.class))).thenReturn(true);
        when(mockSession.isConnected()).thenReturn(true);
        when(mockSession.getSessionId()).thenReturn("xmage-spectate-2");
        when(mockSession.getVersionInfo()).thenReturn("1.4.63-V2");
        when(mockSession.getMainRoomId()).thenReturn(mainRoomId);
        when(mockSession.getRoomChatId(mainRoomId)).thenReturn(Optional.empty());
        when(mockSession.getRoomUsers(mainRoomId)).thenReturn(List.of());
        when(mockSession.getTables(mainRoomId)).thenReturn(List.of());
        when(mockSession.watchGame(gameId)).thenReturn(true);
        when(mockSession.stopWatching(gameId)).thenReturn(true);
        when(mockSession.getGameChatId(gameId)).thenReturn(Optional.of(chatId));

        GameView gv = mock(GameView.class);
        when(gv.getTurn()).thenReturn(3);
        when(gv.getPlayers()).thenReturn(List.of());

        try (XMageSessionAdapter adapter = new XMageSessionAdapter(emitted::add, client -> mockSession, false)) {
            adapter.handleRawMessage("""
                    {"type":"connect_remote","host":"beta.xmage.today","port":17171,"username":"Watcher","password":""}
                    """);
            emitted.clear();

            adapter.handleRawMessage("""
                    {"type":"spectate_game","game_id":"%s"}
                    """.formatted(gameId));
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameId, gv, false));
            assertEquals(1, emitted.size());

            // Stop spectating
            emitted.clear();
            adapter.handleRawMessage("""
                    {"type":"stop_spectating","game_id":"%s"}
                    """.formatted(gameId));
            verify(mockSession).leaveChat(chatId);
            verify(mockSession).stopWatching(gameId);
            assertTrue(emitted.isEmpty(), "stop_spectating should not emit an error");

            // Subsequent updates for the stopped game must be dropped
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_UPDATE, gameId, gv, false));
            adapter.getMageClient().onCallback(new ClientCallback(
                    ClientCallbackMethod.GAME_UPDATE_AND_INFORM, gameId, new GameClientMessage(gv, null, "Ignored"), false));
            adapter.getMageClient().onCallback(new ClientCallback(
                    ClientCallbackMethod.GAME_OVER, gameId, new GameClientMessage(gv, null, "Ignored"), false));
            assertTrue(emitted.isEmpty(), "Expected subsequent updates after stop_spectating to be dropped");

            // Calling stop_spectating again should remain graceful with no error
            adapter.handleRawMessage("""
                    {"type":"stop_spectating","game_id":"%s"}
                    """.formatted(gameId));
            assertTrue(emitted.isEmpty());

            // Re-watching the same game later should work cleanly again
            adapter.handleRawMessage("""
                    {"type":"spectate_game","game_id":"%s"}
                    """.formatted(gameId));
            adapter.getMageClient().onCallback(new ClientCallback(ClientCallbackMethod.GAME_INIT, gameId, gv, false));
            assertEquals(1, emitted.size());
            assertEquals("game_started", emitted.get(0).get("type").getAsString());
        }
    }

    @Test
    void liveBridgeServerHealthEndpointAndWebSocketPingWork() throws Exception {
        try (BridgeServer server = new BridgeServer().start("127.0.0.1", 0)) {
            int port = server.getPort();
            assertTrue(port > 0);

            HttpClient http = HttpClient.newHttpClient();
            HttpRequest healthReq = HttpRequest.newBuilder()
                    .uri(URI.create("http://127.0.0.1:" + port + "/api/health"))
                    .GET()
                    .build();
            HttpResponse<String> healthResp = http.send(healthReq, HttpResponse.BodyHandlers.ofString());
            assertEquals(200, healthResp.statusCode());
            JsonObject health = ProtocolJson.parseObject(healthResp.body());
            assertEquals("ok", health.get("status").getAsString());
            assertTrue(health.get("bridge").getAsBoolean());
            assertEquals(0, health.get("active_sessions").getAsInt());

            // Connect via real WebSocket and test ping -> pong + invalid connect_remote error
            CompletableFuture<String> firstReply = new CompletableFuture<>();
            CompletableFuture<String> secondReply = new CompletableFuture<>();

            WebSocket ws = http.newWebSocketBuilder()
                    .buildAsync(URI.create("ws://127.0.0.1:" + port + "/ws"), new WebSocket.Listener() {
                        private final StringBuilder buf = new StringBuilder();

                        @Override
                        public CompletionStage<?> onText(WebSocket webSocket, CharSequence data, boolean last) {
                            buf.append(data);
                            if (last) {
                                String msg = buf.toString();
                                buf.setLength(0);
                                if (!firstReply.isDone()) {
                                    firstReply.complete(msg);
                                } else if (!secondReply.isDone()) {
                                    secondReply.complete(msg);
                                }
                            }
                            webSocket.request(1);
                            return CompletableFuture.completedFuture(null);
                        }
                    }).get(5, TimeUnit.SECONDS);

            ws.sendText("{\"type\":\"ping\",\"seq\":7}", true).get(5, TimeUnit.SECONDS);
            JsonObject pong = ProtocolJson.parseObject(firstReply.get(5, TimeUnit.SECONDS));
            assertEquals("pong", pong.get("type").getAsString());
            assertEquals(7L, pong.get("seq").getAsLong());

            ws.sendText("{\"type\":\"connect_remote\",\"host\":\"\",\"port\":17171,\"username\":\"Alice\"}", true)
                    .get(5, TimeUnit.SECONDS);
            JsonObject err = ProtocolJson.parseObject(secondReply.get(5, TimeUnit.SECONDS));
            assertEquals("error", err.get("type").getAsString());
            assertEquals("invalid_request", err.get("code").getAsString());

            ws.sendClose(WebSocket.NORMAL_CLOSURE, "done").get(5, TimeUnit.SECONDS);
        }
    }
}
