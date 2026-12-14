// [LAYER: UI]
'use client';

import { useState } from 'react';
import { Icon } from '@/components/Icon';

// Illustrative project history for the interactive demo.
const POINTS = [
  { label: 'Initial scaffold', time: '2:04 PM', files: 12 },
  { label: 'Add sparkline row', time: '2:31 PM', files: 4 },
  { label: 'Refactor store', time: '3:12 PM', files: 3 },
  { label: 'Zero-PII badge', time: '4:40 PM', files: 6 },
  { label: 'Guardian policy', time: '5:05 PM', files: 2 },
  { label: 'Pod swarm view', time: '5:52 PM', files: 5 },
  { label: 'Verify & ship', time: '6:14 PM', files: 3 },
];
const LATEST = POINTS.length - 1;

export function Checkpoints() {
  const [value, setValue] = useState(LATEST);
  const [restored, setRestored] = useState<number | null>(null);
  const target = POINTS[value];
  const rewinding = value < LATEST && restored !== value;
  const changed = POINTS.slice(value + 1).reduce((n, p) => n + p.files, 0);

  return (
    <section className="cp" aria-labelledby="cp-title">
      <div className="cp__inner">
        <div className="cp__copy">
          <h2 id="cp-title" className="kin">
            Every instruction.<br />
            <span className="kin__pink">Checkpointed.</span>
          </h2>
          <p className="cp__lede">
            MEOWACC takes an atomic CAS Git checkpoint before and after every turn. Scrub back through time, preview exactly what would change, and restore in one click — a safety copy is saved first so you can accelerate with zero fear.
          </p>
        </div>

        <div className="cp__rig">
          <div className="cp__track" style={{ ['--fill' as string]: `${(value / LATEST) * 100}%` }}>
            <ol className="cp__points">
              {POINTS.map((pt, i) => (
                <li
                  key={pt.label}
                  className={`cp__pt ${i <= value ? 'is-kept' : 'is-after'} ${i % 2 ? 'is-low' : ''} ${i === value ? 'is-current' : ''}`}
                  style={{ left: `${(i / LATEST) * 100}%` }}
                >
                  <span className="cp__dot" />
                  <span className="cp__label">
                    <b>{pt.label}</b>
                    <small>{pt.time} · {pt.files} files</small>
                  </span>
                </li>
              ))}
            </ol>
            <input
              className="cp__range"
              type="range"
              min={0}
              max={LATEST}
              step={1}
              value={value}
              onChange={(e) => {
                setValue(Number(e.target.value));
                setRestored(null);
              }}
              aria-label="Checkpoint"
              aria-valuetext={`After ${target.label}, ${target.time}`}
            />
          </div>
          <p className="cp__note">Illustrative history. Drag the handle, or focus it and use arrow keys.</p>
          <p className={`cp__done ${restored !== null && restored === value && value < LATEST ? 'is-on' : ''}`} role="status">
            {restored !== null && restored === value && value < LATEST ? (
              <span className="cp__done-inner">
                <Icon name="check" size={16} /> Restored to “{target.label}”. Safety copy saved; later work stays recoverable.
              </span>
            ) : null}
          </p>

          <div className={`cp__sheet ${rewinding ? 'is-on' : ''}`} aria-hidden={!rewinding}>
            <img
              className="cp__sheet-avatar"
              src="/releases/meowacc/meowacc-guardian.png"
              alt=""
              width={64}
              height={64}
            />
            <div className="cp__sheet-content">
              <p className="cp__sheet-title">Restore “After · {target.label}”?</p>
              <p className="cp__sheet-body">
                {changed} files will revert. MEOWACC saves a safety snapshot of your current workspace before rewinding.
              </p>
              <div className="cp__sheet-actions">
                <button
                  type="button"
                  className="btn btn--cyan-ghost btn--sm"
                  tabIndex={rewinding ? 0 : -1}
                  onClick={() => setValue(LATEST)}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn btn--meow btn--sm"
                  tabIndex={rewinding ? 0 : -1}
                  onClick={() => setRestored(value)}
                >
                  <Icon name="rewind" size={16} /> Restore
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
