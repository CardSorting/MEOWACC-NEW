// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icon';

interface Chapter {
  id: string;
  time: number;
  stamp: string;
  title: string;
  sub: string;
  thumb: string;
}

const CHAPTERS: Chapter[] = [
  {
    id: 'spark',
    time: 4.5,
    stamp: '0:05',
    title: 'Neko Spark OP',
    sub: 'Cold open into the midnight studio',
    thumb: '/releases/meowacc/anime/scene-01-spark.webp',
  },
  {
    id: 'overdrive',
    time: 9.5,
    stamp: '0:10',
    title: 'Chibi Overdrive',
    sub: 'Hyper-typing acceleration spectacle',
    thumb: '/releases/meowacc/anime/scene-02-overdrive.webp',
  },
  {
    id: 'session',
    time: 19.5,
    stamp: '0:20',
    title: 'Live Session Demo',
    sub: 'Real prompt, diff stream & telemetry',
    thumb: '/releases/meowacc/04-working.webp',
  },
  {
    id: 'guardian',
    time: 30.5,
    stamp: '0:31',
    title: 'Guardian Approval',
    sub: 'Paw shield cut-in & Allow Once',
    thumb: '/releases/meowacc/anime/scene-04-guardian.webp',
  },
  {
    id: 'swarm',
    time: 40.5,
    stamp: '0:41',
    title: 'Pod Swarm Finale',
    sub: '6 parallel workspaces & key visual',
    thumb: '/releases/meowacc/anime/scene-05-swarm.webp',
  },
];

export function Film() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [playing, setPlaying] = useState(false);
  const [activeChap, setActiveChap] = useState<string>('spark');

  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    const onTime = () => {
      const t = v.currentTime;
      let cur = CHAPTERS[0].id;
      for (const ch of CHAPTERS) {
        if (t >= ch.time - 0.3) cur = ch.id;
      }
      setActiveChap(cur);
    };
    v.addEventListener('timeupdate', onTime);
    return () => v.removeEventListener('timeupdate', onTime);
  }, []);

  const start = (atTime?: number) => {
    setPlaying(true);
    requestAnimationFrame(() => {
      const v = videoRef.current;
      if (!v) return;
      if (typeof atTime === 'number') {
        v.currentTime = atTime;
      }
      v.play().catch(() => {});
    });
  };

  return (
    <section id="film" className="film" aria-labelledby="film-title">
      <div className="film__inner">
        <div className="film__head">
          <div>
            <h2 id="film-title" className="film__title">
              The Anime <span className="kin__pink">Launch Film</span>
            </h2>
            <p className="film__title-sub">
              Our nekomimi chibi pilot coding at full acceleration, cutting straight into a true-to-life simulated MEOWACC session.
            </p>
          </div>
          <span className="film__meta-pill">0:54 · 1600×900 · SOUND ON</span>
        </div>

        <div className="film__frame">
          <video
            ref={videoRef}
            src="/releases/meowacc/launch-film.mp4"
            poster="/releases/meowacc/film-poster.webp"
            controls={playing}
            preload="metadata"
            playsInline
            width={1600}
            height={900}
            onPlay={() => setPlaying(true)}
            onEnded={() => setPlaying(false)}
          />
          {!playing && (
            <button
              type="button"
              className="film__play"
              onClick={() => start(0)}
              aria-label="Play the MEOWACC anime launch film"
            >
              <span className="film__play-pill">
                <span className="film__play-disc">
                  <Icon name="play" size={22} />
                </span>
                Play Anime Launch Film
              </span>
              <span className="film__play-note">Chibi OP + Live Session Demo</span>
            </button>
          )}
        </div>

        <div className="film__chapters" role="group" aria-label="Launch film chapters">
          {CHAPTERS.map((ch) => (
            <button
              key={ch.id}
              type="button"
              className={`chap ${activeChap === ch.id && playing ? 'is-on' : ''}`}
              onClick={() => {
                setActiveChap(ch.id);
                start(ch.time);
              }}
            >
              <span className="chap__thumb">
                <img src={ch.thumb} alt="" width={320} height={180} loading="lazy" />
                <span className="chap__time">{ch.stamp}</span>
              </span>
              <span className="chap__body">
                <span className="chap__title">{ch.title}</span>
                <span className="chap__sub">{ch.sub}</span>
              </span>
            </button>
          ))}
        </div>
      </div>
    </section>
  );
}
