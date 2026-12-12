import Link from 'next/link';
import { MeowMark } from './MeowMark';

export function StudioHeader({
  tone = 'blush',
  current,
}: {
  tone?: 'blush' | 'pink';
  current?: 'releases' | 'code' | 'rankings' | 'providers' | 'analytics' | 'pricing' | 'ops' | 'auth' | 'account' | 'settings';
}) {
  return (
    <header className={`studio-header studio-header--${tone}`}>
      <a className="skip-link" href="#main">Skip to content</a>
      <div className="studio-header__inner">
        <Link href="/" className="studio-brand" aria-label="MEOW/ACC home">
          <MeowMark size={34} inverse={tone === 'pink'} />
          <span className="studio-brand__word">MEOW<span className="studio-brand__slash">/</span>ACC</span>
        </Link>
        <nav aria-label="Studio" className="studio-nav">
          <Link href="/" aria-current={current === 'rankings' ? 'page' : undefined}>Rankings</Link>
          <Link href="/providers" aria-current={current === 'providers' ? 'page' : undefined}>Providers</Link>
          <Link href="/analytics" aria-current={current === 'analytics' ? 'page' : undefined}>Analytics</Link>
          <Link href="/releases" aria-current={current === 'releases' ? 'page' : undefined}>Releases</Link>
          <Link href="/pricing" aria-current={current === 'pricing' ? 'page' : undefined}>Pricing</Link>
          <Link href="/ops" aria-current={current === 'ops' ? 'page' : undefined}>Ops</Link>
          <Link
            href="/account"
            aria-current={current === 'account' || current === 'settings' || current === 'auth' ? 'page' : undefined}
          >
            Account
          </Link>
          <a href="https://heav3ns.com" rel="noopener">HEAV3NS</a>
          {current === 'code' ? (
            <a href="#install" className="studio-nav__cta"><span className="studio-nav__long">Get HEAV3NS-CODE</span><span className="studio-nav__short" aria-hidden="true">Install</span></a>
          ) : current === 'account' || current === 'settings' ? (
            <Link href="/auth" className="studio-nav__cta">Sign In</Link>
          ) : (
            <Link href="/code" className="studio-nav__cta">MA-001 is out</Link>
          )}
        </nav>
      </div>
    </header>
  );
}
