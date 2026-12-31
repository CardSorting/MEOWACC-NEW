// [LAYER: UI]
/** MEOW/ACC mark: a rounded tile wearing cat ears, with the studio slash. */
export function MeowMark({ size = 34, title, inverse = false }: { size?: number; title?: string; inverse?: boolean }) {
  const tile = inverse ? '#ffffff' : 'var(--pink-500, #ff2d8d)';
  const ear = inverse ? '#ffd1e6' : 'var(--pink-600, #ef156c)';
  const ink = inverse ? '#ff2d8d' : '#ffffff';
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" role={title ? 'img' : undefined} aria-hidden={title ? undefined : true} aria-label={title}>
      <path d="M7 15.5 8.6 4.8c.2-1.3 1.8-1.8 2.7-.8l6.1 6.6Z" fill={ear} />
      <path d="M33 15.5 31.4 4.8c-.2-1.3-1.8-1.8-2.7-.8l-6.1 6.6Z" fill={ear} />
      <rect x="4" y="9" width="32" height="28" rx="11" fill={tile} />
      <path d="M22.6 15.5 17.4 30.5" stroke={ink} strokeWidth="3.4" strokeLinecap="round" />
      <circle cx="12.5" cy="25" r="2.1" fill={ink} />
      <circle cx="27.5" cy="25" r="2.1" fill={ink} />
    </svg>
  );
}
