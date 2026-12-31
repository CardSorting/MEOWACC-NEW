// [LAYER: UI]
import type { Metadata, Viewport } from 'next';
import { RouteProgressBar } from '../src/components/studio/RouteProgressBar';
import './globals.css';

const SITE_TITLE = 'MEOW/ACC — AI Model Tokenomics & Coding Intelligence';
const SITE_DESCRIPTION =
  'MEOW/ACC is the live AI coding model tokenomics exchange, CreditWatch surveillance desk, and zero-PII harness telemetry platform.';

export const metadata: Metadata = {
  metadataBase: new URL('https://meowacc.com'),
  applicationName: 'MEOW/ACC',
  title: { default: SITE_TITLE, template: '%s · MEOW/ACC' },
  description: SITE_DESCRIPTION,
  keywords: ['MEOW/ACC', 'MEOWACC', 'AI tokenomics', 'CreditWatch', 'coding harnesses', 'MCP telemetry', 'developer tools'],
  authors: [{ name: 'MEOW/ACC', url: 'https://meowacc.com' }],
  creator: 'MEOW/ACC',
  publisher: 'MEOW/ACC',
  icons: { icon: '/icon.svg' },
  robots: {
    index: true,
    follow: true,
    googleBot: {
      index: true,
      follow: true,
      'max-image-preview': 'large',
      'max-snippet': -1,
      'max-video-preview': -1,
    },
  },
  openGraph: {
    type: 'website',
    locale: 'en_US',
    siteName: 'MEOW/ACC',
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
    url: 'https://meowacc.com',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC — AI Model Tokenomics & Coding Intelligence',
      },
    ],
  },
  twitter: {
    card: 'summary_large_image',
    title: SITE_TITLE,
    description: SITE_DESCRIPTION,
    images: ['/og/home.png'],
  },
};

export const viewport: Viewport = {
  themeColor: '#fff0f7',
  width: 'device-width',
  initialScale: 1,
  viewportFit: 'cover',
};

const EARLY_BOOT_SCRIPT = `(function(){try{var p=location.pathname;if(p==='/'||/^\\/(rankings|providers|creditwatch|harnesses|categories|protocols|movers|new|screener|signals|heatmap|charts|meow10|converter|watchlist|compare|snapshots|widgets|methodology|models)/.test(p)){var h={Accept:'application/json'};window.__MEOWACC_BOOT__={market:fetch('/api/market/v1/snapshot',{headers:h}).then(function(r){return r.ok?r.json():null;}).catch(function(){return null;}),creditwatch:fetch('/api/creditwatch/v1/overview',{headers:h}).then(function(r){return r.ok?r.json():null;}).catch(function(){return null;})};}}catch(e){}})();`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <head>
        <link
          rel="preload"
          href="/api/market/v1/snapshot"
          as="fetch"
          crossOrigin="anonymous"
        />
        <script dangerouslySetInnerHTML={{ __html: EARLY_BOOT_SCRIPT }} />
      </head>
      <body>
        <RouteProgressBar />
        {children}
      </body>
    </html>
  );
}
