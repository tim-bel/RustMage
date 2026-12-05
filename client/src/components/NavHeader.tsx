import {
  History,
  Layers,
  Settings,
  Swords,
  Users,
} from 'lucide-react';
import type { RemoteConnectedInfo } from '../protocol/types';
import type { ConnectionMode, ConnectionStatus } from '../services/clientTransport';

export type ActiveRoute = 'lobby' | 'deckbuilder' | 'match' | 'replay';

interface NavHeaderProps {
  route: ActiveRoute;
  onNavigate: (route: ActiveRoute) => void;
  username: string;
  mode: ConnectionMode;
  status: ConnectionStatus;
  remoteInfo: RemoteConnectedInfo | null;
  hasActiveGame: boolean;
  onOpenConnectionModal: () => void;
}

export function NavHeader({
  route,
  onNavigate,
  username,
  mode,
  status,
  remoteInfo,
  hasActiveGame,
  onOpenConnectionModal,
}: NavHeaderProps) {
  const statusLabel =
    status === 'demo'
      ? 'Offline Demo'
      : status === 'connecting'
      ? mode === 'bridge'
        ? 'Connecting Bridge...'
        : 'Connecting...'
      : status === 'connected'
      ? mode === 'bridge'
        ? remoteInfo
          ? `XMage · ${remoteInfo.host}`
          : 'XMage Bridge'
        : 'Rust Server'
      : 'Disconnected';

  return (
    <header className="app-header">
      <div className="brand">
        <div className="brand-mark" aria-hidden="true">
          X
        </div>
        <div>
          <div>XMage Rust</div>
          <div className="brand-sub">Modern Tabletop Client</div>
        </div>
      </div>

      <nav className="nav-links" aria-label="Primary navigation">
        <button
          type="button"
          className="nav-btn"
          aria-current={route === 'lobby' ? 'page' : undefined}
          onClick={() => onNavigate('lobby')}
        >
          <Users size={16} />
          Lobby
        </button>
        <button
          type="button"
          className="nav-btn"
          aria-current={route === 'deckbuilder' ? 'page' : undefined}
          onClick={() => onNavigate('deckbuilder')}
        >
          <Layers size={16} />
          Deckbuilder
        </button>
        <button
          type="button"
          className="nav-btn"
          aria-current={route === 'match' ? 'page' : undefined}
          onClick={() => onNavigate('match')}
        >
          <Swords size={16} />
          Match Table
          {hasActiveGame ? (
            <span className="badge badge-success" style={{ marginLeft: 2 }}>
              Live
            </span>
          ) : null}
        </button>
        <button
          type="button"
          className="nav-btn"
          aria-current={route === 'replay' ? 'page' : undefined}
          onClick={() => onNavigate('replay')}
        >
          <History size={16} />
          Replay &amp; Log
        </button>
      </nav>

      <div className="header-controls">
        <button
          type="button"
          className="status-pill"
          onClick={onOpenConnectionModal}
          title="Switch between Rust Server, Official XMage Server (Bridge), and Offline Demo"
        >
          <span className={`status-dot ${status}`} aria-hidden="true" />
          <span>{statusLabel}</span>
          <span className="muted">· {username}</span>
          <Settings size={14} className="muted" />
        </button>
      </div>
    </header>
  );
}
