import type { Metadata, Viewport } from 'next';
import './globals.css';

export const metadata: Metadata = {
  title: { default: 'MEOW/ACC — the publishing studio of HEAV3NS', template: '%s · MEOW/ACC' },
  description: 'MEOW/ACC publishes what the HEAV3NS lab builds. Release 001: HEAV3NS-CODE, a native macOS workspace for LUMI.',
  icons: { icon: '/icon.svg' },
};

export const viewport: Viewport = { themeColor: '#fff0f7' };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
