import { useEffect, useMemo, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  History,
  Pause,
  Play,
  RotateCcw,
  Search,
} from 'lucide-react';
import type { GameLogEntry, GameView } from '../protocol/types';
import { transport } from '../services/clientTransport';

interface ReplayLogViewProps {
  activeGame: GameView | null;
  lastGameId: string | null;
  onGoToMatch: () => void;
}

export function ReplayLogView({
  activeGame,
  lastGameId,
  onGoToMatch,
}: ReplayLogViewProps) {
  const [gameIdInput, setGameIdInput] = useState(
    activeGame?.game_id ?? lastGameId ?? ''
  );
  const [entries, setEntries] = useState<GameLogEntry[]>(activeGame?.log ?? []);
  const [cursor, setCursor] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [filterText, setFilterText] = useState('');
  const [turnFilter, setTurnFilter] = useState<string>('all');
  const [loadNotice, setLoadNotice] = useState<string | null>(null);

  useEffect(() => {
    if (activeGame) {
      setGameIdInput(activeGame.game_id);
      setEntries(activeGame.log);
      setCursor(Math.max(0, activeGame.log.length - 1));
    }
  }, [activeGame]);

  useEffect(() => {
    if (!playing) return;
    if (entries.length === 0 || cursor >= entries.length - 1) {
      setPlaying(false);
      return;
    }
    const timer = window.setInterval(() => {
      setCursor((prev) => {
        if (prev >= entries.length - 1) {
          setPlaying(false);
          return prev;
        }
        return prev + 1;
      });
    }, 900);
    return () => window.clearInterval(timer);
  }, [playing, cursor, entries.length]);

  const turns = useMemo(
    () => Array.from(new Set(entries.map((e) => e.turn))).sort((a, b) => a - b),
    [entries]
  );

  const visibleEntries = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    return entries.slice(0, cursor + 1).filter((e) => {
      if (turnFilter !== 'all' && String(e.turn) !== turnFilter) return false;
      if (
        q &&
        !e.text.toLowerCase().includes(q) &&
        !e.phase.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [entries, cursor, filterText, turnFilter]);

  const handleLoadReplay = async (e: React.FormEvent) => {
    e.preventDefault();
    const id = gameIdInput.trim();
    if (!id) return;
    const res = await transport.fetchReplay(id);
    setEntries(res.entries);
    setCursor(Math.max(0, res.entries.length - 1));
    setPlaying(false);
    setLoadNotice(
      res.entries.length > 0
        ? `Loaded ${res.entries.length} event(s) for ${res.game_id}.`
        : `No replay entries found for "${id}".`
    );
  };

  const handleExport = (format: 'json' | 'txt') => {
    const content =
      format === 'json'
        ? JSON.stringify({ game_id: gameIdInput || 'match', entries }, null, 2)
        : entries
            .map((e) => `[#${e.seq} | T${e.turn} | ${e.phase}] ${e.text}`)
            .join('\n');
    const blob = new Blob([content], {
      type: format === 'json' ? 'application/json' : 'text/plain',
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `xmage-replay-${gameIdInput || 'log'}.${format}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const currentEntry = entries[cursor] ?? null;

  return (
    <div className="page-container">
      {/* Replay Controls Header */}
      <div className="panel">
        <div
          className="panel-header"
          style={{ flexWrap: 'wrap', gap: '0.75rem' }}
        >
          <h2 className="panel-title">
            <History size={16} />
            Match Replay &amp; Event Log
          </h2>

          <form onSubmit={handleLoadReplay} className="flex-row">
            <input
              type="text"
              aria-label="Game ID to load replay"
              placeholder="Enter game_id..."
              value={gameIdInput}
              onChange={(e) => setGameIdInput(e.target.value)}
              style={{ width: 190 }}
            />
            <button type="submit" className="btn btn-sm">
              Load Replay
            </button>
            <button
              type="button"
              className="btn btn-sm"
              disabled={entries.length === 0}
              onClick={() => handleExport('txt')}
            >
              <Download size={14} />
              .TXT
            </button>
            <button
              type="button"
              className="btn btn-sm"
              disabled={entries.length === 0}
              onClick={() => handleExport('json')}
            >
              <Download size={14} />
              .JSON
            </button>
          </form>
        </div>

        <div className="panel-body form-grid" style={{ gap: '0.75rem' }}>
          {loadNotice ? (
            <div className="badge badge-info" style={{ alignSelf: 'flex-start' }}>
              {loadNotice}
            </div>
          ) : null}

          {/* Playback Scrubber */}
          <div className="flex-row" style={{ justifyContent: 'space-between' }}>
            <div className="flex-row">
              <button
                type="button"
                className="btn btn-sm"
                disabled={entries.length === 0}
                onClick={() => {
                  setPlaying(false);
                  setCursor(0);
                }}
                aria-label="Rewind to start"
              >
                <RotateCcw size={14} />
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={cursor <= 0}
                onClick={() => {
                  setPlaying(false);
                  setCursor((c) => Math.max(0, c - 1));
                }}
                aria-label="Step back"
              >
                <ChevronLeft size={14} />
              </button>
              <button
                type="button"
                className="btn btn-sm btn-primary"
                disabled={entries.length === 0}
                onClick={() => {
                  if (!playing && cursor >= entries.length - 1) setCursor(0);
                  setPlaying((p) => !p);
                }}
              >
                {playing ? <Pause size={14} /> : <Play size={14} />}
                {playing ? 'Pause' : 'Play'}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={cursor >= entries.length - 1}
                onClick={() => {
                  setPlaying(false);
                  setCursor((c) => Math.min(entries.length - 1, c + 1));
                }}
                aria-label="Step forward"
              >
                <ChevronRight size={14} />
              </button>
            </div>

            <div className="flex-row" style={{ flex: '1 1 240px', maxWidth: 460 }}>
              <input
                type="range"
                aria-label="Replay timeline position"
                min={0}
                max={Math.max(0, entries.length - 1)}
                value={cursor}
                disabled={entries.length === 0}
                onChange={(e) => {
                  setPlaying(false);
                  setCursor(Number(e.target.value));
                }}
                style={{ flex: 1 }}
              />
              <span className="mono muted" style={{ fontSize: '0.8rem' }}>
                {entries.length === 0 ? '0 / 0' : `${cursor + 1} / ${entries.length}`}
              </span>
            </div>
          </div>

          {currentEntry ? (
            <div
              style={{
                padding: '0.7rem 0.9rem',
                borderRadius: 'var(--radius-sm)',
                background: 'var(--accent-soft)',
                border: '1px solid rgba(245, 158, 11, 0.4)',
              }}
            >
              <div className="mono muted" style={{ fontSize: '0.75rem' }}>
                Event #{currentEntry.seq} · Turn {currentEntry.turn} · {currentEntry.phase}
              </div>
              <div style={{ fontWeight: 700, fontSize: '0.96rem', marginTop: 2 }}>
                {currentEntry.text}
              </div>
            </div>
          ) : null}
        </div>
      </div>

      {/* Chronological Event Table */}
      <section className="panel" style={{ flex: 1 }}>
        <div className="panel-header" style={{ flexWrap: 'wrap' }}>
          <h2 className="panel-title">
            <Search size={15} />
            Event Timeline ({visibleEntries.length})
          </h2>
          <div className="flex-row">
            <input
              type="search"
              aria-label="Filter replay events"
              placeholder="Filter spells, combat, damage..."
              value={filterText}
              onChange={(e) => setFilterText(e.target.value)}
            />
            <select
              aria-label="Filter by turn number"
              value={turnFilter}
              onChange={(e) => setTurnFilter(e.target.value)}
            >
              <option value="all">All Turns</option>
              {turns.map((t) => (
                <option key={t} value={String(t)}>
                  Turn {t}
                </option>
              ))}
            </select>
            {activeGame ? (
              <button type="button" className="btn btn-sm btn-primary" onClick={onGoToMatch}>
                Return to Match
              </button>
            ) : null}
          </div>
        </div>

        <div className="data-table-wrap">
          <table className="data-table">
            <thead>
              <tr>
                <th>Seq</th>
                <th>Turn</th>
                <th>Phase / Step</th>
                <th>Event</th>
              </tr>
            </thead>
            <tbody>
              {visibleEntries.length === 0 ? (
                <tr>
                  <td colSpan={4} className="muted" style={{ textAlign: 'center', padding: '2rem' }}>
                    No replay events recorded yet. Start a match from the Lobby to generate live deterministic event logs.
                  </td>
                </tr>
              ) : (
                [...visibleEntries].reverse().map((entry) => {
                  const isCurrent = currentEntry?.seq === entry.seq;
                  return (
                    <tr
                      key={entry.seq}
                      style={{
                        background: isCurrent ? 'rgba(245, 158, 11, 0.12)' : undefined,
                        cursor: 'pointer',
                      }}
                      onClick={() => {
                        const idx = entries.findIndex((x) => x.seq === entry.seq);
                        if (idx >= 0) setCursor(idx);
                      }}
                    >
                      <td className="mono muted">#{entry.seq}</td>
                      <td className="mono">T{entry.turn}</td>
                      <td className="muted">{entry.phase}</td>
                      <td style={{ whiteSpace: 'normal' }}>{entry.text}</td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
