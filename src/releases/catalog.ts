/** The MEOW/ACC catalog. Each release owns its presentation layer and colour field. */

export interface CatalogEntry {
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
    slug: 'heav3ns-code',
    name: 'HEAV3NS-CODE',
    line: 'A native workspace for LUMI. Tell it what you want, watch every step, approve before anything ships.',
    status: 'out-now',
    platform: 'macOS 14+',
    href: '/code',
    field: '#2849bc',
    ink: '#f7faff',
    icon: '/releases/heav3ns-code/app-icon.svg',
  },
];
