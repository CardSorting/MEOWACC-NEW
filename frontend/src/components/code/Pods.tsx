// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import { useInViewOnce } from './motion';

type State = 'running' | 'review' | 'ready' | 'stopped';
interface Pod {
  name: string;
  state: State;
  task: string;
  activity: string;
  start: number;
  flipAt?: number;
  flipActivity?: string;
}

// Illustrative fleet with simulated timers and live interactive Allow Once approval.
const PODS: Pod[] = [
  { name: 'meowacc-studio', state: 'running', task: 'Stream tokenomics sparkline badge', activity: 'Edited SparklineRow.tsx +42 −6', start: 47 },
  { name: 'aurora-web', state: 'review', task: 'Migrate auth to passkeys', activity: 'Wants to run: npm run db:migrate', start: 212 },
  { name: 'ledger-api', state: 'ready', task: 'Add idempotency keys to /charges', activity: 'All 88 Rust tests passed', start: 188 },
  { name: 'pocket-cli', state: 'running', task: 'Port config parser to TOML', activity: 'Reading src/config/*.rs', start: 95, flipAt: 6, flipActivity: 'Parser ported · 41 tests passed' },
  { name: 'atlas-docs', state: 'running', task: 'Sync CODE_TO_DOC_MAP & guides', activity: 'Drafted 4 of 6 sections', start: 301 },
  { name: 'orbit-ios', state: 'stopped', task: 'Fix share sheet crash on iPad', activity: 'Stopped safely · edits retained', start: 161 },
];

const LABEL: Record<State, string> = {
  running: 'Running',
  review: 'Paused for review',
  ready: 'Response ready',
  stopped: 'Stopped',
};
const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

export function Pods() {
  const ref = useRef<HTMLElement>(null);
  const live = useInViewOnce(ref, 0.25);
  const [tick, setTick] = useState(0);
  const [approvedPods, setApprovedPods] = useState<Record<string, boolean>>({});

  useEffect(() => {
    if (!live) return;
    const id = setInterval(() => setTick((t) => t + 1), 1000);
    return () => clearInterval(id);
  }, [live]);

  return (
    <section ref={ref} className="pods" aria-labelledby="pods-title">
      <div className="pods__inner">
        <h2 id="pods-title" className="kin kin--center">
          One cockpit. <span className="kin__accent">Every project.</span>
        </h2>
        <p className="pods__lede">
          MEOWACC Pods is your synthetic swarm command station across every repository you have open: live run timers, streaming diffs, and Guardian approvals you can answer inline.
        </p>
        <ul className={`pods__grid ${live ? 'is-live' : ''}`}>
          {PODS.map((pod, i) => {
            const manuallyApproved = Boolean(approvedPods[pod.name]);
            const flipped = manuallyApproved || (pod.flipAt !== undefined && tick >= pod.flipAt);
            const state: State = flipped ? 'ready' : pod.state;
            const secs =
              state === 'running'
                ? pod.start + tick
                : pod.flipAt !== undefined
                  ? pod.start + pod.flipAt
                  : pod.start;
            const time =
              state === 'running'
                ? `Running · ${mmss(secs)}`
                : state === 'review'
                  ? `Waiting · ${mmss(pod.start + tick)}`
                  : state === 'ready'
                    ? `Finished in ${Math.floor(secs / 60)}m ${secs % 60}s`
                    : 'Stopped 2:41 PM';
            const activity = manuallyApproved
              ? 'Approved · migration ran cleanly (0 errors)'
              : flipped && pod.flipActivity
                ? pod.flipActivity
                : pod.activity;

            return (
              <li
                key={pod.name}
                className={`pod pod--${state} ${flipped ? 'pod--flipped' : ''}`}
                style={{ ['--i' as string]: i }}
              >
                <div className="pod__top">
                  <h3 className="pod__name">{pod.name}</h3>
                  <span className="pod__pill">
                    <span className="pod__dot" />
                    {LABEL[state]}
                  </span>
                </div>
                <p className="pod__k">Instruction</p>
                <p className="pod__task">{pod.task}</p>
                <p className="pod__k">Latest activity</p>
                <p className="pod__act">{activity}</p>
                <div className="pod__foot">
                  <span className="pod__time">{time}</span>
                  {state === 'review' ? (
                    <span className="pod__btns">
                      <button
                        type="button"
                        className="pod__btn pod__btn--pri"
                        onClick={() => setApprovedPods((prev) => ({ ...prev, [pod.name]: true }))}
                      >
                        Allow Once
                      </button>
                    </span>
                  ) : state === 'stopped' ? (
                    <span className="pod__btn">Continue work</span>
                  ) : state === 'running' ? (
                    <span className="pod__btn">Inspect</span>
                  ) : (
                    <span className="pod__btn">Open</span>
                  )}
                </div>
                {state === 'running' && <span className="pod__bar" aria-hidden="true" />}
              </li>
            );
          })}
        </ul>
        <p className="pods__note">Illustrative fleet with simulated timers — try clicking Allow Once on aurora-web.</p>
      </div>
    </section>
  );
}
