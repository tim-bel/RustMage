import type {
  CardCatalogEntry,
  CardView,
  ManaColor,
  PermanentView,
} from '../protocol/types';
import { CardArtwork } from './CardArtwork';
import { ManaCostPips } from './ManaSymbols';

type CardLike = CardView | PermanentView | CardCatalogEntry;

export function decodeHtmlEntities(text: string): string {
  if (!text) return '';
  return text
    .replace(/&mdash;/gi, '—')
    .replace(/&ndash;/gi, '–')
    .replace(/&amp;/gi, '&')
    .replace(/&quot;/gi, '"')
    .replace(/&#39;|&apos;/gi, "'")
    .replace(/&nbsp;/gi, ' ')
    .replace(/&lt;/gi, '<')
    .replace(/&gt;/gi, '>')
    .replace(/&#(\d+);/g, (_m, dec) => String.fromCharCode(Number(dec)));
}

export function shouldShowPT(card: {
  card_types: string[];
  power?: number | string | null;
  toughness?: number | string | null;
}): boolean {
  if (card.power == null || card.toughness == null) return false;
  if (card.card_types.includes('Creature')) return true;
  const p = Number(card.power);
  const t = Number(card.toughness);
  return (Number.isFinite(p) && p !== 0) || (Number.isFinite(t) && t !== 0);
}

function frameColorClass(colors: ManaColor[], cardTypes: string[]): string {
  if (colors.length > 1) return 'color-M';
  if (colors.length === 1) return `color-${colors[0]}`;
  if (cardTypes.includes('Artifact')) return 'color-A';
  return '';
}

function isPermanent(card: CardLike): card is PermanentView {
  return 'tapped' in card;
}

interface CardTileProps {
  card: CardLike;
  compact?: boolean;
  eagerArt?: boolean;
  playable?: boolean;
  targetable?: boolean;
  selected?: boolean;
  onClick?: () => void;
  onInspect?: () => void;
  actionLabel?: string;
}

export function CardTile({
  card,
  compact = false,
  eagerArt = false,
  playable = false,
  targetable = false,
  selected = false,
  onClick,
  onInspect,
  actionLabel,
}: CardTileProps) {
  const perm = isPermanent(card) ? card : null;
  const isLand = card.card_types.includes('Land');
  const typeLine = [
    ...card.supertypes,
    ...card.card_types,
    ...(card.subtypes.length ? ['—', ...card.subtypes] : []),
  ].join(' ');
  const cleanRules = decodeHtmlEntities(card.rules_text);

  const classes = [
    'mtg-card',
    frameColorClass(card.colors, card.card_types),
    compact ? 'compact' : '',
    isLand && perm ? 'land-card' : '',
    onClick ? 'interactive' : '',
    playable ? 'playable' : '',
    targetable || selected ? 'targetable' : '',
    perm?.tapped ? 'tapped' : '',
    perm?.attacking ? 'attacking' : '',
    perm?.blocking ? 'blocking' : '',
  ]
    .filter(Boolean)
    .join(' ');

  const hasPT = shouldShowPT(card);
  const hasLoyalty =
    card.loyalty != null &&
    (card.card_types.includes('Planeswalker') || Number(card.loyalty) !== 0);

  return (
    <button
      type="button"
      className={classes}
      onClick={onClick}
      onMouseEnter={onInspect}
      onFocus={onInspect}
      title={`${card.name} — ${typeLine}${cleanRules ? `\n${cleanRules}` : ''}`}
    >
      <div className="card-head">
        <span className="card-name">{card.name}</span>
        {card.mana_cost ? <ManaCostPips cost={card.mana_cost} compactDots /> : null}
      </div>

      <CardArtwork
        name={card.name}
        setCode={'set_code' in card ? card.set_code : null}
        collectorNumber={'collector_number' in card ? card.collector_number : null}
        variant="tile"
        eager={eagerArt}
      />

      <div className="card-type">{typeLine}</div>

      {cleanRules ? (
        <div className="card-rules">{cleanRules}</div>
      ) : card.keywords.length > 0 ? (
        <div className="card-rules muted" style={{ fontStyle: 'italic' }}>
          {card.keywords.join(', ')}
        </div>
      ) : null}

      {perm &&
      (perm.summoning_sick ||
        perm.attacking ||
        perm.blocking ||
        perm.damage > 0 ||
        perm.counters.length > 0) ? (
        <div className="card-status-strip">
          {perm.summoning_sick ? <span className="card-flag sick">Sick</span> : null}
          {perm.attacking ? <span className="card-flag dmg">ATK</span> : null}
          {perm.blocking ? <span className="card-flag">BLK</span> : null}
          {perm.damage > 0 ? (
            <span className="card-flag dmg">-{perm.damage} dmg</span>
          ) : null}
          {perm.counters.map((c) => (
            <span key={c.kind} className="card-flag">
              {c.count}× {c.kind}
            </span>
          ))}
        </div>
      ) : null}

      {actionLabel || hasPT || hasLoyalty || card.keywords.length > 0 ? (
        <div className="card-footer">
          {actionLabel ? (
            <span className="badge badge-accent" style={{ fontSize: '0.6rem', padding: '1px 4px' }}>
              {actionLabel}
            </span>
          ) : card.keywords.length > 0 ? (
            <span
              className="muted"
              style={{
                fontSize: '0.62rem',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
              }}
            >
              {card.keywords.slice(0, 2).join(', ')}
            </span>
          ) : (
            <span />
          )}
          {hasPT ? (
            <span className="card-pt">
              {card.power}/{card.toughness}
            </span>
          ) : hasLoyalty ? (
            <span className="card-pt">⛨ {card.loyalty}</span>
          ) : null}
        </div>
      ) : null}
    </button>
  );
}
