package mage.bridge;

import com.google.gson.JsonObject;
import io.javalin.Javalin;
import io.javalin.http.ContentType;
import io.javalin.websocket.WsConfig;
import io.javalin.websocket.WsContext;
import mage.bridge.protocol.ProtocolJson;
import mage.interfaces.MageClient;
import mage.remote.Session;
import mage.remote.SessionImpl;
import mage.utils.MageVersion;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;

/**
 * Embedded HTTP + WebSocket server exposing the XMage Bridge on a single port
 * (default {@code 2061}):
 * <ul>
 *     <li>{@code GET /api/health} &rarr; JSON health check with active session count</li>
 *     <li>{@code WS /ws} (and {@code WS /}) &rarr; per-client {@link XMageSessionAdapter}</li>
 * </ul>
 */
public class BridgeServer implements AutoCloseable {

    private static final Logger LOGGER = LoggerFactory.getLogger(BridgeServer.class);

    private final Function<MageClient, Session> sessionFactory;
    private final String bridgeVersion;
    private final Map<String, XMageSessionAdapter> sessions = new ConcurrentHashMap<>();
    private Javalin app;

    public BridgeServer() {
        this(SessionImpl::new);
    }

    public BridgeServer(Function<MageClient, Session> sessionFactory) {
        this.sessionFactory = sessionFactory;
        this.bridgeVersion = new MageVersion(BridgeServer.class).toString(false);
    }

    public BridgeServer start(String bindHost, int port) {
        app = Javalin.create(config -> {
            config.showJavalinBanner = false;
            config.bundledPlugins.enableCors(cors -> cors.addRule(rule -> rule.anyHost()));
        });

        app.get("/api/health", ctx -> {
            ctx.contentType(ContentType.APPLICATION_JSON);
            ctx.result(ProtocolJson.toJson(ProtocolJson.health(bridgeVersion, sessions.size())));
        });

        app.ws("/ws", this::configureWs);
        app.ws("/", this::configureWs);

        app.start(bindHost, port);
        LOGGER.info("XMage Bridge listening on http://{}:{} (WS: ws://{}:{}/ws)",
                bindHost, app.port(), bindHost, app.port());
        return this;
    }

    private void configureWs(WsConfig ws) {
        ws.onConnect(ctx -> {
            ctx.enableAutomaticPings();
            String id = ctx.sessionId();
            XMageSessionAdapter adapter = new XMageSessionAdapter(
                    json -> sendSafely(ctx, json),
                    sessionFactory,
                    true
            );
            sessions.put(id, adapter);
            LOGGER.info("WebSocket client connected: {} (active={})", id, sessions.size());
        });

        ws.onMessage(ctx -> {
            XMageSessionAdapter adapter = sessions.get(ctx.sessionId());
            if (adapter != null) {
                adapter.handleRawMessage(ctx.message());
            }
        });

        ws.onClose(ctx -> {
            XMageSessionAdapter adapter = sessions.remove(ctx.sessionId());
            if (adapter != null) {
                adapter.close();
            }
            LOGGER.info("WebSocket client disconnected: {} (status={}, active={})",
                    ctx.sessionId(), ctx.status(), sessions.size());
        });

        ws.onError(ctx -> {
            LOGGER.warn("WebSocket error for {}: {}", ctx.sessionId(),
                    ctx.error() != null ? ctx.error().getMessage() : "unknown");
        });
    }

    private void sendSafely(WsContext ctx, JsonObject msg) {
        try {
            if (ctx.session.isOpen()) {
                ctx.send(ProtocolJson.toJson(msg));
            }
        } catch (Exception ex) {
            LOGGER.debug("Failed to send WS message to {}: {}", ctx.sessionId(), ex.getMessage());
        }
    }

    public int getPort() {
        return app != null ? app.port() : -1;
    }

    public int getActiveSessionCount() {
        return sessions.size();
    }

    @Override
    public void close() {
        for (XMageSessionAdapter adapter : sessions.values()) {
            adapter.close();
        }
        sessions.clear();
        if (app != null) {
            app.stop();
            app = null;
        }
    }
}
