// [LAYER: UI]
/** The MEOW/ACC catalog. Each release owns its presentation layer and colour field. */

interface CatalogEntry {
  catalog: string; // MEOW/ACC catalog number
  slug: string;
  name: string;
  line: string;
  status: 'out-now' | 'in-the-lab';
  platform: string;
  href: string;
  field: string; // the release's colour field
  ink: string; // text colour on the field
  icon: string;
}

export const CATALOG: CatalogEntry[] = [
  {
    catalog: 'MA-001',
    slug: 'meowacc',
    name: 'MEOWACC (Native)',
    line: 'The signed Swift/AppKit macOS surgical cockpit. Zero Electron, parallel Mac Pods, Agent Swarm, Computer Use & 0% token markup.',
    status: 'out-now',
    platform: 'macOS 14+ · Native',
    href: '/code',
    field: '#ff2d8d',
    ink: '#ffffff',
    icon: '/releases/meowacc/meowacc-logo.png',
  },
  {
    catalog: 'MA-002',
    slug: 'meowacc-vs',
    name: 'MEOWACC-VS (Classic)',
    line: 'Free forever VS Code extension & CLI powered by the same HEAV3NS-MICRO Rust engine — LUMI sidebar, built-in free models & 0% BYOK markup.',
    status: 'out-now',
    platform: 'VS Code 1.95+ · Free',
    href: '/code',
    field: '#2849bc',
    ink: '#ffffff',
    icon: '/releases/meowacc/meowacc-logo.png',
  },
  {
    catalog: 'MA-003',
    slug: 'agent-arena',
    name: 'AGENT ARENA',
    line: 'Independent OS-sandboxed coding agent testing lab & competitive arcade. Calendar-only Blackwell shuttles, private X-Ray forensics, Replay diffs & zero-dependency self-serve CLI.',
    status: 'out-now',
    platform: 'Web · CLI · REST API',
    href: '/arena',
    field: '#f59e0b',
    ink: '#05060a',
    icon: '/releases/meowacc/meowacc-logo.png',
  },
];
