import { useCallback, useEffect, useRef, useState } from 'react';
import { X } from 'lucide-react';
import { DEMO_FORMATS, DEMO_PRESET_DECKS } from './data/demoCatalog';
import type {
  AiDifficulty,
  ChatMessagePayload,
  DeckFormat,
  DeckList,
  FormatInfo,
  GameView,
  LobbyState,
  PlayerAction,
  RemoteConnectedInfo,
  ServerMessage,
} from './protocol/types';
import {
  transport,
  type BridgeConnectConfig,
  type ConnectionMode,
  type ConnectionStatus,
} from './services/clientTransport';
import { ConnectionModal } from './components/ConnectionModal';
import { NavHeader, type ActiveRoute } from './components/NavHeader';
import { LobbyView } from './views/LobbyView';
import { DeckbuilderView } from './views/DeckbuilderView';
import { MatchTableView } from './views/MatchTableView';
import { ReplayLogView } from './views/ReplayLogView';

const STORAGE_DECKS_KEY = 'xmage_rust_saved_decks_v1';
const STORAGE_USER_KEY = 'xmage_rust_username_v1';

function loadSavedDecks(): DeckList[] {
  try {
    const raw = localStorage.getItem(STORAGE_DECKS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as DeckList[];
      if (Array.isArray(parsed) && parsed.length > 0) return parsed;
    }
  } catch {
    // ignore storage errors
  }
  return DEMO_PRESET_DECKS;
}

function loadUsername(): string {
  try {
    return localStorage.getItem(STORAGE_USER_KEY) || 'Planeswalker';
  } catch {
    return 'Planeswalker';
  }
}

export function App() {
  const [route, setRoute] = useState<ActiveRoute>('lobby');
  const [username, setUsername] = useState<string>(loadUsername);
  const [mode, setMode] = useState<ConnectionMode>(transport.getMode());
  const [status, setStatus] = useState<ConnectionStatus>(transport.getStatus());
  const [remoteInfo, setRemoteInfo] = useState<RemoteConnectedInfo | null>(null);
  const [connectionModalOpen, setConnectionModalOpen] = useState(false);

  const [formats, setFormats] = useState<FormatInfo[]>(DEMO_FORMATS);
  const [decks, setDecks] = useState<DeckList[]>(loadSavedDecks);
  const [activeDeck, setActiveDeck] = useState<DeckList>(() => loadSavedDecks()[0]);

  const [lobby, setLobby] = useState<LobbyState>({ online_users: [], tables: [] });
  const [activeGame, setActiveGame] = useState<GameView | null>(null);
  const [lastGameId, setLastGameId] = useState<string | null>(null);
  const [lobbyChat, setLobbyChat] = useState<ChatMessagePayload[]>([]);
  const [matchChat, setMatchChat] = useState<ChatMessagePayload[]>([]);
  const [toastError, setToastError] = useState<string | null>(null);
  const usernameRef = useRef<string>(username);
  const pendingAutoStartRef = useRef<{ format: DeckFormat } | null>(null);
  const activeGameIdRef = useRef<string | null>(null);

  useEffect(() => {
    usernameRef.current = username;
  }, [username]);

  // Persist username
  const updateUsername = useCallback((name: string) => {
    setUsername(name);
    try {
      localStorage.setItem(STORAGE_USER_KEY, name);
    } catch {
      // ignore
    }
  }, []);

  // Save/update deck in local deck list
  const handleSaveDeck = useCallback((updated: DeckList) => {
    setDecks((prev) => {
      const idx = prev.findIndex((d) => d.name === updated.name);
      const next =
        idx >= 0
          ? prev.map((d, i) => (i === idx ? updated : d))
          : [updated, ...prev];
      try {
        localStorage.setItem(STORAGE_DECKS_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
    setActiveDeck(updated);
  }, []);

  const refreshMetadata = useCallback(async () => {
    const [fmts, presets] = await Promise.all([
      transport.fetchFormats(),
      transport.fetchPresetDecks(),
    ]);
    setFormats(fmts.formats);
    if (presets.decks.length > 0) {
      setDecks((prev) => {
        const names = new Set(prev.map((d) => d.name));
        const merged = [...prev];
        for (const d of presets.decks) {
          if (!names.has(d.name)) merged.push(d);
        }
        return merged;
      });
    }
  }, []);

  // Subscribe to transport status and messages
  useEffect(() => {
    const unsubStatus = transport.onStatus((nextStatus, nextMode) => {
      setStatus(nextStatus);
      setMode(nextMode);
      if (nextMode !== 'bridge' || nextStatus !== 'connected') {
        setRemoteInfo(null);
      }
    });

    const unsubMsg = transport.onMessage((msg: ServerMessage) => {
      switch (msg.type) {
        case 'authenticated': {
          usernameRef.current = msg.username;
          setUsername(msg.username);
          break;
        }
        case 'remote_connected': {
          setRemoteInfo({
            host: msg.host,
            port: msg.port,
            username: msg.username,
            server_version: msg.server_version,
          });
          usernameRef.current = msg.username;
          setUsername(msg.username);
          setToastError(null);
          break;
        }
        case 'remote_disconnected': {
          setRemoteInfo(null);
          setToastError(`Official XMage disconnected: ${msg.reason}`);
          break;
        }
        case 'lobby_state': {
          setLobby(msg.lobby);
          break;
        }
        case 'table_updated': {
          setLobby((prev) => {
            const exists = prev.tables.some((t) => t.table_id === msg.table.table_id);
            const tables = exists
              ? prev.tables.map((t) =>
                  t.table_id === msg.table.table_id ? msg.table : t
                )
              : [msg.table, ...prev.tables];
            return { ...prev, tables };
          });
          if (
            pendingAutoStartRef.current &&
            transport.getMode() === 'live' &&
            msg.table.status === 'ready' &&
            msg.table.host === usernameRef.current &&
            msg.table.seats.some((s) => s.is_ai)
          ) {
            pendingAutoStartRef.current = null;
            transport.send({ type: 'start_table', table_id: msg.table.table_id });
          }
          break;
        }
        case 'game_started': {
          pendingAutoStartRef.current = null;
          activeGameIdRef.current = msg.game_id;
          setActiveGame(msg.view);
          setLastGameId(msg.game_id);
          setMatchChat([]);
          setRoute('match');
          break;
        }
        case 'game_state': {
          if (
            activeGameIdRef.current === null ||
            msg.game_id !== activeGameIdRef.current
          ) {
            break;
          }
          setActiveGame(msg.view);
          setLastGameId(msg.game_id);
          break;
        }
        case 'game_event': {
          if (
            activeGameIdRef.current === null ||
            msg.game_id !== activeGameIdRef.current
          ) {
            break;
          }
          setActiveGame((prev) => {
            if (!prev || prev.game_id !== msg.game_id) return prev;
            if (prev.log.some((e) => e.seq === msg.entry.seq)) return prev;
            return { ...prev, log: [...prev.log, msg.entry] };
          });
          break;
        }
        case 'game_over': {
          if (
            activeGameIdRef.current === null ||
            msg.game_id !== activeGameIdRef.current
          ) {
            break;
          }
          setActiveGame(msg.view);
          setLastGameId(msg.game_id);
          break;
        }
        case 'chat_message': {
          const payload: ChatMessagePayload = {
            channel: msg.channel,
            sender: msg.sender,
            text: msg.text,
            timestamp: msg.timestamp,
          };
          if (msg.channel === 'lobby') {
            setLobbyChat((prev) => [...prev.slice(-99), payload]);
          } else {
            setMatchChat((prev) => [...prev.slice(-99), payload]);
          }
          break;
        }
        case 'error': {
          pendingAutoStartRef.current = null;
          setToastError(`[${msg.code}] ${msg.message}`);
          break;
        }
        case 'pong':
          break;
      }
    });

    // Initial connection & metadata bootstrap
    transport.connectAuto(loadUsername()).then(() => {
      refreshMetadata();
    });

    return () => {
      unsubStatus();
      unsubMsg();
    };
  }, [refreshMetadata]);

  const handleConnectRust = async (cfg: {
    username: string;
    apiBase: string;
    wsUrl: string;
  }) => {
    updateUsername(cfg.username);
    setRemoteInfo(null);
    activeGameIdRef.current = null;
    setActiveGame(null);
    transport.setServerConfig(cfg.apiBase, cfg.wsUrl);
    const ok = await transport.tryConnectLive(cfg.username);
    if (!ok) {
      setToastError(
        `Could not reach ${cfg.wsUrl}. Start mage-server (port 2060) or switch to Offline Demo.`
      );
    } else {
      setToastError(null);
      await refreshMetadata();
    }
  };

  const handleConnectBridge = async (cfg: BridgeConnectConfig) => {
    updateUsername(cfg.username);
    setRemoteInfo(null);
    activeGameIdRef.current = null;
    setActiveGame(null);
    const ok = await transport.tryConnectBridge(cfg);
    if (!ok) {
      setToastError(
        `Could not reach Java XMage Bridge at ${cfg.bridgeWsUrl}. Start the bridge on port 2061 or switch servers.`
      );
    } else {
      setToastError(null);
    }
  };

  const handleSwitchDemo = (name: string) => {
    updateUsername(name);
    setRemoteInfo(null);
    activeGameIdRef.current = null;
    setActiveGame(null);
    transport.switchToDemo(name);
    setToastError(null);
  };

  const handleSpectateGame = (gameId: string) => {
    if (activeGameIdRef.current && activeGameIdRef.current !== gameId) {
      transport.send({
        type: 'stop_spectating',
        game_id: activeGameIdRef.current,
      });
    }
    activeGameIdRef.current = gameId;
    setActiveGame(null);
    setMatchChat([]);
    transport.send({ type: 'spectate_game', game_id: gameId });
    setRoute('match');
  };

  const handleLeaveSpectate = () => {
    if (activeGameIdRef.current) {
      transport.send({
        type: 'stop_spectating',
        game_id: activeGameIdRef.current,
      });
    }
    activeGameIdRef.current = null;
    setActiveGame(null);
    setRoute('lobby');
  };

  const handleCreateTable = (params: {
    name: string;
    format: DeckFormat;
    max_players: number;
    vs_ai: boolean;
    ai_difficulty?: AiDifficulty;
    deck?: DeckList;
  }) => {
    if (params.vs_ai && transport.getMode() === 'live') {
      pendingAutoStartRef.current = { format: params.format };
    } else {
      pendingAutoStartRef.current = null;
    }
    transport.send({
      type: 'create_table',
      name: params.name,
      format: params.format,
      max_players: params.max_players,
      vs_ai: params.vs_ai,
      ai_difficulty: params.ai_difficulty,
      deck: params.deck ?? activeDeck,
    });
  };

  const handleQuickStartAi = () => {
    handleCreateTable({
      name: `${activeDeck.name} vs RustBot`,
      format: activeDeck.format,
      max_players: 2,
      vs_ai: true,
      ai_difficulty: 'medium',
      deck: activeDeck,
    });
  };

  const handleGameAction = (action: PlayerAction) => {
    if (!activeGame) return;
    transport.send({
      type: 'game_action',
      game_id: activeGame.game_id,
      action,
    });
  };

  const cfg = transport.getServerConfig();

  return (
    <div className="app-shell">
      <NavHeader
        route={route}
        onNavigate={setRoute}
        username={username}
        mode={mode}
        status={status}
        remoteInfo={remoteInfo}
        hasActiveGame={Boolean(activeGame && !activeGame.game_over)}
        onOpenConnectionModal={() => setConnectionModalOpen(true)}
      />

      <main className="app-main">
        {route === 'lobby' ? (
          <LobbyView
            lobby={lobby}
            username={username}
            mode={mode}
            remoteInfo={remoteInfo}
            formats={formats}
            decks={decks}
            activeDeck={activeDeck}
            onSelectActiveDeck={setActiveDeck}
            chatMessages={lobbyChat}
            onRefresh={() => transport.send({ type: 'get_lobby' })}
            onOpenConnectionModal={() => setConnectionModalOpen(true)}
            onCreateTable={handleCreateTable}
            onJoinTable={(tableId) =>
              transport.send({ type: 'join_table', table_id: tableId, deck: activeDeck })
            }
            onLeaveTable={(tableId) =>
              transport.send({ type: 'leave_table', table_id: tableId })
            }
            onStartTable={(tableId) =>
              transport.send({ type: 'start_table', table_id: tableId })
            }
            onSpectateGame={handleSpectateGame}
            onSendChat={(text) =>
              transport.send({ type: 'chat', channel: 'lobby', text })
            }
          />
        ) : route === 'deckbuilder' ? (
          <DeckbuilderView
            formats={formats}
            decks={decks}
            activeDeck={activeDeck}
            onSaveDeck={handleSaveDeck}
            onSelectActiveDeck={setActiveDeck}
            onGoToLobby={() => setRoute('lobby')}
          />
        ) : route === 'match' ? (
          <MatchTableView
            game={activeGame}
            chatMessages={matchChat}
            onAction={handleGameAction}
            onSendChat={(text) => {
              if (activeGame) {
                transport.send({
                  type: 'chat',
                  channel: activeGame.game_id,
                  text,
                });
              }
            }}
            onQuickStartDemo={handleQuickStartAi}
            onGoToLobby={() => setRoute('lobby')}
            onLeaveSpectate={handleLeaveSpectate}
            onViewReplay={() => setRoute('replay')}
          />
        ) : (
          <ReplayLogView
            activeGame={activeGame}
            lastGameId={lastGameId}
            onGoToMatch={() => setRoute('match')}
          />
        )}
      </main>

      <ConnectionModal
        open={connectionModalOpen}
        onClose={() => setConnectionModalOpen(false)}
        mode={mode}
        status={status}
        username={username}
        apiBase={cfg.apiBase}
        wsUrl={cfg.wsUrl}
        bridgeConfig={cfg.bridge}
        remoteInfo={remoteInfo}
        onConnectRust={handleConnectRust}
        onConnectBridge={handleConnectBridge}
        onSwitchDemo={handleSwitchDemo}
      />

      {toastError ? (
        <div className="toast-banner" role="alert">
          <span>{toastError}</span>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            aria-label="Dismiss error"
            onClick={() => setToastError(null)}
          >
            <X size={15} />
          </button>
        </div>
      ) : null}
    </div>
  );
}

export default App;
