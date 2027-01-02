// [LAYER: UI]
'use client';

import Link from 'next/link';
import { Icon } from '../Icon';

export function ArenaDemoShowcase({
  variant = 'overview',
}: {
  variant?: 'overview' | 'leaderboard';
}) {
  return (
    <section
      className={variant === 'overview' ? 'arena-section' : 'arena-section arena-section--alt'}
      aria-labelledby="arena-demo-title"
    >
      <div className="arena-container">
        <div className="arena-section__head">
          <div>
            <h2 id="arena-demo-title" className="arena-h2">
              Watch our empirical benchmark proof in 45 seconds
            </h2>
            <p className="arena-sub">
              Same model weights (<span className="arena-mono">DeepSeek-V4.1-Flash-1214</span>), same Blackwell hardware, independent wire-level metering. Watch how harness engineering alone swings pass rate, KV reuse, cost, and latency.
            </p>
          </div>
          <a
            href="/api/arena/v1/media/launch-demo.mp4"
            download="MEOWACC_HyperFlare_Capability_Launch_v1.0.0.mp4"
            className="arena-btn arena-btn--ghost arena-btn--sm"
          >
            <Icon name="download" size={14} />
            <span>Download 1080p MP4 (28 MB)</span>
          </a>
        </div>

        <div className="arena-video-layout">
          <div className="arena-video-frame">
            <video
              controls
              playsInline
              preload="metadata"
              poster="/arena/demo-launch-poster.webp"
              aria-label="MEOWACC and HyperFlare 45-second empirical benchmark launch demo"
            >
              <source src="/api/arena/v1/media/launch-demo.mp4" type="video/mp4" />
            </video>
            <div className="arena-video-meta">
              <span>
                <strong>MEOWACC × HyperFlare Capability Launch</strong> · 45s · 1080p H.264
              </span>
              <span className="arena-mono">Streamed via Cloudflare R2 (HTTP 206 Range)</span>
            </div>
          </div>

          <aside className="arena-provenance-card" aria-label="Empirical provenance separation">
            <h3>Empirical Provenance &amp; Scope</h3>
            <p style={{ fontSize: 14, color: 'var(--arena-muted)', lineHeight: 1.56 }}>
              We separate every benchmark generation explicitly so earlier launch numbers and frozen Season 0 records are never conflated.
            </p>

            <div className="arena-provenance-block">
              <span className="arena-provenance-block__title">IN THIS 45s DEMO REEL (v1 → v4 · 144 TRIALS)</span>
              <p>
                Controlled 4-run trajectory (<span className="arena-mono">4 × 36</span> live trials, <span className="arena-mono">0</span> infra errors): <span className="arena-mono">72.2%</span> vs. <span className="arena-mono">61.1%</span> macro (<span className="arena-mono">+11.1 pp</span>), <span className="arena-mono">88.9%</span> multi-file SWE (<span className="arena-mono">pass^3 100%</span>), <span className="arena-mono">90.4%</span> GPU prefix reuse (<span className="arena-mono">-73.8%</span> prefill compute), <span className="arena-mono">547 tok/s</span> C=1 &amp; <span className="arena-mono">2,147 tok/s</span> at 32 concurrent users.
              </p>
            </div>

            <div className="arena-provenance-block">
              <span className="arena-provenance-block__title">FROZEN SEASON 0 BASELINE (v6 · 120 OS-SANDBOXED TRIALS)</span>
              <p>
                Hardened <span className="arena-mono">ap-Iga4GiamcuspuVQEUUJY6H</span> run (<span className="arena-mono">44/44</span> kernel proofs): <span className="arena-mono">93.3%</span> vs. <span className="arena-mono">91.7%</span> hidden accuracy (honest statistical tie <span className="arena-mono">=1, p=0.638</span>), statistically significant <span className="arena-mono">-20.2%</span> cost/trial (<span className="arena-mono">p=0.032</span>) &amp; <span className="arena-mono">-22.5%</span> latency (<span className="arena-mono">p=0.010</span>), <span className="arena-mono">95.01%</span> GPU KV reuse, and <span className="arena-mono">0.215s</span> Rust overhead.
              </p>
            </div>

            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10, paddingTop: 4 }}>
              <Link href="/arena/shuttles?tier=xray" className="arena-btn arena-btn--gold arena-btn--sm">
                <span>Run This Suite on Your Agent — $99</span>
                <Icon name="arrow-right" size={14} />
              </Link>
              {variant === 'overview' ? (
                <Link href="/arena/leaderboard" className="arena-btn arena-btn--ghost arena-btn--sm">
                  <span>Inspect Raw Season 0 Receipts</span>
                </Link>
              ) : (
                <Link href="/arena/cli" className="arena-btn arena-btn--ghost arena-btn--sm">
                  <span>Start Free $0 Local Check</span>
                </Link>
              )}
            </div>
          </aside>
        </div>
      </div>
    </section>
  );
}
