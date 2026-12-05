import { useMemo, useState } from 'react';
import {
  Bot,
  Eye,
  Globe,
  LogIn,
  LogOut,
  MessageSquare,
  Play,
  Plus,
  RefreshCw,
  Send,
  Users,
} from 'lucide-react';
import type {
  AiDifficulty,
  ChatMessagePayload,
  DeckFormat,
  DeckList,
  FormatInfo,
  LobbyState,
  RemoteConnectedInfo,
  TableStatus,
  TableView,
} from '../protocol/types';
import type { ConnectionMode } from '../services/clientTransport';
import { ModalDialog } from '../components/ModalDialog';

interface LobbyViewProps {
  lobby: LobbyState;
  username: string;
  mode: ConnectionMode;
  remoteInfo: RemoteConnectedInfo | null;
  formats: FormatInfo[];
  decks: DeckList[];
  activeDeck: DeckList;
  onSelectActiveDeck: (deck: DeckList) => void;
  chatMessages: ChatMessagePayload[];
  onRefresh: () => void;
  onOpenConnectionModal: () => void;
  onCreateTable: (params: {
    name: string;
    format: DeckFormat;
    max_players: number;
    vs_ai: boolean;
    ai_difficulty?: AiDifficulty;
    deck?: DeckList;
  }) => void;
  onJoinTable: (tableId: string) => void;
  onLeaveTable: (tableId: string) => void;
  onStartTable: (tableId: string) => void;
  onSpectateGame: (gameId: string) => void;
  onSendChat: (text: string) => void;
}

function statusBadgeClass(status: TableStatus): string {
  if (status === 'ready') return 'badge badge-success';
  if (status === 'in_progress') return 'badge badge-accent';
  if (status === 'waiting') return 'badge badge-info';
  return 'badge';
}

export function LobbyView({
  lobby,
  username,
  mode,
  remoteInfo,
  formats,
  decks,
  activeDeck,
  onSelectActiveDeck,
  chatMessages,
  onRefresh,
  onOpenConnectionModal,
  onCreateTable,
  onJoinTable,
  onLeaveTable,
  onStartTable,
  onSpectateGame,
  onSendChat,
}: LobbyViewProps) {
  const [search, setSearch] = useState('');
  const [formatFilter, setFormatFilter] = useState<string>('all');
  const [statusFilter, setStatusFilter] = useState<string>('all');
  const [chatInput, setChatInput] = useState('');

  // Create Table Modal state
  const [createOpen, setCreateOpen] = useState(false);
  const [tableName, setTableName] = useState('');
  const [tableFormat, setTableFormat] = useState<DeckFormat>(activeDeck.format);
  const [maxPlayers, setMaxPlayers] = useState(2);
  const [vsAi, setVsAi] = useState(true);
  const [aiDifficulty, setAiDifficulty] = useState<AiDifficulty>('medium');

  const filteredTables = useMemo(() => {
    const q = search.trim().toLowerCase();
    return lobby.tables.filter((t) => {
      if (formatFilter !== 'all' && t.format !== formatFilter) return false;
      if (statusFilter !== 'all' && t.status !== statusFilter) return false;
      if (
        q &&
        !t.name.toLowerCase().includes(q) &&
        !t.host.toLowerCase().includes(q) &&
        !t.format.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [lobby.tables, search, formatFilter, statusFilter]);

  const handleQuickAiMatch = () => {
    onCreateTable({
      name: `${activeDeck.name} vs RustBot`,
      format: activeDeck.format,
      max_players: 2,
      vs_ai: true,
      ai_difficulty: 'medium',
      deck: activeDeck,
    });
  };

  const handleSubmitCreate = (e: React.FormEvent) => {
    e.preventDefault();
    onCreateTable({
      name:
        tableName.trim() ||
        `${tableFormat.toUpperCase()} ${vsAi ? 'vs AI' : 'Match'}`,
      format: tableFormat,
      max_players: vsAi ? 2 : maxPlayers,
      vs_ai: vsAi,
      ai_difficulty: vsAi ? aiDifficulty : undefined,
      deck: activeDeck,
    });
    setTableName('');
    setCreateOpen(false);
  };

  const handleChatSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = chatInput.trim();
    if (!trimmed) return;
    onSendChat(trimmed);
    setChatInput('');
  };

  const renderTableAction = (table: TableView) => {
    const isSeated = table.seats.some((s) => s.player_name === username);
    const isHost = table.host === username;
    const hasOpenSeat = table.seats.some((s) => !s.player_name);

    if (table.status === 'in_progress' && table.game_id) {
      return (
        <button
          type="button"
          className="btn btn-sm btn-primary"
          onClick={() => onSpectateGame(table.game_id!)}
        >
          <Eye size={14} />
          {isSeated ? 'Rejoin' : 'Watch'}
        </button>
      );
    }

    if (isSeated) {
      return (
        <div className="flex-row" style={{ gap: '0.35rem' }}>
          {table.status === 'ready' || isHost ? (
            <button
              type="button"
              className="btn btn-sm btn-primary"
              onClick={() => onStartTable(table.table_id)}
              disabled={table.status !== 'ready' && !table.seats.some((s) => s.is_ai)}
            >
              <Play size={14} />
              Start
            </button>
          ) : null}
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => onLeaveTable(table.table_id)}
          >
            <LogOut size={14} />
            Leave
          </button>
        </div>
      );
    }

    if (table.status === 'waiting' && hasOpenSeat) {
      return (
        <button
          type="button"
          className="btn btn-sm btn-primary"
          onClick={() => onJoinTable(table.table_id)}
        >
          <LogIn size={14} />
          Join
        </button>
      );
    }

    return <span className="muted">—</span>;
  };

  return (
    <div className="page-container">
      {/* Top Action Strip */}
      <div className="panel">
        <div
          className="panel-body flex-row"
          style={{ justifyContent: 'space-between', gap: '0.85rem' }}
        >
          <div className="flex-row" style={{ gap: '0.75rem' }}>
            <div>
              <div className="flex-row" style={{ gap: '0.5rem' }}>
                <span style={{ fontWeight: 700, fontSize: '1.05rem' }}>
                  Game Lobby &amp; Tables
                </span>
                {mode === 'bridge' && remoteInfo ? (
                  <span className="badge badge-info">
                    <Globe size={12} />
                    {remoteInfo.host}:{remoteInfo.port} (v{remoteInfo.server_version})
                  </span>
                ) : null}
              </div>
              <div className="muted" style={{ fontSize: '0.82rem' }}>
                Active Deck:{' '}
                <strong style={{ color: 'var(--text-primary)' }}>
                  {activeDeck.name}
                </strong>{' '}
                ({activeDeck.format.toUpperCase()},{' '}
                {activeDeck.mainboard.reduce((a, b) => a + b.quantity, 0)} cards)
              </div>
            </div>
            <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <span className="muted" style={{ fontSize: '0.8rem' }}>
                Deck:
              </span>
              <select
                aria-label="Select active deck for matches"
                value={activeDeck.name}
                onChange={(e) => {
                  const found = decks.find((d) => d.name === e.target.value);
                  if (found) onSelectActiveDeck(found);
                }}
              >
                {decks.map((d) => (
                  <option key={d.name} value={d.name}>
                    {d.name} ({d.format})
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="flex-row">
            <button
              type="button"
              className="btn"
              onClick={onOpenConnectionModal}
              title="Switch between Rust Server, Official XMage Server (Bridge), and Offline Demo"
            >
              <Globe size={15} />
              Switch Server
            </button>
            <button
              type="button"
              className="btn"
              onClick={onRefresh}
              title="Refresh lobby tables"
            >
              <RefreshCw size={15} />
              Refresh
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                setTableFormat(activeDeck.format);
                setCreateOpen(true);
              }}
            >
              <Plus size={15} />
              New Table
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={handleQuickAiMatch}
            >
              <Bot size={15} />
              Quick Match vs AI
            </button>
          </div>
        </div>
      </div>

      <div className="lobby-grid">
        {/* Tables List */}
        <section className="panel" aria-label="Open tables">
          <div className="panel-header" style={{ flexWrap: 'wrap' }}>
            <h2 className="panel-title">
              Tables ({filteredTables.length})
            </h2>
            <div className="flex-row">
              <input
                type="search"
                aria-label="Filter tables by name or host"
                placeholder="Search table or host..."
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                style={{ width: 190 }}
              />
              <select
                aria-label="Filter by format"
                value={formatFilter}
                onChange={(e) => setFormatFilter(e.target.value)}
              >
                <option value="all">All Formats</option>
                {formats.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </select>
              <select
                aria-label="Filter by table status"
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
              >
                <option value="all">All Statuses</option>
                <option value="waiting">Waiting</option>
                <option value="ready">Ready</option>
                <option value="in_progress">In Progress</option>
                <option value="finished">Finished</option>
              </select>
            </div>
          </div>

          <div className="data-table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Format</th>
                  <th>Table Name</th>
                  <th>Seats</th>
                  <th>Players</th>
                  <th>Status</th>
                  <th>Action</th>
                </tr>
              </thead>
              <tbody>
                {filteredTables.length === 0 ? (
                  <tr>
                    <td colSpan={6} className="muted" style={{ textAlign: 'center', padding: '2rem' }}>
                      No tables match the current filters. Create a new table or start a Quick Match vs AI.
                    </td>
                  </tr>
                ) : (
                  filteredTables.map((table) => {
                    const occupied = table.seats.filter((s) => Boolean(s.player_name)).length;
                    const playerNames = table.seats
                      .map((s) => s.player_name)
                      .filter(Boolean)
                      .join(', ');
                    return (
                      <tr key={table.table_id}>
                        <td>
                          <span className="badge">{table.format}</span>
                        </td>
                        <td style={{ fontWeight: 600 }}>{table.name}</td>
                        <td className="mono">
                          {occupied}/{table.max_players}
                        </td>
                        <td style={{ maxWidth: 260, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                          {playerNames || <span className="muted">Empty</span>}
                        </td>
                        <td>
                          <span className={statusBadgeClass(table.status)}>
                            {table.status.replace('_', ' ')}
                          </span>
                        </td>
                        <td>{renderTableAction(table)}</td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </section>

        {/* Right Column: Players & Lobby Chat */}
        <aside style={{ display: 'flex', flexDirection: 'column', gap: '1rem' }}>
          <section className="panel" aria-label="Online players">
            <div className="panel-header">
              <h2 className="panel-title">
                <Users size={15} />
                Online ({lobby.online_users.length})
              </h2>
            </div>
            <div className="panel-body flex-row" style={{ gap: '0.4rem' }}>
              {lobby.online_users.map((user) => (
                <span
                  key={user}
                  className={`badge ${user === username ? 'badge-accent' : ''}`}
                >
                  {user}
                </span>
              ))}
            </div>
          </section>

          <section
            className="panel"
            aria-label="Lobby chat"
            style={{ flex: 1, minHeight: 280 }}
          >
            <div className="panel-header">
              <h2 className="panel-title">
                <MessageSquare size={15} />
                Lobby Chat
              </h2>
            </div>
            <div
              className="panel-body"
              style={{
                flex: 1,
                overflowY: 'auto',
                display: 'flex',
                flexDirection: 'column',
                gap: '0.45rem',
                maxHeight: 340,
              }}
            >
              {chatMessages.length === 0 ? (
                <p className="muted" style={{ margin: 0, fontSize: '0.82rem' }}>
                  No lobby messages yet. Say hello or invite players to a table.
                </p>
              ) : (
                chatMessages.map((msg, idx) => (
                  <div key={`${msg.timestamp}-${idx}`} style={{ fontSize: '0.84rem' }}>
                    <strong style={{ color: 'var(--accent-hover)' }}>
                      {msg.sender}:
                    </strong>{' '}
                    <span>{msg.text}</span>
                  </div>
                ))
              )}
            </div>
            <form
              onSubmit={handleChatSubmit}
              style={{
                display: 'flex',
                gap: '0.45rem',
                padding: '0.65rem',
                borderTop: '1px solid var(--border-subtle)',
              }}
            >
              <input
                type="text"
                aria-label="Send lobby chat message"
                placeholder="Message #lobby..."
                value={chatInput}
                onChange={(e) => setChatInput(e.target.value)}
                style={{ flex: 1 }}
              />
              <button type="submit" className="btn btn-primary btn-sm" aria-label="Send message">
                <Send size={14} />
              </button>
            </form>
          </section>
        </aside>
      </div>

      {/* Create New Table Modal */}
      <ModalDialog
        open={createOpen}
        title="Create New Table"
        onClose={() => setCreateOpen(false)}
        footer={
          <>
            <button
              type="button"
              className="btn"
              onClick={() => setCreateOpen(false)}
            >
              Cancel
            </button>
            <button
              type="submit"
              form="create-table-form"
              className="btn btn-primary"
            >
              <Plus size={15} />
              Create Table
            </button>
          </>
        }
      >
        <form id="create-table-form" className="form-grid" onSubmit={handleSubmitCreate}>
          <div className="field">
            <label htmlFor="tbl-name">Table Name</label>
            <input
              id="tbl-name"
              type="text"
              value={tableName}
              onChange={(e) => setTableName(e.target.value)}
              placeholder="Friday Night Modern"
            />
          </div>

          <div className="field">
            <label htmlFor="tbl-format">Format</label>
            <select
              id="tbl-format"
              value={tableFormat}
              onChange={(e) => setTableFormat(e.target.value as DeckFormat)}
            >
              {formats.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name} ({f.min_deck_size}+ cards, {f.starting_life} life)
                </option>
              ))}
            </select>
          </div>

          <div className="flex-row" style={{ gap: '1rem' }}>
            <label className="flex-row" style={{ cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={vsAi}
                onChange={(e) => setVsAi(e.target.checked)}
              />
              <span>Play immediately vs Rust AI Bot</span>
            </label>
          </div>

          {vsAi ? (
            <div className="field">
              <label htmlFor="tbl-ai">AI Difficulty</label>
              <select
                id="tbl-ai"
                value={aiDifficulty}
                onChange={(e) => setAiDifficulty(e.target.value as AiDifficulty)}
              >
                <option value="easy">Easy (Fast heuristic)</option>
                <option value="medium">Medium (Balanced lookahead)</option>
                <option value="hard">Hard (Deep rollout search)</option>
              </select>
            </div>
          ) : (
            <div className="field">
              <label htmlFor="tbl-players">Max Players</label>
              <select
                id="tbl-players"
                value={maxPlayers}
                onChange={(e) => setMaxPlayers(Number(e.target.value))}
              >
                <option value={2}>2 Players (1v1 Duel)</option>
                <option value={4}>4 Players (Free-for-All / Commander Pod)</option>
              </select>
            </div>
          )}

          <div className="muted" style={{ fontSize: '0.82rem' }}>
            Using active deck: <strong>{activeDeck.name}</strong> (
            {activeDeck.mainboard.reduce((s, c) => s + c.quantity, 0)} mainboard /{' '}
            {activeDeck.sideboard.reduce((s, c) => s + c.quantity, 0)} sideboard).
          </div>
        </form>
      </ModalDialog>
    </div>
  );
}
