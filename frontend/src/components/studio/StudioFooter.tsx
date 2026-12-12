import Link from 'next/link';
import { MeowMark } from './MeowMark';

export function StudioFooter() {
  return (
    <footer className="studio-footer">
      <div className="studio-footer__inner">
        <div className="studio-footer__brand">
          <MeowMark size={44} />
          <div>
            <p className="studio-footer__title">MEOW/ACC</p>
            <p className="studio-footer__copy">
              The publishing studio of{' '}
              <a href="https://heav3ns.com" rel="noopener">HEAV3NS</a>, an experimental media lab.
              The lab builds the machinery; the studio elevates it into finished experiences and ships signed, verifiable builds.
            </p>
          </div>
        </div>
        <nav aria-label="Footer" className="studio-footer__nav">
          <div>
            <h2>Catalog</h2>
            <Link href="/code">MA-001 · HEAV3NS-CODE</Link>
            <Link href="/code#film">Watch the launch film</Link>
            <Link href="/code#install">Install &amp; verify</Link>
          </div>
          <div>
            <h2>Studio</h2>
            <Link href="/#catalog">All releases</Link>
            <Link href="/rankings">Velocity rankings</Link>
            <Link href="/ops">Org ops &amp; accounting</Link>
            <Link href="/account">Account &amp; workspaces</Link>
            <Link href="/settings">Dashboard settings</Link>
            <Link href="/auth">Sign in</Link>
          </div>
          <div>
            <h2>Parent Lab</h2>
            <a href="https://heav3ns.com" rel="noopener">HEAV3NS Lab</a>
            <a href="https://heav3ns.com/code" rel="noopener">heav3ns.com/code</a>
          </div>
        </nav>
        <div className="studio-footer__bar">
          <p className="studio-footer__mandate">WE ARE ALL BENEATH THE HEAV3NS. KEEP BUILDING.</p>
          <p className="studio-footer__meta">Signed &amp; notarized macOS releases · Verified SHA-256</p>
        </div>
      </div>
    </footer>
  );
}
