import type { Metadata, Viewport } from 'next';
import { RouteProgressBar } from '@/components/studio/RouteProgressBar';
import './globals.css';

const SITE_TITLE = 'MEOW/ACC — the publishing studio of HEAV3NS';
const SITE_DESCRIPTION =
  'MEOW/ACC publishes what the HEAV3NS lab builds. Release 001: HEAV3NS-CODE, a native macOS workspace for LUMI.';

export const metadata: Metadata = {
  metadataBase: new URL('https://meowacc.com'),
  applicationName: 'MEOW/ACC',
  title: { default: SITE_TITLE, template: '%s · MEOW/ACC' },
  description: SITE_DESCRIPTION,
  keywords: ['MEOW/ACC', 'HEAV3NS', 'HEAV3NS-CODE', 'LUMI', 'macOS', 'AI workspace', 'developer tools'],
  authors: [{ name: 'MEOW/ACC', url: 'https://meowacc.com' }, { name: 'HEAV3NS', url: 'https://heav3ns.com' }],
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
        alt: 'MEOW/ACC — MA-001 HEAV3NS-CODE preview',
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

export const viewport: Viewport = { themeColor: '#fff0f7' };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>
        <RouteProgressBar />
        {children}
      </body>
    </html>
  );
}
