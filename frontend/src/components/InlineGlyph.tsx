// [LAYER: UI]
'use client';

const GLYPH_PATHS = {
  'arrow-right': { size: 16, strokeWidth: 1.75, d: 'M3 8h10m0 0-3.5-3.5M13 8l-3.5 3.5' },
  check: { size: 14, strokeWidth: 2, d: 'M3.2 8.4 6.5 11.7 13 4.8' },
  cross: { size: 13, strokeWidth: 1.8, d: 'M4 4l8 8m0-8-8 8' },
} as const;

export function InlineGlyph({ kind }: { kind: keyof typeof GLYPH_PATHS }) {
  const spec = GLYPH_PATHS[kind];
  return (
    <svg width={spec.size} height={spec.size} viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d={spec.d}
        stroke="currentColor"
        strokeWidth={spec.strokeWidth}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
