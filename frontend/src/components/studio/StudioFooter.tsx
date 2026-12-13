import Link from 'next/link';
import { MeowMark } from './MeowMark';

interface FooterLinkItem {
  label: string;
  href: string;
  external?: boolean;
}

interface FooterGroup {
  id: string;
  heading: string;
  links: FooterLinkItem[];
}

const FOOTER_GROUPS: FooterGroup[] = [
  {
    id: 'footer-market',
    heading: 'Market & Index',
    links: [
      { label: 'Tokenomics rankings', href: '/' },
      { label: 'MEOW-10 benchmark index', href: '/meow10' },
      { label: 'Gainers & cap inversions', href: '/movers' },
      { label: 'Newly observed models', href: '/new' },
      { label: 'Market heatmap', href: '/heatmap' },
      { label: 'Global market charts', href: '/charts' },
    ],
  },
  {
    id: 'footer-directory',
    heading: 'Exchanges & Signals',
    links: [
      { label: 'Provider exchanges (65)', href: '/providers' },
      { label: 'Coding harnesses', href: '/harnesses' },
      { label: 'Tokenomics categories', href: '/categories' },
      { label: 'Wire protocols & runtimes', href: '/protocols' },
      { label: 'Quantitative signals', href: '/signals' },
      { label: 'Historical snapshots', href: '/snapshots' },
    ],
  },
  {
    id: 'footer-tools',
    heading: 'Tools & Research',
    links: [
      { label: 'Execution pair screener', href: '/screener' },
      { label: 'Compare models', href: '/compare' },
      { label: 'Workload converter', href: '/converter' },
      { label: 'Watchlist & fleet simulator', href: '/watchlist' },
      { label: 'Embeddable SVG widgets', href: '/widgets' },
      { label: 'Methodology & glossary', href: '/methodology' },
    ],
  },
  {
    id: 'footer-workspace',
    heading: 'Studio & Account',
    links: [
      { label: 'Telemetry analytics', href: '/analytics' },
      { label: 'Org ops & accounting', href: '/ops' },
      { label: 'Pricing & plans', href: '/pricing' },
      { label: 'Account & workspaces', href: '/account' },
      { label: 'Dashboard settings', href: '/settings' },
      { label: 'Sign in & sign up', href: '/auth' },
    ],
  },
  {
    id: 'footer-releases',
    heading: 'Releases & Lab',
    links: [
      { label: 'All releases', href: '/releases' },
      { label: 'MA-001 · HEAV3NS-CODE', href: '/code' },
      { label: 'Watch the launch film', href: '/code#film' },
      { label: 'Install & verify', href: '/code#install' },
      { label: 'HEAV3NS Lab', href: 'https://heav3ns.com', external: true },
      { label: 'heav3ns.com/code', href: 'https://heav3ns.com/code', external: true },
    ],
  },
];

export function StudioFooter() {
  return (
    <footer className="studio-footer">
      <div className="studio-footer__inner">
        <div className="studio-footer__top">
          <div className="studio-footer__brand">
            <MeowMark size={44} />
            <div>
              <p className="studio-footer__title">MEOW/ACC</p>
              <p className="studio-footer__copy">
                The publishing studio of{' '}
                <a href="https://heav3ns.com" rel="noopener noreferrer">
                  HEAV3NS
                </a>
                , an experimental media lab. The lab builds the machinery; the studio elevates it
                into finished experiences and ships signed, verifiable builds.
              </p>
            </div>
          </div>
        </div>

        <nav aria-label="Footer" className="studio-footer__nav">
          {FOOTER_GROUPS.map((group) => (
            <section key={group.id} aria-labelledby={group.id} className="studio-footer__col">
              <h2 id={group.id}>{group.heading}</h2>
              <ul className="studio-footer__list">
                {group.links.map((item) => (
                  <li key={item.href}>
                    {item.external ? (
                      <a
                        href={item.href}
                        rel="noopener noreferrer"
                        className="studio-footer__link studio-footer__link--ext"
                      >
                        <span>{item.label}</span>
                        <span className="studio-footer__ext-arrow" aria-hidden="true">
                          ↗
                        </span>
                      </a>
                    ) : (
                      <Link href={item.href} className="studio-footer__link">
                        {item.label}
                      </Link>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </nav>

        <div className="studio-footer__bar">
          <p className="studio-footer__mandate">WE ARE ALL BENEATH THE HEAV3NS. KEEP BUILDING.</p>
          <p className="studio-footer__meta">
            <span>Signed &amp; notarized macOS releases · Verified SHA-256 · </span>
            <Link href="/privacy" className="studio-footer__meta-link">
              Zero-PII Privacy
            </Link>
          </p>
        </div>
      </div>
    </footer>
  );
}
