import { useEffect, useState } from 'react';
import { Globe, MonitorOff, Radio, Server } from 'lucide-react';
import type { RemoteConnectedInfo } from '../protocol/types';
import {
  deriveWsUrlFromHttp,
  detectDefaultBridgeWsUrl,
  type BridgeConnectConfig,
  type ConnectionMode,
  type ConnectionStatus,
} from '../services/clientTransport';
import { ModalDialog } from './ModalDialog';

export interface ConnectionModalProps {
  open: boolean;
  onClose: () => void;
  mode: ConnectionMode;
  status: ConnectionStatus;
  username: string;
  apiBase: string;
  wsUrl: string;
  bridgeConfig: BridgeConnectConfig;
  remoteInfo: RemoteConnectedInfo | null;
  onConnectRust: (cfg: {
    username: string;
    apiBase: string;
    wsUrl: string;
  }) => void;
  onConnectBridge: (cfg: BridgeConnectConfig) => void;
  onSwitchDemo: (username: string) => void;
}

const OFFICIAL_PRESETS: { label: string; host: string; port: number }[] = [
  { label: 'beta.xmage.today (Beta Official)', host: 'beta.xmage.today', port: 17171 },
  { label: 'xmage.today (Official)', host: 'xmage.today', port: 17171 },
  { label: 'xmage.de (EU)', host: 'xmage.de', port: 17171 },
  { label: 'localhost (Local Java)', host: 'localhost', port: 17171 },
];

export function ConnectionModal({
  open,
  onClose,
  mode,
  status,
  username,
  apiBase,
  wsUrl,
  bridgeConfig,
  remoteInfo,
  onConnectRust,
  onConnectBridge,
  onSwitchDemo,
}: ConnectionModalProps) {
  const [tab, setTab] = useState<ConnectionMode>(mode);
  const [draftUser, setDraftUser] = useState(username);

  // Rust server fields
  const [draftServerUrl, setDraftServerUrl] = useState(apiBase);
  const [customWsOverride, setCustomWsOverride] = useState(false);
  const [draftWsUrl, setDraftWsUrl] = useState(wsUrl);

  // Official XMage Bridge fields
  const [draftBridgeWs, setDraftBridgeWs] = useState(bridgeConfig.bridgeWsUrl);
  const [draftRemoteHost, setDraftRemoteHost] = useState(bridgeConfig.host);
  const [draftRemotePort, setDraftRemotePort] = useState(String(bridgeConfig.port));
  const [draftPassword, setDraftPassword] = useState(bridgeConfig.password ?? '');
  const [draftRegister, setDraftRegister] = useState(Boolean(bridgeConfig.register));
  const [draftEmail, setDraftEmail] = useState(bridgeConfig.email ?? '');

  useEffect(() => {
    if (!open) return;
    setTab(mode);
    setDraftUser(username);
    setDraftServerUrl(apiBase);
    setDraftWsUrl(wsUrl);
    setCustomWsOverride(false);
    setDraftBridgeWs(bridgeConfig.bridgeWsUrl);
    setDraftRemoteHost(bridgeConfig.host);
    setDraftRemotePort(String(bridgeConfig.port));
    setDraftPassword(bridgeConfig.password ?? '');
    setDraftRegister(Boolean(bridgeConfig.register));
    setDraftEmail(bridgeConfig.email ?? '');
  }, [open, mode, username, apiBase, wsUrl, bridgeConfig]);

  const effectiveWs = customWsOverride
    ? draftWsUrl.trim()
    : deriveWsUrlFromHttp(draftServerUrl);

  const handleSubmitRust = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanApi = draftServerUrl.trim().replace(/\/$/, '');
    onConnectRust({
      username: draftUser.trim() || 'Planeswalker',
      apiBase: cleanApi,
      wsUrl: customWsOverride ? draftWsUrl.trim() : deriveWsUrlFromHttp(cleanApi),
    });
    onClose();
  };

  const handleSubmitBridge = (e: React.FormEvent) => {
    e.preventDefault();
    onConnectBridge({
      bridgeWsUrl: draftBridgeWs.trim() || detectDefaultBridgeWsUrl(),
      host: draftRemoteHost.trim() || 'beta.xmage.today',
      port: Number(draftRemotePort) || 17171,
      username: draftUser.trim() || 'Planeswalker',
      password: draftPassword,
      register: draftRegister,
      email: draftRegister ? draftEmail.trim() : '',
    });
    onClose();
  };

  const handleSubmitDemo = (e: React.FormEvent) => {
    e.preventDefault();
    onSwitchDemo(draftUser.trim() || 'Planeswalker');
    onClose();
  };

  const footer =
    tab === 'live' ? (
      <>
        <button type="button" className="btn" onClick={onClose}>
          Cancel
        </button>
        <button type="submit" form="conn-rust-form" className="btn btn-primary">
          <Radio size={15} />
          Connect Rust Server
        </button>
      </>
    ) : tab === 'bridge' ? (
      <>
        <button type="button" className="btn" onClick={onClose}>
          Cancel
        </button>
        <button type="submit" form="conn-bridge-form" className="btn btn-primary">
          <Globe size={15} />
          Connect Official XMage
        </button>
      </>
    ) : (
      <>
        <button type="button" className="btn" onClick={onClose}>
          Cancel
        </button>
        <button type="submit" form="conn-demo-form" className="btn btn-primary">
          <MonitorOff size={15} />
          Use Offline Demo
        </button>
      </>
    );

  return (
    <ModalDialog
      open={open}
      title="Server Connection & Player Settings"
      onClose={onClose}
      footer={footer}
    >
      <div className="form-grid" style={{ gap: '0.9rem' }}>
        {/* Active connection banner */}
        <div
          className="flex-row"
          style={{
            justifyContent: 'space-between',
            padding: '0.55rem 0.75rem',
            borderRadius: 'var(--radius-sm)',
            background: 'rgba(255, 255, 255, 0.04)',
            border: '1px solid var(--border-subtle)',
          }}
        >
          <span style={{ fontSize: '0.84rem' }}>
            Current:{' '}
            <strong>
              {mode === 'live'
                ? 'Rust Server'
                : mode === 'bridge'
                ? remoteInfo
                  ? `Official XMage (${remoteInfo.host}:${remoteInfo.port})`
                  : 'Official XMage Bridge'
                : 'Offline Demo'}
            </strong>
          </span>
          <span
            className={`badge ${
              status === 'connected'
                ? 'badge-success'
                : status === 'demo'
                ? 'badge-info'
                : status === 'connecting'
                ? 'badge-accent'
                : 'badge-danger'
            }`}
          >
            {status}
          </span>
        </div>

        {/* Mode Switcher Tabs */}
        <div className="tablist" role="tablist" aria-label="Server connection modes">
          <button
            type="button"
            role="tab"
            className="tab-btn"
            aria-selected={tab === 'live'}
            onClick={() => setTab('live')}
          >
            <Server size={14} style={{ marginRight: 5, verticalAlign: '-2px' }} />
            Rust Server
          </button>
          <button
            type="button"
            role="tab"
            className="tab-btn"
            aria-selected={tab === 'bridge'}
            onClick={() => setTab('bridge')}
          >
            <Globe size={14} style={{ marginRight: 5, verticalAlign: '-2px' }} />
            Official XMage (Bridge)
          </button>
          <button
            type="button"
            role="tab"
            className="tab-btn"
            aria-selected={tab === 'demo'}
            onClick={() => setTab('demo')}
          >
            <MonitorOff size={14} style={{ marginRight: 5, verticalAlign: '-2px' }} />
            Offline Demo
          </button>
        </div>

        {tab === 'live' ? (
          <form id="conn-rust-form" className="form-grid" onSubmit={handleSubmitRust}>
            <div className="field">
              <label htmlFor="rust-username">Player Handle</label>
              <input
                id="rust-username"
                type="text"
                value={draftUser}
                onChange={(e) => setDraftUser(e.target.value)}
                placeholder="Planeswalker"
                required
              />
            </div>

            <div className="field">
              <label htmlFor="rust-server-url">
                Rust Server URL{' '}
                <span className="muted" style={{ fontWeight: 400 }}>
                  (leave blank for same-origin hosted Docker server)
                </span>
              </label>
              <input
                id="rust-server-url"
                type="text"
                value={draftServerUrl}
                onChange={(e) => setDraftServerUrl(e.target.value)}
                placeholder="http://localhost:2060 (or blank for same-origin)"
              />
            </div>

            <div className="flex-row" style={{ justifyContent: 'space-between' }}>
              <span className="muted mono" style={{ fontSize: '0.76rem' }}>
                WS: {effectiveWs}
              </span>
              <label className="flex-row" style={{ fontSize: '0.78rem', cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={customWsOverride}
                  onChange={(e) => setCustomWsOverride(e.target.checked)}
                />
                <span>Custom WS URL</span>
              </label>
            </div>

            {customWsOverride ? (
              <div className="field">
                <label htmlFor="rust-ws-url">WebSocket URL Override</label>
                <input
                  id="rust-ws-url"
                  type="url"
                  value={draftWsUrl}
                  onChange={(e) => setDraftWsUrl(e.target.value)}
                  placeholder="ws://localhost:2060/ws"
                />
              </div>
            ) : null}

            <p className="muted" style={{ margin: 0, fontSize: '0.8rem' }}>
              Connects to <code>mage-server</code> (default port <code>2060</code>) with full
              32,862-card catalog, Scryfall artwork caching, AI opponents, and multiplayer tables.
            </p>
          </form>
        ) : tab === 'bridge' ? (
          <form id="conn-bridge-form" className="form-grid" onSubmit={handleSubmitBridge}>
            <div className="flex-row" style={{ gap: '0.4rem' }}>
              <span className="muted" style={{ fontSize: '0.78rem' }}>
                Presets:
              </span>
              {OFFICIAL_PRESETS.map((p) => (
                <button
                  key={p.label}
                  type="button"
                  className="btn btn-sm"
                  onClick={() => {
                    setDraftRemoteHost(p.host);
                    setDraftRemotePort(String(p.port));
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>

            <div className="field">
              <label htmlFor="bridge-ws-url">Java Bridge WebSocket URL</label>
              <input
                id="bridge-ws-url"
                type="url"
                value={draftBridgeWs}
                onChange={(e) => setDraftBridgeWs(e.target.value)}
                placeholder={detectDefaultBridgeWsUrl()}
                required
              />
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: '1fr 120px', gap: '0.65rem' }}>
              <div className="field">
                <label htmlFor="bridge-host">Official XMage Host</label>
                <input
                  id="bridge-host"
                  type="text"
                  value={draftRemoteHost}
                  onChange={(e) => setDraftRemoteHost(e.target.value)}
                  placeholder="beta.xmage.today"
                  required
                />
              </div>
              <div className="field">
                <label htmlFor="bridge-port">Port</label>
                <input
                  id="bridge-port"
                  type="number"
                  min={1}
                  max={65535}
                  value={draftRemotePort}
                  onChange={(e) => setDraftRemotePort(e.target.value)}
                  required
                />
              </div>
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '0.65rem' }}>
              <div className="field">
                <label htmlFor="bridge-user">XMage Username</label>
                <input
                  id="bridge-user"
                  type="text"
                  value={draftUser}
                  onChange={(e) => setDraftUser(e.target.value)}
                  placeholder="Planeswalker"
                  required
                />
              </div>
              <div className="field">
                <label htmlFor="bridge-pass">Password (optional)</label>
                <input
                  id="bridge-pass"
                  type="password"
                  value={draftPassword}
                  onChange={(e) => setDraftPassword(e.target.value)}
                  placeholder="Server password"
                />
              </div>
            </div>

            <label className="flex-row" style={{ fontSize: '0.82rem', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={draftRegister}
                onChange={(e) => setDraftRegister(e.target.checked)}
              />
              <span>Register a new account on this XMage server</span>
            </label>

            {draftRegister ? (
              <div className="field">
                <label htmlFor="bridge-email">Registration Email</label>
                <input
                  id="bridge-email"
                  type="email"
                  value={draftEmail}
                  onChange={(e) => setDraftEmail(e.target.value)}
                  placeholder="you@example.com"
                  required
                />
              </div>
            ) : null}

            <p className="muted" style={{ margin: 0, fontSize: '0.8rem' }}>
              Requires the local Java XMage Bridge running on port <code>2061</code> (translates
              official XMage Java RPC to <code>mage-protocol</code> WebSocket JSON).
            </p>
          </form>
        ) : (
          <form id="conn-demo-form" className="form-grid" onSubmit={handleSubmitDemo}>
            <div className="field">
              <label htmlFor="demo-username">Player Handle</label>
              <input
                id="demo-username"
                type="text"
                value={draftUser}
                onChange={(e) => setDraftUser(e.target.value)}
                placeholder="Planeswalker"
                required
              />
            </div>
            <p className="muted" style={{ margin: 0, fontSize: '0.84rem' }}>
              Offline Demo runs a self-contained tabletop engine in your browser with a curated
              39-card catalog, 3 starter decks, and an AI opponent — zero backend required.
            </p>
          </form>
        )}
      </div>
    </ModalDialog>
  );
}
