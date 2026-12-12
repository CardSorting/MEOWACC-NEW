import type { Metadata } from 'next';
import Link from 'next/link';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { Icon } from '@/components/Icon';
import { HomePricingAndFaq } from '@/components/studio/HomePricingAndFaq';
import { HOME_FAQ_JSONLD } from '@/components/studio/homeFaqData';
import { CATALOG } from '@/releases/catalog';
import './home.css';

export const metadata: Metadata = {
  alternates: { canonical: '/' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/',
    title: 'MEOW/ACC — the publishing studio of HEAV3NS',
    description:
      'MEOW/ACC publishes what the HEAV3NS lab builds. Release 001: HEAV3NS-CODE, a native macOS workspace for LUMI.',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC — MA-001 HEAV3NS-CODE preview',
      },
    ],
  },
  twitter: {
    card: 'summary_large_image',
    title: 'MEOW/ACC — the publishing studio of HEAV3NS',
    description:
      'MEOW/ACC publishes what the HEAV3NS lab builds. Release 001: HEAV3NS-CODE, a native macOS workspace for LUMI.',
    images: ['/og/home.png'],
  },
};

const orgJsonLd = {
  '@context': 'https://schema.org',
  '@type': 'Organization',
  name: 'MEOW/ACC',
  url: 'https://meowacc.com',
  description: 'The publishing studio of HEAV3NS, an experimental media lab.',
  parentOrganization: {
    '@type': 'Organization',
    name: 'HEAV3NS',
    url: 'https://heav3ns.com',
  },
};

export default function StudioHome() {
  const release = CATALOG[0];
  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(orgJsonLd) }}
      />
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(HOME_FAQ_JSONLD) }}
      />
      <StudioHeader tone="blush" current="releases" />
      <main id="main">
        <section className="home-hero" aria-labelledby="home-title">
          <div className="home-hero__inner">
            <h1 id="home-title" className="home-hero__title">
              We <span className="home-hero__pink">publish</span> what the lab builds.
            </h1>
            <p className="home-hero__lede">
              MEOW/ACC is the publishing studio of HEAV3NS. When an artifact from the lab is ready to meet the world,
              we give it a catalog number, a launch and a page of its own, and ship it with its evidence.
            </p>

            <article className="poster" aria-labelledby="poster-title" style={{ ['--field' as string]: release.field }}>
              <span className="poster__ear poster__ear--l" aria-hidden="true" />
              <span className="poster__ear poster__ear--r" aria-hidden="true" />
              <div className="poster__body">
                <div className="poster__meta">
                  <span className="poster__cat">{release.catalog}</span>
                  <span className="poster__status"><span className="poster__dot" />Out now</span>
                </div>
                <div className="poster__head">
                  <img src={release.icon} alt="" width={88} height={88} className="poster__icon" />
                  <div>
                    <h2 id="poster-title" className="poster__title">{release.name}</h2>
                    <p className="poster__line">{release.line}</p>
                  </div>
                </div>
                <div className="poster__actions">
                  <Link href="/code" className="btn btn--ivory">See the release <Icon name="arrow-right" /></Link>
                  <Link href="/auth?mode=signup&plan=solo&interval=annual" className="btn btn--pink">Start Free ($0/mo)</Link>
                  <a href="#pricing" className="btn btn--ghost-ink">Pricing &amp; FAQ</a>
                </div>
                <figure className="poster__shot">
                  <img src="/releases/heav3ns-code/03-approval.webp" width={1586} height={992}
                    alt="HEAV3NS-CODE asking for approval before running git diff --stat, with Deny and Allow Once buttons" />
                </figure>
                <div className="poster__foot">
                  <span>{release.platform} · Apple Silicon &amp; Intel · Signed &amp; notarized</span>
                  <span>Published by MEOW/ACC</span>
                </div>
              </div>
              <div className="sticker" aria-hidden="true">
                <span className="sticker__ear sticker__ear--l" />
                <span className="sticker__ear sticker__ear--r" />
                <span className="sticker__face">Release<br /><b>001</b></span>
              </div>
            </article>
          </div>
        </section>

        <section id="catalog" className="catalog" aria-labelledby="catalog-title">
          <div className="section-inner">
            <h2 id="catalog-title" className="studio-h2">The catalog</h2>
            <p className="studio-sub">Every release gets a catalog number and keeps it for good.</p>
            <ol className="catalog__list">
              {CATALOG.map((r) => (
                <li key={r.catalog}>
                  <Link href={r.href} className="catalog__row" style={{ ['--field' as string]: r.field }}>
                    <span className="catalog__num">{r.catalog}</span>
                    <img src={r.icon} alt="" width={48} height={48} className="catalog__icon" />
                    <span className="catalog__name">{r.name}<small>{r.line}</small></span>
                    <span className="catalog__plat">{r.platform}</span>
                    <span className="catalog__status">Out now</span>
                    <Icon name="arrow-right" size={22} className="catalog__go" />
                  </Link>
                </li>
              ))}
              <li>
                <div className="catalog__row catalog__row--empty">
                  <span className="catalog__num">MA-002</span>
                  <span className="catalog__blank" aria-hidden="true" />
                  <span className="catalog__name">Still in the lab<small>Announced when it’s ready to ship. Not before.</small></span>
                </div>
              </li>
            </ol>
          </div>
        </section>

        <section id="studio" className="studio" aria-labelledby="studio-title">
          <div className="section-inner">
            <h2 id="studio-title" className="studio-h2">How a release gets published</h2>
            <ol className="stepper">
              {[
                ['Built in the lab', 'HEAV3NS makes the artifact, uses it, breaks it and keeps the history: ADRs, incidents, failures and all.'],
                ['Published by MEOW/ACC', 'The studio gives it a catalog number, a launch film and a presentation layer built around the product itself.'],
                ['Released with evidence', 'Real screens, signed builds and published checksums, so you can verify every release yourself.'],
              ].map(([title, body], i) => (
                <li key={title} className="stepper__step">
                  <span className="stepper__pill"><span className="stepper__n">{i + 1}</span>{['Lab', 'Studio', 'Release'][i]}</span>
                  <h3>{title}</h3>
                  <p>{body}</p>
                </li>
              ))}
            </ol>

            <div className="provenance">
              <div>
                <h3 className="provenance__title">A HEAV3NS studio</h3>
                <p>
                  HEAV3NS is an experimental media lab. It builds software, systems, media and physical artifacts for the agent age,
                  releases them, and studies what survives contact with the world. MEOW/ACC is where those releases get published.
                </p>
              </div>
              <a className="btn btn--ghost-plum" href="https://heav3ns.com" rel="noopener">Visit HEAV3NS <Icon name="arrow-up-right" /></a>
            </div>
          </div>
        </section>

        <HomePricingAndFaq />
      </main>
      <StudioFooter />
    </>
  );
}
