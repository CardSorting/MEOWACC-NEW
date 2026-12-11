import Link from 'next/link';
import { MeowMark } from './MeowMark';

export function StudioHeader({ tone = 'blush', current }: { tone?: 'blush' | 'pink'; current?: 'releases' | 'code' }) {
  return (
    <header className={`studio-header studio-header--${tone}`}>
      <a className="skip-link" href="#main">Skip to content</a>
      <div className="studio-header__inner">
        <Link href="/" className="studio-brand" aria-label="MEOW/ACC home">
          <MeowMark size={34} inverse={tone === 'pink'} />
          <span className="studio-brand__word">MEOW<span className="studio-brand__slash">/</span>ACC</span>
        </Link>
        <nav aria-label="Studio" className="studio-nav">
          <Link href="/#catalog" aria-current={current === 'releases' ? 'page' : undefined}>Releases</Link>
          <Link href="/#studio">Studio</Link>
          <a href="https://heav3ns.com" rel="noopener">HEAV3NS</a>
          {current === 'code' ? (
            <a href="#install" className="studio-nav__cta"><span className="studio-nav__long">Get HEAV3NS-CODE</span><span className="studio-nav__short" aria-hidden="true">Install</span></a>
          ) : (
            <Link href="/code" className="studio-nav__cta">MA-001 is out</Link>
          )}
        </nav>
      </div>
    </header>
  );
}
