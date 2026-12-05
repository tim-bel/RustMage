import { useEffect, useMemo, useState } from 'react';
import {
  CheckCircle2,
  ClipboardCopy,
  Download,
  Grid,
  List,
  Minus,
  Plus,
  Save,
  Search,
  Trash2,
  Upload,
  XCircle,
} from 'lucide-react';
import { formatDeckText } from '../data/demoCatalog';
import type {
  CardCatalogEntry,
  DeckFormat,
  DeckList,
  DeckValidationResponse,
  FormatInfo,
  ManaColor,
} from '../protocol/types';
import { transport } from '../services/clientTransport';
import { CardArtwork } from '../components/CardArtwork';
import { CardTile, decodeHtmlEntities } from '../components/CardTile';
import { ManaCostPips } from '../components/ManaSymbols';
import { ModalDialog } from '../components/ModalDialog';

interface DeckbuilderViewProps {
  formats: FormatInfo[];
  decks: DeckList[];
  activeDeck: DeckList;
  onSaveDeck: (deck: DeckList) => void;
  onSelectActiveDeck: (deck: DeckList) => void;
  onGoToLobby: () => void;
}

const COLORS: { code: ManaColor; label: string }[] = [
  { code: 'W', label: 'White' },
  { code: 'U', label: 'Blue' },
  { code: 'B', label: 'Black' },
  { code: 'R', label: 'Red' },
  { code: 'G', label: 'Green' },
  { code: 'C', label: 'Colorless' },
];

const CARD_TYPES = [
  '',
  'Creature',
  'Instant',
  'Sorcery',
  'Enchantment',
  'Artifact',
  'Planeswalker',
  'Land',
];

export function DeckbuilderView({
  formats,
  decks,
  activeDeck,
  onSaveDeck,
  onSelectActiveDeck,
  onGoToLobby,
}: DeckbuilderViewProps) {
  const [deck, setDeck] = useState<DeckList>(activeDeck);
  const [zoneTab, setZoneTab] = useState<'mainboard' | 'sideboard'>('mainboard');

  // Catalog search state
  const [query, setQuery] = useState('');
  const [colorFilter, setColorFilter] = useState<string>('');
  const [typeFilter, setTypeFilter] = useState<string>('');
  const [cmcMax, setCmcMax] = useState<string>('');
  const [viewMode, setViewMode] = useState<'grid' | 'table'>('grid');
  const [catalog, setCatalog] = useState<CardCatalogEntry[]>([]);
  const [totalCards, setTotalCards] = useState(0);
  const [loadingCatalog, setLoadingCatalog] = useState(false);

  // Validation state
  const [validation, setValidation] = useState<DeckValidationResponse | null>(null);
  const [cardMetaCache, setCardMetaCache] = useState<Map<string, CardCatalogEntry>>(new Map());
  const [previewCard, setPreviewCard] = useState<{
    name: string;
    set_code?: string | null;
    collector_number?: string | null;
    mana_cost?: string;
    rules_text?: string;
    type_line?: string;
  } | null>(null);

  // Import/Export modal
  const [ioModal, setIoModal] = useState<'import' | 'export' | null>(null);
  const [ioText, setIoText] = useState('');
  const [ioNotice, setIoNotice] = useState<string | null>(null);

  useEffect(() => {
    setDeck(activeDeck);
  }, [activeDeck]);

  // Fetch card catalog whenever filters change
  useEffect(() => {
    let cancelled = false;
    setLoadingCatalog(true);
    transport
      .searchCards({
        q: query || undefined,
        color: colorFilter || undefined,
        card_type: typeFilter || undefined,
        cmc_max: cmcMax !== '' ? Number(cmcMax) : undefined,
        limit: 80,
      })
      .then((res) => {
        if (cancelled) return;
        setCatalog(res.cards);
        setTotalCards(res.total);
        setCardMetaCache((prev) => {
          const next = new Map(prev);
          for (const c of res.cards) {
            next.set(c.name.toLowerCase(), c);
          }
          return next;
        });
      })
      .finally(() => {
        if (!cancelled) setLoadingCatalog(false);
      });
    return () => {
      cancelled = true;
    };
  }, [query, colorFilter, typeFilter, cmcMax]);

  // Validate deck whenever it changes
  useEffect(() => {
    let cancelled = false;
    transport.validateDeck(deck.format, deck).then((res) => {
      if (!cancelled) setValidation(res);
    });
    return () => {
      cancelled = true;
    };
  }, [deck]);

  const addCard = (card: CardCatalogEntry, target: 'mainboard' | 'sideboard') => {
    setDeck((prev) => {
      const list = [...prev[target]];
      const idx = list.findIndex(
        (e) => e.name.toLowerCase() === card.name.toLowerCase()
      );
      if (idx >= 0) {
        list[idx] = { ...list[idx], quantity: list[idx].quantity + 1 };
      } else {
        list.push({ name: card.name, quantity: 1, set_code: card.set_code });
      }
      return { ...prev, [target]: list };
    });
  };

  const adjustQty = (
    target: 'mainboard' | 'sideboard',
    name: string,
    delta: number
  ) => {
    setDeck((prev) => {
      const list = prev[target]
        .map((e) =>
          e.name === name ? { ...e, quantity: e.quantity + delta } : e
        )
        .filter((e) => e.quantity > 0);
      return { ...prev, [target]: list };
    });
  };

  const mainCount = useMemo(
    () => deck.mainboard.reduce((s, e) => s + e.quantity, 0),
    [deck.mainboard]
  );
  const sideCount = useMemo(
    () => deck.sideboard.reduce((s, e) => s + e.quantity, 0),
    [deck.sideboard]
  );

  // Deck stats: mana curve & type distribution
  const stats = useMemo(() => {
    const curve = [0, 0, 0, 0, 0, 0, 0]; // 0,1,2,3,4,5,6+
    let lands = 0;
    let creatures = 0;
    let spells = 0;
    for (const entry of deck.mainboard) {
      const meta = cardMetaCache.get(entry.name.toLowerCase());
      if (meta?.card_types.includes('Land')) {
        lands += entry.quantity;
        continue;
      }
      if (meta?.card_types.includes('Creature')) creatures += entry.quantity;
      else spells += entry.quantity;
      const bucket = Math.min(6, Math.max(0, Math.round(meta?.cmc ?? 2)));
      curve[bucket] += entry.quantity;
    }
    const maxBucket = Math.max(1, ...curve);
    return { curve, maxBucket, lands, creatures, spells };
  }, [deck.mainboard, cardMetaCache]);

  const handleImportSubmit = async () => {
    const res = await transport.importDeck(ioText, deck.name, deck.format);
    setDeck(res.deck);
    if (res.warnings.length > 0) {
      setIoNotice(`Imported with ${res.warnings.length} warning(s): ${res.warnings[0]}`);
    } else {
      setIoNotice(null);
      setIoModal(null);
    }
  };

  const handleCopyExport = async () => {
    try {
      await navigator.clipboard.writeText(ioText);
      setIoNotice('Copied decklist to clipboard!');
    } catch {
      setIoNotice('Select and copy the text manually.');
    }
  };

  const activeList = zoneTab === 'mainboard' ? deck.mainboard : deck.sideboard;

  return (
    <div className="page-container">
      <div className="deckbuilder-grid">
        {/* Left: Card Pool Catalog */}
        <section className="panel" aria-label="Card catalog">
          <div className="panel-header" style={{ flexWrap: 'wrap' }}>
            <h2 className="panel-title">
              <Search size={16} />
              Card Catalog ({totalCards})
            </h2>
            <div className="flex-row">
              <button
                type="button"
                className={`btn btn-sm ${viewMode === 'grid' ? 'btn-primary' : ''}`}
                onClick={() => setViewMode('grid')}
                aria-label="Grid view"
              >
                <Grid size={14} />
              </button>
              <button
                type="button"
                className={`btn btn-sm ${viewMode === 'table' ? 'btn-primary' : ''}`}
                onClick={() => setViewMode('table')}
                aria-label="Table view"
              >
                <List size={14} />
              </button>
            </div>
          </div>

          {/* Filters */}
          <div
            className="panel-body flex-row"
            style={{
              borderBottom: '1px solid var(--border-subtle)',
              gap: '0.55rem',
            }}
          >
            <input
              type="search"
              aria-label="Search card name, subtype, or rules text"
              placeholder="Search name, subtype, rules text..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ flex: '1 1 200px' }}
            />

            <div className="flex-row" role="group" aria-label="Color filter" style={{ gap: '0.25rem' }}>
              {COLORS.map((c) => {
                const active = colorFilter === c.code;
                return (
                  <button
                    key={c.code}
                    type="button"
                    className={`btn btn-sm ${active ? 'btn-primary' : ''}`}
                    aria-pressed={active}
                    title={`Filter ${c.label}`}
                    onClick={() => setColorFilter(active ? '' : c.code)}
                  >
                    {c.code}
                  </button>
                );
              })}
            </div>

            <select
              aria-label="Filter by card type"
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value)}
            >
              <option value="">All Types</option>
              {CARD_TYPES.filter(Boolean).map((t) => (
                <option key={t} value={t}>
                  {t}
                </option>
              ))}
            </select>

            <select
              aria-label="Maximum mana value"
              value={cmcMax}
              onChange={(e) => setCmcMax(e.target.value)}
            >
              <option value="">Any MV</option>
              <option value="1">MV ≤ 1</option>
              <option value="2">MV ≤ 2</option>
              <option value="3">MV ≤ 3</option>
              <option value="4">MV ≤ 4</option>
              <option value="6">MV ≤ 6</option>
            </select>
          </div>

          <div
            className="panel-body"
            style={{ overflowY: 'auto', flex: 1, maxHeight: 'calc(100dvh - 230px)' }}
          >
            {loadingCatalog ? (
              <p className="muted">Searching card catalog...</p>
            ) : catalog.length === 0 ? (
              <p className="muted">No cards match your filters.</p>
            ) : viewMode === 'grid' ? (
              <div className="catalog-grid">
                {catalog.map((card) => (
                  <CardTile
                    key={card.id}
                    card={card}
                    onClick={() => addCard(card, zoneTab)}
                    onInspect={() =>
                      setPreviewCard({
                        name: card.name,
                        set_code: card.set_code,
                        collector_number: card.collector_number,
                        mana_cost: card.mana_cost,
                        rules_text: card.rules_text,
                        type_line: [
                          ...card.supertypes,
                          ...card.card_types,
                          ...(card.subtypes.length ? ['—', ...card.subtypes] : []),
                        ].join(' '),
                      })
                    }
                    actionLabel={`+ ${zoneTab === 'mainboard' ? 'Main' : 'Side'}`}
                  />
                ))}
              </div>
            ) : (
              <div className="data-table-wrap">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Name</th>
                      <th>Cost</th>
                      <th>Type</th>
                      <th>P/T</th>
                      <th>Set</th>
                      <th>Add</th>
                    </tr>
                  </thead>
                  <tbody>
                    {catalog.map((card) => (
                      <tr
                        key={card.id}
                        onMouseEnter={() =>
                          setPreviewCard({
                            name: card.name,
                            set_code: card.set_code,
                            collector_number: card.collector_number,
                            mana_cost: card.mana_cost,
                            rules_text: card.rules_text,
                            type_line: [
                              ...card.supertypes,
                              ...card.card_types,
                              ...(card.subtypes.length ? ['—', ...card.subtypes] : []),
                            ].join(' '),
                          })
                        }
                      >
                        <td style={{ fontWeight: 600 }}>{card.name}</td>
                        <td>
                          <ManaCostPips cost={card.mana_cost} />
                        </td>
                        <td className="muted">
                          {card.card_types.join(' ')}
                          {card.subtypes.length ? ` — ${card.subtypes.join(' ')}` : ''}
                        </td>
                        <td className="mono">
                          {card.power != null && card.toughness != null
                            ? `${card.power}/${card.toughness}`
                            : '—'}
                        </td>
                        <td className="mono muted">{card.set_code}</td>
                        <td>
                          <div className="flex-row" style={{ gap: 4 }}>
                            <button
                              type="button"
                              className="btn btn-sm btn-primary"
                              onClick={() => addCard(card, 'mainboard')}
                            >
                              + Main
                            </button>
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() => addCard(card, 'sideboard')}
                            >
                              + Side
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </section>

        {/* Right: Active Deck Editor & Stats */}
        <aside className="panel" aria-label="Deck editor">
          <div className="panel-header">
            <h2 className="panel-title">Decklist</h2>
            <div className="flex-row" style={{ gap: '0.35rem' }}>
              <button
                type="button"
                className="btn btn-sm"
                title="Import decklist from text"
                onClick={() => {
                  setIoText('');
                  setIoNotice(null);
                  setIoModal('import');
                }}
              >
                <Upload size={13} />
                Import
              </button>
              <button
                type="button"
                className="btn btn-sm"
                title="Export decklist to clipboard"
                onClick={() => {
                  setIoText(formatDeckText(deck));
                  setIoNotice(null);
                  setIoModal('export');
                }}
              >
                <Download size={13} />
                Export
              </button>
            </div>
          </div>

          <div className="panel-body form-grid" style={{ gap: '0.65rem', borderBottom: '1px solid var(--border-subtle)' }}>
            <div className="flex-row" style={{ gap: '0.45rem' }}>
              <select
                aria-label="Load preset or saved deck"
                value={decks.some((d) => d.name === deck.name) ? deck.name : ''}
                onChange={(e) => {
                  const found = decks.find((d) => d.name === e.target.value);
                  if (found) setDeck(found);
                }}
                style={{ flex: 1 }}
              >
                <option value="" disabled>
                  Load saved deck...
                </option>
                {decks.map((d) => (
                  <option key={d.name} value={d.name}>
                    {d.name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="btn btn-sm"
                title="Clear current deck"
                onClick={() =>
                  setDeck({
                    name: 'Untitled Deck',
                    format: deck.format,
                    mainboard: [],
                    sideboard: [],
                  })
                }
              >
                <Trash2 size={14} />
              </button>
            </div>

            <div className="flex-row" style={{ gap: '0.45rem' }}>
              <input
                type="text"
                aria-label="Deck name"
                value={deck.name}
                onChange={(e) => setDeck((d) => ({ ...d, name: e.target.value }))}
                style={{ flex: 1 }}
              />
              <select
                aria-label="Deck format"
                value={deck.format}
                onChange={(e) =>
                  setDeck((d) => ({ ...d, format: e.target.value as DeckFormat }))
                }
              >
                {formats.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </select>
            </div>

            {/* Legality Banner */}
            <div
              className="flex-row"
              style={{ justifyContent: 'space-between', alignItems: 'center' }}
            >
              {validation?.valid ? (
                <span className="badge badge-success">
                  <CheckCircle2 size={13} />
                  Legal in {deck.format}
                </span>
              ) : (
                <span className="badge badge-danger">
                  <XCircle size={13} />
                  {validation?.errors.length ?? 0} Legality Issue(s)
                </span>
              )}
              <span className="mono muted" style={{ fontSize: '0.78rem' }}>
                {stats.creatures} Cr · {stats.spells} Sp · {stats.lands} Lnd
              </span>
            </div>

            {validation && !validation.valid ? (
              <ul
                style={{
                  margin: 0,
                  paddingLeft: '1.1rem',
                  fontSize: '0.76rem',
                  color: '#fca5a5',
                }}
              >
                {validation.errors.slice(0, 3).map((err, i) => (
                  <li key={`${err.kind}-${i}`}>{err.message}</li>
                ))}
              </ul>
            ) : null}

            {previewCard ? (
              <div
                style={{
                  padding: '0.6rem',
                  borderRadius: 'var(--radius-sm)',
                  background: 'rgba(0,0,0,0.22)',
                  border: '1px solid var(--border-subtle)',
                  display: 'flex',
                  gap: '0.65rem',
                  alignItems: 'flex-start',
                }}
              >
                <div style={{ width: 96, flexShrink: 0 }}>
                  <CardArtwork
                    name={previewCard.name}
                    setCode={previewCard.set_code}
                    collectorNumber={previewCard.collector_number}
                    variant="inspector"
                    eager
                  />
                </div>
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="flex-row" style={{ justifyContent: 'space-between' }}>
                    <strong style={{ fontSize: '0.86rem' }}>{previewCard.name}</strong>
                    {previewCard.mana_cost ? (
                      <ManaCostPips cost={previewCard.mana_cost} />
                    ) : null}
                  </div>
                  {previewCard.type_line ? (
                    <div className="muted" style={{ fontSize: '0.72rem', marginTop: 2 }}>
                      {previewCard.type_line}
                    </div>
                  ) : null}
                  {previewCard.rules_text ? (
                    <p style={{ margin: '0.35rem 0 0', fontSize: '0.75rem', color: '#cbd5e1' }}>
                      {decodeHtmlEntities(previewCard.rules_text)}
                    </p>
                  ) : null}
                </div>
              </div>
            ) : null}

            {/* Mana Curve Chart */}
            <div aria-label="Mana curve chart">
              <div className="muted" style={{ fontSize: '0.72rem', fontWeight: 600 }}>
                MANA CURVE (NON-LANDS)
              </div>
              <div className="mana-curve">
                {stats.curve.map((count, cmc) => (
                  <div key={cmc} className="curve-col" title={`MV ${cmc === 6 ? '6+' : cmc}: ${count} cards`}>
                    <span className="curve-label">{count > 0 ? count : ''}</span>
                    <div
                      className="curve-bar"
                      style={{ height: `${Math.round((count / stats.maxBucket) * 44)}px` }}
                    />
                    <span className="curve-label">{cmc === 6 ? '6+' : cmc}</span>
                  </div>
                ))}
              </div>
            </div>
          </div>

          {/* Mainboard / Sideboard Tabs */}
          <div className="tablist" role="tablist" aria-label="Deck zones">
            <button
              type="button"
              role="tab"
              className="tab-btn"
              aria-selected={zoneTab === 'mainboard'}
              onClick={() => setZoneTab('mainboard')}
            >
              Mainboard ({mainCount})
            </button>
            <button
              type="button"
              role="tab"
              className="tab-btn"
              aria-selected={zoneTab === 'sideboard'}
              onClick={() => setZoneTab('sideboard')}
            >
              Sideboard ({sideCount})
            </button>
          </div>

          <div
            className="panel-body"
            style={{
              flex: 1,
              overflowY: 'auto',
              display: 'flex',
              flexDirection: 'column',
              gap: '0.35rem',
              maxHeight: 330,
            }}
          >
            {activeList.length === 0 ? (
              <p className="muted" style={{ fontSize: '0.82rem', margin: 0 }}>
                Click any card in the catalog to add it to your {zoneTab}.
              </p>
            ) : (
              activeList.map((entry) => {
                const meta = cardMetaCache.get(entry.name.toLowerCase());
                return (
                  <div
                    key={entry.name}
                    className="flex-row"
                    onMouseEnter={() =>
                      setPreviewCard({
                        name: entry.name,
                        set_code: entry.set_code ?? meta?.set_code ?? null,
                        collector_number: meta?.collector_number ?? null,
                        mana_cost: meta?.mana_cost,
                        rules_text: meta?.rules_text,
                        type_line: meta
                          ? [
                              ...meta.supertypes,
                              ...meta.card_types,
                              ...(meta.subtypes.length ? ['—', ...meta.subtypes] : []),
                            ].join(' ')
                          : undefined,
                      })
                    }
                    style={{
                      justifyContent: 'space-between',
                      padding: '0.3rem 0.45rem',
                      borderRadius: 'var(--radius-sm)',
                      background: 'rgba(255,255,255,0.03)',
                    }}
                  >
                    <div className="flex-row" style={{ gap: '0.45rem', minWidth: 0, flex: 1 }}>
                      <span className="mono" style={{ fontWeight: 700, width: 22 }}>
                        {entry.quantity}×
                      </span>
                      <span
                        style={{
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                          whiteSpace: 'nowrap',
                          fontWeight: 500,
                        }}
                      >
                        {entry.name}
                      </span>
                    </div>
                    <div className="flex-row" style={{ gap: '0.35rem' }}>
                      {meta ? <ManaCostPips cost={meta.mana_cost} /> : null}
                      <button
                        type="button"
                        className="btn btn-sm"
                        aria-label={`Remove one ${entry.name}`}
                        onClick={() => adjustQty(zoneTab, entry.name, -1)}
                      >
                        <Minus size={12} />
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        aria-label={`Add one ${entry.name}`}
                        onClick={() => adjustQty(zoneTab, entry.name, 1)}
                      >
                        <Plus size={12} />
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>

          <div
            className="panel-body flex-row"
            style={{
              borderTop: '1px solid var(--border-subtle)',
              justifyContent: 'space-between',
            }}
          >
            <button
              type="button"
              className="btn"
              onClick={() => {
                onSaveDeck(deck);
                onSelectActiveDeck(deck);
              }}
            >
              <Save size={15} />
              Save Deck
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                onSaveDeck(deck);
                onSelectActiveDeck(deck);
                onGoToLobby();
              }}
            >
              Use in Lobby
            </button>
          </div>
        </aside>
      </div>

      {/* Import / Export Modal */}
      <ModalDialog
        open={ioModal !== null}
        title={ioModal === 'import' ? 'Import Decklist' : 'Export Decklist'}
        onClose={() => setIoModal(null)}
        footer={
          ioModal === 'import' ? (
            <>
              <button type="button" className="btn" onClick={() => setIoModal(null)}>
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={handleImportSubmit}
                disabled={!ioText.trim()}
              >
                <Upload size={15} />
                Import Cards
              </button>
            </>
          ) : (
            <>
              <button type="button" className="btn" onClick={() => setIoModal(null)}>
                Close
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={handleCopyExport}
              >
                <ClipboardCopy size={15} />
                Copy to Clipboard
              </button>
            </>
          )
        }
      >
        <div className="form-grid">
          <p className="muted" style={{ margin: 0, fontSize: '0.84rem' }}>
            {ioModal === 'import'
              ? 'Paste MTGO / Arena / XMage deck text (e.g. "4 Lightning Bolt", "Sideboard", or "SB: 2 Wrath of God").'
              : 'Standard XMage / MTGO deck text format:'}
          </p>
          <textarea
            rows={12}
            value={ioText}
            onChange={(e) => setIoText(e.target.value)}
            readOnly={ioModal === 'export'}
            placeholder={'4 Mountain\n4 Lightning Bolt\n\nSideboard\n2 Fireball'}
            className="mono"
          />
          {ioNotice ? (
            <div className="badge badge-info">{ioNotice}</div>
          ) : null}
        </div>
      </ModalDialog>
    </div>
  );
}
