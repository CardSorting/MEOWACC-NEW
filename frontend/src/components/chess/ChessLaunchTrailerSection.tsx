// [LAYER: UI]
'use client';

import { useRef, useState } from 'react';
import { AstralStarIcon } from './ChessEmblems';

const PV_CHAPTERS: ReadonlyArray<{ label: string; timeSec: number; timeLabel: string }> = [
  { label: 'I. Plain IDE', timeSec: 0, timeLabel: '0:00' },
  { label: 'II. The [F] Rift', timeSec: 4.8, timeLabel: '0:05' },
  { label: 'III. Kuroha', timeSec: 10.2, timeLabel: '0:10' },
  { label: 'IV. Checkmate', timeSec: 15.5, timeLabel: '0:15' },
  { label: 'V. Order of Six', timeSec: 21.4, timeLabel: '0:21' },
  { label: 'VI. Ascension', timeSec: 27.0, timeLabel: '0:27' },
];

export function ChessLaunchTrailerSection() {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const [hasStarted, setHasStarted] = useState(false);

  const playFrom = (seconds: number) => {
    setHasStarted(true);
    const el = videoRef.current;
    if (!el) return;
    el.currentTime = seconds;
    void el.play().catch(() => undefined);
  };

  return (
    <section id="launch-pv" className="cw-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Official Anime Launch PV — FIDE × IDE</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Watch the 32-second Nocturne Parlor anime trailer in 1080p with original 124 BPM
              nocturnal synth-orchestral score and chess sound design.
            </p>
          </div>
          <a
            href="/chess/fide-ide-launch-pv.mp4"
            download="MEOWACC-FIDE-x-IDE-Anime-PV.mp4"
            className="cw-btn-mini"
          >
            Download 1080p MP4 ↓
          </a>
        </div>

        <div className="cw-pv-frame cw-astral-panel cw-astral-panel--gold">
          <div className="cw-pv-viewport">
            <video
              ref={videoRef}
              src="/chess/fide-ide-launch-pv.mp4"
              poster="/chess/scenes/anime-pv-poster.webp"
              controls={hasStarted}
              playsInline
              preload="none"
              onPlay={() => setHasStarted(true)}
              className="cw-pv-video"
            >
              Your browser does not support embedded MP4 playback.
            </video>

            {!hasStarted && (
              <button
                type="button"
                onClick={() => playFrom(0)}
                className="cw-pv-play-overlay"
                aria-label="Play FIDE x IDE Official Anime Launch PV (0:32)"
              >
                <span className="cw-pv-play-btn">
                  <svg width="26" height="26" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M8 5.14v14l11-7-11-7z" />
                  </svg>
                </span>
                <span className="cw-pv-play-label cw-mono">
                  <AstralStarIcon size={11} color="#e8c987" />
                  <span>PLAY ANIME LAUNCH PV · 0:32 · 1080P STEREO</span>
                </span>
              </button>
            )}
          </div>

          <div className="cw-pv-chapters" role="group" aria-label="Jump to trailer chapter">
            {PV_CHAPTERS.map((ch) => (
              <button
                key={ch.label}
                type="button"
                onClick={() => playFrom(ch.timeSec)}
                className="cw-btn-mini"
              >
                <span className="cw-mono" style={{ color: '#e8c987' }}>{ch.timeLabel}</span>
                <span>{ch.label}</span>
              </button>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
