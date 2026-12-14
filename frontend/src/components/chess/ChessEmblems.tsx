// [LAYER: UI]
// Crisp authored geometric SVG emblems for the MEOW/ACC Nocturne Chess World.

export function AstralStarIcon({ size = 14, color = 'currentColor' }: { size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M8 0.75L9.75 6.25L15.25 8L9.75 9.75L8 15.25L6.25 9.75L0.75 8L6.25 6.25L8 0.75Z"
        fill={color}
      />
    </svg>
  );
}

export function RarityStars({ count, color = '#e8c987' }: { count: 4 | 5; color?: string }) {
  return (
    <span
      style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}
      aria-label={`${count}-star strategist`}
    >
      {Array.from({ length: count }).map((_, i) => (
        <AstralStarIcon key={i} size={11} color={color} />
      ))}
    </span>
  );
}

export function PoolTempoIcon({ pool, size = 16 }: { pool: 'bullet' | 'blitz' | 'rapid'; size?: number }) {
  if (pool === 'bullet') {
    return (
      <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <path d="M9.5 1.5L3.5 9H8L6.5 14.5L12.5 7H8L9.5 1.5Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
      </svg>
    );
  }
  if (pool === 'blitz') {
    return (
      <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <circle cx="8" cy="9" r="5.25" stroke="currentColor" strokeWidth="1.5" />
        <path d="M8 6.25V9L10 10.5M6 2H10" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path d="M3 3.5H13M3 12.5H13M4.5 3.5C4.5 6.5 8 7 8 8C8 9 4.5 9.5 4.5 12.5M11.5 3.5C11.5 6.5 8 7 8 8C8 9 11.5 9.5 11.5 12.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  );
}

export function CrownEmblem({ size = 15, color = '#e8c987' }: { size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M2 12L3.2 5L6.2 7.8L8 3.5L9.8 7.8L12.8 5L14 12H2Z"
        stroke={color}
        strokeWidth="1.4"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function ShieldCheckIcon({ size = 15, color = '#34d399' }: { size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path d="M8 1.5L13.5 3.8V7.8C13.5 11.1 11.1 13.7 8 14.7C4.9 13.7 2.5 11.1 2.5 7.8V3.8L8 1.5Z" stroke={color} strokeWidth="1.4" strokeLinejoin="round" />
      <path d="M5.5 8.1L7.2 9.8L10.7 6.3" stroke={color} strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
