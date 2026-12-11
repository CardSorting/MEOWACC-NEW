'use client';

import { useRef, useState } from 'react';
import { Icon } from '@/components/Icon';

export function Film() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [playing, setPlaying] = useState(false);
  const start = () => { setPlaying(true); requestAnimationFrame(() => videoRef.current?.play().catch(() => {})); };

  return (
    <section id="film" className="film" aria-labelledby="film-title">
      <div className="film__inner">
        <h2 id="film-title" className="film__title">The launch film <span>1:04 · sound on</span></h2>
        <div className="film__frame">
          <video ref={videoRef} src="/releases/heav3ns-code/launch-film.mp4" poster="/releases/heav3ns-code/film-poster.webp"
            controls={playing} preload="none" playsInline width={1600} height={900} onEnded={() => setPlaying(false)} />
          {!playing && (
            <button type="button" className="film__play" onClick={start} aria-label="Play the HEAV3NS-CODE launch film">
              <span className="film__play-pill"><span className="film__play-disc"><Icon name="play" size={22} /></span> Play the film</span>
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
