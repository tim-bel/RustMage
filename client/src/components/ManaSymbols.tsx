import type { ManaPoolView } from '../protocol/types';

function pipColorClass(sym: string): string {
  const up = sym.toUpperCase();
  if (up === 'W') return 'mana-pip-W';
  if (up === 'U') return 'mana-pip-U';
  if (up === 'B') return 'mana-pip-B';
  if (up === 'R') return 'mana-pip-R';
  if (up === 'G') return 'mana-pip-G';
  if (up === 'C') return 'mana-pip-C';
  if (up === 'T') return 'mana-pip-tap';
  return 'mana-pip-generic';
}

function isColoredDotSymbol(sym: string): boolean {
  const up = sym.toUpperCase();
  return up === 'W' || up === 'U' || up === 'B' || up === 'R' || up === 'G' || up === 'C';
}

function hybridDotStyle(sym: string): React.CSSProperties | undefined {
  if (!sym.includes('/')) return undefined;
  const parts = sym.toUpperCase().split('/');
  const colorVar = (p: string): string => {
    if (p === 'W') return 'var(--mana-w)';
    if (p === 'U') return 'var(--mana-u)';
    if (p === 'B') return 'var(--mana-b)';
    if (p === 'R') return 'var(--mana-r)';
    if (p === 'G') return 'var(--mana-g)';
    if (p === 'C') return 'var(--mana-c)';
    return '#cbd5e1';
  };
  return {
    background: `linear-gradient(135deg, ${colorVar(parts[0])} 50%, ${colorVar(parts[1] ?? parts[0])} 50%)`,
  };
}

export function ManaCostPips({
  cost,
  compactDots = false,
}: {
  cost: string;
  compactDots?: boolean;
}) {
  if (!cost) return null;
  const tokens = cost.match(/\{([^}]+)\}/g)?.map((t) => t.slice(1, -1)) ?? [];
  if (tokens.length === 0) return null;

  if (compactDots) {
    return (
      <span
        className="mana-row mana-row-dots"
        aria-label={`Mana cost ${cost}`}
        title={cost}
      >
        {tokens.map((sym, i) => {
          const isHybrid = sym.includes('/');
          if (isColoredDotSymbol(sym)) {
            return (
              <span
                key={`${sym}-${i}`}
                className={`mana-dot ${pipColorClass(sym)}`}
                title={`{${sym}}`}
                aria-hidden="true"
              />
            );
          }
          if (isHybrid) {
            return (
              <span
                key={`${sym}-${i}`}
                className="mana-dot"
                style={hybridDotStyle(sym)}
                title={`{${sym}}`}
                aria-hidden="true"
              />
            );
          }
          return (
            <span
              key={`${sym}-${i}`}
              className="mana-dot-generic"
              title={`{${sym}}`}
              aria-hidden="true"
            >
              {sym.toUpperCase() === 'T' ? '↻' : sym}
            </span>
          );
        })}
      </span>
    );
  }

  return (
    <span className="mana-row" aria-label={`Mana cost ${cost}`}>
      {tokens.map((sym, i) => (
        <span
          key={`${sym}-${i}`}
          className={`mana-pip ${pipColorClass(sym)}`}
          style={hybridDotStyle(sym)}
          title={`{${sym}}`}
        >
          {sym.toUpperCase() === 'T' ? '↻' : sym}
        </span>
      ))}
    </span>
  );
}

export function ManaPoolBar({ pool }: { pool: ManaPoolView }) {
  const entries: { key: keyof ManaPoolView; label: string; sym: string }[] = [
    { key: 'w', label: 'White', sym: 'W' },
    { key: 'u', label: 'Blue', sym: 'U' },
    { key: 'b', label: 'Black', sym: 'B' },
    { key: 'r', label: 'Red', sym: 'R' },
    { key: 'g', label: 'Green', sym: 'G' },
    { key: 'c', label: 'Colorless', sym: 'C' },
  ];

  return (
    <div className="flex-row" aria-label="Mana Pool" style={{ gap: '0.35rem' }}>
      {entries.map(({ key, label, sym }) => {
        const amt = pool[key];
        return (
          <span
            key={key}
            title={`${label} mana: ${amt}`}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '3px',
              opacity: amt > 0 ? 1 : 0.42,
              padding: '2px 5px',
              borderRadius: '999px',
              background: amt > 0 ? 'rgba(255,255,255,0.08)' : 'transparent',
            }}
          >
            <span className={`mana-pip ${pipColorClass(sym)}`}>{sym}</span>
            <span className="mono" style={{ fontSize: '0.78rem', fontWeight: 700 }}>
              {amt}
            </span>
          </span>
        );
      })}
    </div>
  );
}
