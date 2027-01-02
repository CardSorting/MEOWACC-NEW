// [LAYER: UI]
// Crisp geometric SVG Championship Division emblems & Ranked Ladder medallions
// honoring AGENT_ARENA_CREATIVE_DIRECTION.md §03 and DESIGN.md craft rules.

const DIVISION_COLORS: Record<string, string> = {
  precision: '#60a5fa',
  velocity: '#00e5ff',
  economy: '#f59e0b',
  memory: '#a78bfa',
  endurance: '#94a3b8',
  recovery: '#30d158',
  consistency: '#34d399',
  grand: '#fbbf24',
};

export function divisionAccent(id: string): string {
  return DIVISION_COLORS[id] ?? '#f59e0b';
}

export function ArenaDivisionEmblem({ id, size = 28 }: { id: string; size?: number }) {
  const stroke = divisionAccent(id);
  return (
    <svg width={size} height={size} viewBox="0 0 28 28" fill="none" aria-hidden="true" focusable="false">
      {id === 'precision' && (
        <>
          <circle cx="14" cy="14" r="8.5" stroke={stroke} strokeWidth="1.8" />
          <circle cx="14" cy="14" r="2.6" fill={stroke} />
          <path d="M14 2.5v4.2M14 21.3v4.2M2.5 14h4.2M21.3 14h4.2" stroke={stroke} strokeWidth="1.8" strokeLinecap="round" />
        </>
      )}
      {id === 'velocity' && (
        <>
          <path d="M4.5 19.5 13 14 4.5 8.5" stroke={stroke} strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M13 19.5 23.5 14 13 8.5" stroke={stroke} strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" />
        </>
      )}
      {id === 'economy' && (
        <>
          <rect x="4.5" y="6.5" width="19" height="15" rx="4" stroke={stroke} strokeWidth="1.8" />
          <path d="M9.5 14h9M14 9.5v9" stroke={stroke} strokeWidth="1.8" strokeLinecap="round" />
          <circle cx="9.5" cy="14" r="1.6" fill={stroke} />
          <circle cx="18.5" cy="14" r="1.6" fill={stroke} />
        </>
      )}
      {id === 'memory' && (
        <>
          <circle cx="14" cy="14" r="10" stroke={stroke} strokeWidth="1.6" strokeDasharray="4 3" />
          <circle cx="14" cy="14" r="6" stroke={stroke} strokeWidth="1.8" />
          <circle cx="14" cy="14" r="2.4" fill={stroke} />
        </>
      )}
      {id === 'endurance' && (
        <>
          <path d="M6 5.5h16v6.5c0 5.4-3.3 9.2-8 11-4.7-1.8-8-5.6-8-11V5.5Z" stroke={stroke} strokeWidth="1.8" strokeLinejoin="round" />
          <path d="M14 9v9M10.5 12h7" stroke={stroke} strokeWidth="1.8" strokeLinecap="round" />
        </>
      )}
      {id === 'recovery' && (
        <>
          <path d="M21.5 12.5A7.8 7.8 0 1 0 19 19.7" stroke={stroke} strokeWidth="1.9" strokeLinecap="round" />
          <path d="M22 7.5v5.3h-5.3" stroke={stroke} strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M11 14.5 13.5 17 17.5 12" stroke={stroke} strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
        </>
      )}
      {id === 'consistency' && (
        <>
          <path d="M14 3.5 22.5 14 14 24.5 5.5 14 14 3.5Z" stroke={stroke} strokeWidth="1.8" strokeLinejoin="round" />
          <path d="M14 8.5 18.5 14 14 19.5 9.5 14 14 8.5Z" fill={stroke} fillOpacity="0.28" stroke={stroke} strokeWidth="1.5" />
        </>
      )}
      {(id === 'grand' || !DIVISION_COLORS[id]) && (
        <>
          <path d="M14 2.5 20.5 15.5 14 12.5 7.5 15.5 14 2.5Z" fill={stroke} />
          <path d="M14 15.5 19.2 24.5H8.8L14 15.5Z" fill="#f7faff" fillOpacity="0.88" />
        </>
      )}
    </svg>
  );
}

export function ArenaRankMedallion({ rank }: { rank: 1 | 2 | 'open' }) {
  if (rank === 1) {
    return (
      <span className="rank-medal rank-medal--gold" aria-label="Rank 1 Resident Champion">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path d="M4 17 6 8l6 4 6-4 2 9H4Z" fill="#05060a" />
        </svg>
        <span>#1</span>
      </span>
    );
  }
  if (rank === 2) {
    return (
      <span className="rank-medal rank-medal--silver" aria-label="Rank 2 Control Baseline">
        <span>#2</span>
      </span>
    );
  }
  return (
    <span className="rank-medal rank-medal--open" aria-label="Open Challenger Slot">
      <span>?</span>
    </span>
  );
}
