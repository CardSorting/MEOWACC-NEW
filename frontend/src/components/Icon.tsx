// [LAYER: UI]
import type { SVGProps } from 'react';

type IconName =
  | 'download'
  | 'play'
  | 'pause'
  | 'copy'
  | 'check'
  | 'apple'
  | 'terminal'
  | 'shield'
  | 'arrow-right'
  | 'arrow-up-right'
  | 'archive'
  | 'rewind'
  | 'sparkle'
  | 'chevron-down'
  | 'flip'
  | 'activity'
  | 'lock';

const PATHS: Record<IconName, string> = {
  download: 'M12 3v12m0 0-5-5m5 5 5-5M4 19h16',
  play: 'M8 5.5v13l11-6.5-11-6.5Z',
  pause: 'M7 5h3.5v14H7zm6.5 0H17v14h-3.5z',
  copy: 'M9 9h10v10H9zM5 15V5h10',
  check: 'm5 12.5 4.5 4.5L19 7.5',
  apple: 'M16.4 12.6c0-2.3 1.9-3.4 2-3.5-1.1-1.6-2.8-1.8-3.4-1.8-1.4-.2-2.8.8-3.5.8-.7 0-1.8-.8-3-.8-1.6 0-3 .9-3.8 2.3-1.6 2.8-.4 7 1.2 9.2.8 1.1 1.7 2.4 2.9 2.3 1.2 0 1.6-.7 3-.7s1.8.7 3 .7c1.3 0 2.1-1.1 2.8-2.3.9-1.3 1.3-2.5 1.3-2.6 0 0-2.5-1-2.5-3.6ZM14.2 5.8c.6-.8 1.1-1.8 1-2.8-.9 0-2 .6-2.7 1.4-.6.7-1.1 1.7-1 2.7 1 .1 2-.5 2.7-1.3Z',
  terminal: 'M4 5h16v14H4zM8 10l3 2.5L8 15m5 0h3',
  shield: 'M12 3 5 6v5.5c0 4.2 3 7.7 7 9 4-1.3 7-4.8 7-9V6l-7-3Zm-3.2 9.2 2.2 2.2 4.2-4.4',
  'arrow-right': 'M5 12h14m-6-6 6 6-6 6',
  'arrow-up-right': 'M7 17 17 7M9 7h8v8',
  archive: 'M4 7h16v13H4zM3 4h18v3H3zm7 7h4',
  rewind: 'M11 7 5 12l6 5V7Zm8 0-6 5 6 5V7Z',
  sparkle: 'M12 3c.6 4.2 2.8 6.4 7 7-4.2.6-6.4 2.8-7 7-.6-4.2-2.8-6.4-7-7 4.2-.6 6.4-2.8 7-7Z',
  'chevron-down': 'm6 9 6 6 6-6',
  flip: 'M7 16V4m0 0L3 8m4-4 4 4m6 0v12m0 0 4-4m-4 4-4-4',
  activity: 'M3 12h4l2.5-7 5 14 2.5-7H21',
  lock: 'M7 11V7a5 5 0 0 1 10 0v4M5 11h14v10H5z',
};

const FILLED: IconName[] = ['play', 'pause', 'apple', 'sparkle'];

export function Icon({ name, size = 18, ...rest }: { name: IconName; size?: number } & SVGProps<SVGSVGElement>) {
  const filled = FILLED.includes(name);
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" focusable="false"
      fill={filled ? 'currentColor' : 'none'} stroke={filled ? 'none' : 'currentColor'}
      strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" {...rest}>
      <path d={PATHS[name]} />
    </svg>
  );
}
