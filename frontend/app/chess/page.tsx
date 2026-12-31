// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { buildFaqJsonLd } from '../../src/chess/schemas/faq';
import { ChessSanctuaryClient } from '../../src/components/chess/ChessSanctuaryClient';

export const metadata: Metadata = {
  title: 'FIDE × IDE — The Nocturne Parlor | MEOW/ACC Chess Federation',
  description:
    'We added an F to an IDE, and the FIDE moved in. Explore the Nocturne Parlor: interactive FIDE board lessons, live Bullet/Blitz/Rapid Glicko-2 pools, six Nekomimi Atelier strategists, FAQ, and native macOS matchmaking.',
  alternates: { canonical: '/chess' },
};

export default function ChessSanctuaryPage() {
  const faqJsonLd = buildFaqJsonLd();
  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(faqJsonLd) }}
      />
      <Suspense fallback={<div className="cw-realm" />}>
        <ChessSanctuaryClient />
      </Suspense>
    </>
  );
}
