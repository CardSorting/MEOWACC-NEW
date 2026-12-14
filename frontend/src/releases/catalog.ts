// [LAYER: UI]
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
    slug: 'meowacc',
    name: 'MEOWACC',
    line: 'Your accelerated nekomimi coding cockpit. Tell it what you want, watch every diff live, approve before anything ships.',
    status: 'out-now',
    platform: 'macOS 14+',
    href: '/code',
    field: '#ff2d8d',
    ink: '#ffffff',
    icon: '/releases/meowacc/meowacc-logo.png',
  },
];
