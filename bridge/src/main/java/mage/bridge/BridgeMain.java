package mage.bridge;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Entry point for the standalone headless Java XMage WebSocket Bridge.
 *
 * <p>Environment variables:
 * <ul>
 *     <li>{@code MAGE_BRIDGE_PORT} - HTTP + WebSocket listen port (default {@code 2061})</li>
 *     <li>{@code MAGE_BRIDGE_BIND} - Bind interface address (default {@code 0.0.0.0})</li>
 * </ul>
 */
public final class BridgeMain {

    private static final Logger LOGGER = LoggerFactory.getLogger(BridgeMain.class);
    public static final int DEFAULT_PORT = 2061;
    public static final String DEFAULT_BIND = "0.0.0.0";

    private BridgeMain() {
    }

    public static void main(String[] args) {
        System.setProperty("java.awt.headless", "true");

        String bind = envOrDefault("MAGE_BRIDGE_BIND", DEFAULT_BIND);
        int port = parsePort(envOrDefault("MAGE_BRIDGE_PORT", Integer.toString(DEFAULT_PORT)));

        BridgeServer server = new BridgeServer().start(bind, port);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            LOGGER.info("Shutting down XMage Bridge...");
            server.close();
        }, "xmage-bridge-shutdown"));
    }

    static String envOrDefault(String key, String fallback) {
        String val = System.getenv(key);
        return (val != null && !val.isBlank()) ? val.trim() : fallback;
    }

    static int parsePort(String raw) {
        try {
            int p = Integer.parseInt(raw.trim());
            if (p >= 0 && p <= 65535) {
                return p;
            }
        } catch (NumberFormatException ignored) {
            // fall through to default
        }
        LOGGER.warn("Invalid MAGE_BRIDGE_PORT '{}', falling back to {}", raw, DEFAULT_PORT);
        return DEFAULT_PORT;
    }
}
