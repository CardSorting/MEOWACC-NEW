// [LAYER: UI]
'use client';

import { useRef, useState } from 'react';
import { Icon } from '@/components/Icon';
import {
  ARCH_LABEL,
  type Arch,
  GATEKEEPER_COMMAND,
  formatReleaseDate,
  releasePageUrl,
} from '@/releases/heav3ns-code/release';
import { useReleaseContext } from './ReleaseContext';
import { useInViewOnce } from './motion';

type Tab = 'download' | 'terminal' | 'verify';

function CopyLine({ label, text }: { label: string; text: string }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2200);
    } catch {
      /* clipboard blocked; text stays selectable */
    }
  };
  return (
    <div className="copyline">
      <code className="copyline__code" tabIndex={0} aria-label={label}>
        {text}
      </code>
      <button type="button" className="copyline__btn" onClick={copy} aria-label={`Copy ${label}`}>
        <Icon name={copied ? 'check' : 'copy'} size={16} /> {copied ? 'Copied' : 'Copy'}
      </button>
      <span className="visually-hidden" role="status">
        {copied ? `${label} copied` : ''}
      </span>
    </div>
  );
}

export function CloseAndInstall() {
  const { arch, setArch, release } = useReleaseContext();
  const [tab, setTab] = useState<Tab>('download');
  const closeRef = useRef<HTMLDivElement>(null);
  const live = useInViewOnce(closeRef, 0.5);
  const tabs: { id: Tab; label: string }[] = [
    { id: 'download', label: 'Download' },
    { id: 'terminal', label: 'Terminal' },
    { id: 'verify', label: 'Verify' },
  ];

  return (
    <section className="close" aria-labelledby="close-title">
      <div ref={closeRef} className={`close__lines ${live ? 'is-live' : ''}`}>
        <h2 id="close-title" className="close__title">
          <span className="close__a">Stop babysitting agents.</span>
          <span className="close__b">
            Start <span className="kin__pink">accelerating</span> them.
          </span>
        </h2>
      </div>

      <div id="install" className="install" aria-labelledby="install-title">
        <div className="install__head">
          <img
            src="/releases/meowacc/meowacc-logo.png"
            alt="MEOWACC app icon"
            width={76}
            height={76}
          />
          <div>
            <h2 id="install-title" className="install__title">
              Install MEOWACC
            </h2>
            <p className="install__sub">
              v{release.version} (build {release.build}) · released {formatReleaseDate(release.releasedAt)} · macOS{' '}
              {release.minSystemVersion} or later
              {release.isLive ? ' · live release data' : ''}
            </p>
          </div>
        </div>

        <div className="install__controls">
          <div className="seg" role="radiogroup" aria-label="Mac processor">
            {(['arm64', 'x86_64'] as Arch[]).map((a) => (
              <button
                key={a}
                type="button"
                role="radio"
                aria-checked={arch === a}
                className={`seg__btn ${arch === a ? 'is-on' : ''}`}
                onClick={() => setArch(a)}
              >
                {ARCH_LABEL[a]}
              </button>
            ))}
          </div>
          <div className="seg" role="tablist" aria-label="Install method">
            {tabs.map((t) => (
              <button
                key={t.id}
                type="button"
                role="tab"
                id={`tab-${t.id}`}
                aria-controls={`panel-${t.id}`}
                aria-selected={tab === t.id}
                className={`seg__btn ${tab === t.id ? 'is-on' : ''}`}
                onClick={() => setTab(t.id)}
              >
                {t.label}
              </button>
            ))}
          </div>
        </div>

        <div className="install__panel" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
          {tab === 'download' && (
            <>
              <div className="install__big">
                <a className="btn btn--meow btn--xl" href={release.dmg.url}>
                  <Icon name="download" size={20} /> Download DMG{release.dmg.size ? ` · ${release.dmg.size}` : ''}
                </a>
                <a className="btn btn--cyan-ghost btn--xl" href={release.zip.url}>
                  <Icon name="archive" size={18} /> ZIP{release.zip.size ? ` · ${release.zip.size}` : ''}
                </a>
              </div>
              <ol className="install__how">
                <li>Open the DMG and drag the app into Applications.</li>
                <li>Launch it. Gatekeeper stays on: every build is Developer ID signed and notarized.</li>
                <li>Open a project folder, pick any of 65+ providers, and tell MEOWACC what to accelerate.</li>
              </ol>
              {arch === 'x86_64' && !release.isLive && (
                <p className="install__note">
                  Intel downloads resolve to the current verified Intel build. Confirm its SHA-256 digest on the release page.
                </p>
              )}
            </>
          )}
          {tab === 'terminal' && (
            <>
              <p className="install__p">
                The verified installer checks your architecture, SHA-256 checksums, app identity, Developer Team, and Gatekeeper before installing, and keeps your previous copy safe.
              </p>
              <CopyLine label="Install command" text={release.installCommand} />
            </>
          )}
          {tab === 'verify' && (
            <>
              <p className="install__p">
                Verify the DMG you downloaded against its published SHA-256 digest, then confirm Gatekeeper accepts the installed bundle.
              </p>
              {release.verifyCommand ? (
                <CopyLine label="Checksum command" text={release.verifyCommand} />
              ) : (
                <p className="install__note">
                  The Intel checksum is listed on the{' '}
                  <a href={releasePageUrl(release.tag)} rel="noopener">
                    {release.tag} release page
                  </a>
                  .
                </p>
              )}
              {release.dmg.sha256 && (
                <p className="install__sha">
                  <span>SHA-256</span>
                  <code>{release.dmg.sha256}</code>
                </p>
              )}
              <CopyLine label="Gatekeeper check" text={GATEKEEPER_COMMAND} />
            </>
          )}
        </div>

        <div className="install__links">
          <a href="/pricing">
            Native Mac ($8/mo annual) · Free Classic in VS Code ($0) <Icon name="arrow-up-right" size={14} />
          </a>
          <a href={releasePageUrl(release.tag)} rel="noopener">
            Release notes &amp; all assets <Icon name="arrow-up-right" size={14} />
          </a>
          <span>
            <Icon name="shield" size={16} /> Signed · Notarized · Stapled · 0% BYOK Markup
          </span>
        </div>
      </div>
    </section>
  );
}
