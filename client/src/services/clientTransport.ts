import {
  DEMO_CARDS,
  DEMO_FORMATS,
  DEMO_PRESET_DECKS,
  parseDeckText,
  validateDeckLocally,
} from '../data/demoCatalog';
import type {
  CardCatalogResponse,
  ClientMessage,
  DeckFormat,
  DeckImportResponse,
  DeckList,
  DeckPresetsResponse,
  DeckValidationResponse,
  FormatsResponse,
  HealthResponse,
  LobbyState,
  ReplayResponse,
  ServerMessage,
} from '../protocol/types';
import { DemoEngine } from './demoEngine';

export type ConnectionMode = 'live' | 'bridge' | 'demo';
export type ConnectionStatus = 'connected' | 'connecting' | 'disconnected' | 'demo';

export interface BridgeConnectConfig {
  bridgeWsUrl: string;
  host: string;
  port: number;
  username: string;
  password?: string;
  register?: boolean;
  email?: string;
}

export interface CardSearchParams {
  q?: string;
  color?: string;
  card_type?: string;
  set?: string;
  cmc_min?: number;
  cmc_max?: number;
  limit?: number;
  offset?: number;
}

export function detectDefaultServerUrls(): { apiBase: string; wsUrl: string } {
  const envApi = import.meta.env.VITE_API_BASE as string | undefined;
  const envWs = import.meta.env.VITE_WS_URL as string | undefined;
  if (envApi || envWs) {
    const apiBase = (envApi ?? 'http://localhost:2060').replace(/\/$/, '');
    const wsUrl = envWs ?? deriveWsUrlFromHttp(apiBase);
    return { apiBase, wsUrl };
  }

  if (typeof window !== 'undefined' && window.location?.host) {
    const isViteDev = window.location.port === '5173';
    const isFileProtocol = window.location.protocol === 'file:';
    if (!isViteDev && !isFileProtocol) {
      const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
      return {
        apiBase: '',
        wsUrl: `${wsProto}//${window.location.host}/ws`,
      };
    }
  }

  return {
    apiBase: 'http://localhost:2060',
    wsUrl: 'ws://localhost:2060/ws',
  };
}

export function deriveWsUrlFromHttp(serverUrl: string): string {
  const trimmed = serverUrl.trim().replace(/\/$/, '');
  if (!trimmed) {
    if (typeof window !== 'undefined' && window.location?.host) {
      const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
      return `${wsProto}//${window.location.host}/ws`;
    }
    return 'ws://localhost:2060/ws';
  }
  if (/^wss?:\/\//i.test(trimmed)) {
    return trimmed.endsWith('/ws') ? trimmed : `${trimmed}/ws`;
  }
  if (/^https:\/\//i.test(trimmed)) {
    return `${trimmed.replace(/^https:\/\//i, 'wss://')}/ws`;
  }
  if (/^http:\/\//i.test(trimmed)) {
    return `${trimmed.replace(/^http:\/\//i, 'ws://')}/ws`;
  }
  return `ws://${trimmed}/ws`;
}

export function detectDefaultBridgeWsUrl(): string {
  const envBridge = import.meta.env.VITE_BRIDGE_WS_URL as string | undefined;
  if (envBridge) return envBridge;
  if (typeof window !== 'undefined' && window.location?.host) {
    const hostname = window.location.hostname;
    const isLocalHost =
      hostname === 'localhost' || hostname === '127.0.0.1' || hostname === '[::1]';
    if (window.location.protocol === 'https:' || !isLocalHost) {
      const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
      return `${wsProto}//${window.location.host}/bridge/ws`;
    }
  }
  return 'ws://localhost:2061/ws';
}

type MessageHandler = (msg: ServerMessage) => void;
type StatusHandler = (status: ConnectionStatus, mode: ConnectionMode) => void;

export class XMageTransport {
  private ws: WebSocket | null = null;
  private mode: ConnectionMode = 'demo';
  private status: ConnectionStatus = 'demo';
  private apiBase: string;
  private wsUrl: string;
  private bridgeConfig: BridgeConnectConfig;
  private username = 'Planeswalker';
  private messageHandlers = new Set<MessageHandler>();
  private statusHandlers = new Set<StatusHandler>();
  public readonly demo = new DemoEngine();

  constructor() {
    const defaults = detectDefaultServerUrls();
    this.apiBase = defaults.apiBase;
    this.wsUrl = defaults.wsUrl;
    this.bridgeConfig = {
      bridgeWsUrl: detectDefaultBridgeWsUrl(),
      host: 'beta.xmage.today',
      port: 17171,
      username: this.username,
      password: '',
      register: false,
      email: '',
    };
    this.demo.subscribe((msg) => {
      if (this.mode === 'demo') {
        this.broadcastMessage(msg);
      }
    });
  }

  getMode(): ConnectionMode {
    return this.mode;
  }

  getStatus(): ConnectionStatus {
    return this.status;
  }

  getServerConfig() {
    return {
      apiBase: this.apiBase,
      wsUrl: this.wsUrl,
      bridge: { ...this.bridgeConfig },
    };
  }

  setServerConfig(apiBase: string, wsUrl: string) {
    this.apiBase = apiBase.trim().replace(/\/$/, '');
    this.wsUrl = wsUrl.trim() || deriveWsUrlFromHttp(this.apiBase);
  }

  setBridgeConfig(cfg: Partial<BridgeConnectConfig>) {
    this.bridgeConfig = { ...this.bridgeConfig, ...cfg };
  }

  buildCardImageUrl(card: {
    name: string;
    set_code?: string | null;
    collector_number?: string | null;
  }): string | null {
    if (this.mode === 'demo') return null;
    const name = card.name.replace(/\s*\(Ability\)\s*$/i, '').trim();
    if (!name) return null;
    const sp = new URLSearchParams();
    sp.set('name', name);
    if (card.set_code && card.set_code.trim()) {
      sp.set('set', card.set_code.trim());
    }
    if (card.collector_number && card.collector_number.trim()) {
      sp.set('collector', card.collector_number.trim());
    }
    return `${this.apiBase}/api/cards/image?${sp.toString()}`;
  }

  onMessage(handler: MessageHandler): () => void {
    this.messageHandlers.add(handler);
    return () => this.messageHandlers.delete(handler);
  }

  onStatus(handler: StatusHandler): () => void {
    this.statusHandlers.add(handler);
    return () => this.statusHandlers.delete(handler);
  }

  private setStatus(status: ConnectionStatus, mode: ConnectionMode) {
    this.status = status;
    this.mode = mode;
    for (const h of this.statusHandlers) {
      h(status, mode);
    }
  }

  private broadcastMessage(msg: ServerMessage) {
    for (const h of this.messageHandlers) {
      h(msg);
    }
  }

  private closeExistingSocket() {
    if (this.ws) {
      if (this.mode === 'bridge' && this.ws.readyState === WebSocket.OPEN) {
        try {
          this.ws.send(JSON.stringify({ type: 'disconnect_remote' }));
        } catch {
          // ignore send errors on close
        }
      }
      this.ws.close();
      this.ws = null;
    }
  }

  async connectAuto(username: string): Promise<ConnectionMode> {
    this.username = username.trim() || 'Planeswalker';
    const liveOk = await this.tryConnectLive(this.username);
    if (liveOk) return 'live';
    this.switchToDemo(this.username);
    return 'demo';
  }

  switchToDemo(username?: string) {
    if (username) this.username = username;
    this.closeExistingSocket();
    this.setStatus('demo', 'demo');
    this.demo.send({ type: 'authenticate', username: this.username });
  }

  async tryConnectLive(username?: string): Promise<boolean> {
    if (username) this.username = username;
    this.closeExistingSocket();
    this.setStatus('connecting', 'live');

    return new Promise<boolean>((resolve) => {
      let settled = false;
      try {
        const ws = new WebSocket(this.wsUrl);
        const timer = window.setTimeout(() => {
          if (!settled) {
            settled = true;
            ws.close();
            this.setStatus('disconnected', 'live');
            resolve(false);
          }
        }, 2500);

        ws.onopen = () => {
          window.clearTimeout(timer);
          if (!settled) {
            settled = true;
            this.ws = ws;
            this.setStatus('connected', 'live');
            this.send({ type: 'authenticate', username: this.username });
            this.send({ type: 'get_lobby' });
            resolve(true);
          }
        };

        ws.onmessage = (event) => {
          try {
            const parsed = JSON.parse(String(event.data)) as ServerMessage;
            this.broadcastMessage(parsed);
          } catch {
            this.broadcastMessage({
              type: 'error',
              code: 'parse_error',
              message: 'Received malformed JSON message from server.',
            });
          }
        };

        ws.onerror = () => {
          window.clearTimeout(timer);
          if (!settled) {
            settled = true;
            this.setStatus('disconnected', 'live');
            resolve(false);
          }
        };

        ws.onclose = () => {
          if (this.ws === ws) {
            this.ws = null;
            if (this.mode === 'live') {
              this.setStatus('disconnected', 'live');
            }
          }
        };
      } catch {
        this.setStatus('disconnected', 'live');
        resolve(false);
      }
    });
  }

  async tryConnectBridge(cfg: BridgeConnectConfig): Promise<boolean> {
    this.bridgeConfig = { ...cfg };
    this.username = cfg.username.trim() || 'Planeswalker';
    this.closeExistingSocket();
    this.setStatus('connecting', 'bridge');

    return new Promise<boolean>((resolve) => {
      let settled = false;
      try {
        const ws = new WebSocket(cfg.bridgeWsUrl.trim());
        const timer = window.setTimeout(() => {
          if (!settled) {
            settled = true;
            ws.close();
            this.setStatus('disconnected', 'bridge');
            resolve(false);
          }
        }, 4000);

        ws.onopen = () => {
          window.clearTimeout(timer);
          if (!settled) {
            settled = true;
            this.ws = ws;
            this.setStatus('connected', 'bridge');
            this.send({
              type: 'connect_remote',
              host: cfg.host.trim() || 'beta.xmage.today',
              port: Number(cfg.port) || 17171,
              username: this.username,
              password: cfg.password ?? '',
              register: Boolean(cfg.register),
              email: cfg.email ?? '',
            });
            resolve(true);
          }
        };

        ws.onmessage = (event) => {
          try {
            const parsed = JSON.parse(String(event.data)) as ServerMessage;
            this.broadcastMessage(parsed);
          } catch {
            this.broadcastMessage({
              type: 'error',
              code: 'parse_error',
              message: 'Received malformed JSON message from Java XMage Bridge.',
            });
          }
        };

        ws.onerror = () => {
          window.clearTimeout(timer);
          if (!settled) {
            settled = true;
            this.setStatus('disconnected', 'bridge');
            resolve(false);
          }
        };

        ws.onclose = () => {
          if (this.ws === ws) {
            this.ws = null;
            if (this.mode === 'bridge') {
              this.setStatus('disconnected', 'bridge');
            }
          }
        };
      } catch {
        this.setStatus('disconnected', 'bridge');
        resolve(false);
      }
    });
  }

  send(msg: ClientMessage) {
    if (
      (this.mode === 'live' || this.mode === 'bridge') &&
      this.ws &&
      this.ws.readyState === WebSocket.OPEN
    ) {
      this.ws.send(JSON.stringify(msg));
    } else if (this.mode === 'demo') {
      this.demo.send(msg);
    } else {
      this.broadcastMessage({
        type: 'error',
        code: 'not_connected',
        message: 'Not connected to server. Switch to Offline Demo mode or reconnect.',
      });
    }
  }

  // --- REST API with clean Offline Demo fallback ---

  async checkHealth(): Promise<HealthResponse | null> {
    try {
      const res = await fetch(`${this.apiBase}/api/health`, {
        signal: AbortSignal.timeout(2000),
      });
      if (!res.ok) return null;
      return (await res.json()) as HealthResponse;
    } catch {
      return null;
    }
  }

  async searchCards(params: CardSearchParams): Promise<CardCatalogResponse> {
    if (this.mode === 'live') {
      try {
        const sp = new URLSearchParams();
        if (params.q) sp.set('q', params.q);
        if (params.color) sp.set('color', params.color);
        if (params.card_type) sp.set('card_type', params.card_type);
        if (params.set) sp.set('set', params.set);
        if (params.cmc_min != null) sp.set('cmc_min', String(params.cmc_min));
        if (params.cmc_max != null) sp.set('cmc_max', String(params.cmc_max));
        sp.set('limit', String(params.limit ?? 60));
        sp.set('offset', String(params.offset ?? 0));
        const res = await fetch(`${this.apiBase}/api/cards?${sp.toString()}`);
        if (res.ok) {
          return (await res.json()) as CardCatalogResponse;
        }
      } catch {
        // fall through to demo catalog
      }
    }

    const q = (params.q ?? '').trim().toLowerCase();
    const color = (params.color ?? '').toUpperCase();
    const cardType = (params.card_type ?? '').trim().toLowerCase();
    const setCode = (params.set ?? '').trim().toLowerCase();

    const filtered = DEMO_CARDS.filter((c) => {
      if (
        q &&
        !c.name.toLowerCase().includes(q) &&
        !c.rules_text.toLowerCase().includes(q) &&
        !c.subtypes.some((s) => s.toLowerCase().includes(q))
      ) {
        return false;
      }
      if (color) {
        if (color === 'C') {
          if (c.colors.length !== 0) return false;
        } else if (!c.colors.includes(color as never)) {
          return false;
        }
      }
      if (cardType && !c.card_types.some((t) => t.toLowerCase() === cardType)) {
        return false;
      }
      if (setCode && c.set_code.toLowerCase() !== setCode) {
        return false;
      }
      if (params.cmc_min != null && c.cmc < params.cmc_min) return false;
      if (params.cmc_max != null && c.cmc > params.cmc_max) return false;
      return true;
    });

    const offset = params.offset ?? 0;
    const limit = params.limit ?? 60;
    return {
      total: filtered.length,
      cards: filtered.slice(offset, offset + limit),
    };
  }

  async fetchFormats(): Promise<FormatsResponse> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/formats`);
        if (res.ok) return (await res.json()) as FormatsResponse;
      } catch {
        // fallback
      }
    }
    return { formats: DEMO_FORMATS };
  }

  async fetchPresetDecks(): Promise<DeckPresetsResponse> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/decks/presets`);
        if (res.ok) return (await res.json()) as DeckPresetsResponse;
      } catch {
        // fallback
      }
    }
    return { decks: DEMO_PRESET_DECKS };
  }

  async validateDeck(
    format: DeckFormat,
    deck: DeckList
  ): Promise<DeckValidationResponse> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/decks/validate`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ format, deck }),
        });
        if (res.ok) return (await res.json()) as DeckValidationResponse;
      } catch {
        // fallback
      }
    }
    return validateDeckLocally(format, deck);
  }

  async importDeck(
    text: string,
    name?: string,
    format?: DeckFormat
  ): Promise<DeckImportResponse> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/decks/import`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ text, name, format }),
        });
        if (res.ok) return (await res.json()) as DeckImportResponse;
      } catch {
        // fallback
      }
    }
    return parseDeckText(text, name ?? 'Imported Deck', format ?? 'modern');
  }

  async fetchLobbyRest(): Promise<LobbyState> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/lobby`);
        if (res.ok) return (await res.json()) as LobbyState;
      } catch {
        // fallback
      }
    }
    return this.demo.getLobbyState();
  }

  async fetchReplay(gameId: string): Promise<ReplayResponse> {
    if (this.mode === 'live') {
      try {
        const res = await fetch(`${this.apiBase}/api/games/${encodeURIComponent(gameId)}/replay`);
        if (res.ok) return (await res.json()) as ReplayResponse;
      } catch {
        // fallback
      }
    }
    return {
      game_id: gameId,
      entries: this.demo.getReplay(gameId),
    };
  }
}

export const transport = new XMageTransport();
