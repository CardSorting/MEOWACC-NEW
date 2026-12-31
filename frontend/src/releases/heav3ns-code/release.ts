// [LAYER: UI]
/**
 * HEAV3NS-CODE release facts.
 * Fallback values mirror https://releases.heav3ns.com/latest.json (v16.4.9, build 1649).
 * Download policy mirrors HEAV3NS/docs/heav3ns-code-distribution-strategy.md.
 */

export type Arch = 'arm64' | 'x86_64';

interface ReleaseAsset {
  filename: string;
  url: string;
  sha256: string | null;
  size: string | null;
}

export interface ReleaseInfo {
  version: string;
  tag: string;
  build: number;
  releasedAt: string;
  minSystemVersion: string;
  arch: Arch;
  dmg: ReleaseAsset;
  zip: ReleaseAsset;
  installCommand: string;
  verifyCommand: string | null;
  isLive: boolean;
}

const RELEASES_REPO = 'https://github.com/CardSorting/HEAV3NS-CODE-Releases';
const RELEASES_CDN = 'https://releases.heav3ns.com';
export const LIVE_MANIFEST_URL = '/api/releases/heav3ns-code/latest.json';
const UPSTREAM_MANIFEST_URL = `${RELEASES_CDN}/latest.json`;
export const GATEKEEPER_COMMAND = 'spctl --assess --type execute --verbose=2 /Applications/HEAV3NS-CODE.app';

export const ARCH_LABEL: Record<Arch, string> = {
  arm64: 'Apple Silicon',
  x86_64: 'Intel',
};

const cdnUrl = (filename: string) => `${RELEASES_CDN}/${filename}`;
const githubAssetUrl = (tag: string, filename: string) => `${RELEASES_REPO}/releases/download/${tag}/${filename}`;

export const releasePageUrl = (tag: string) => `${RELEASES_REPO}/releases/tag/${tag}`;

const verifyFor = (sha: string, filename: string) =>
  `printf '%s  %s\\n' '${sha}' "$HOME/Downloads/${filename}" | shasum -a 256 --check`;

const installFor = (tag: string) =>
  `curl --proto '=https' --proto-redir '=https' -fsSL https://heav3ns.com/install.sh | bash -s -- ${tag}`;

/** Verified fallback: Apple Silicon assets of v16.4.9. */
const FALLBACK = {
  version: '16.4.9',
  tag: 'v16.4.9',
  build: 1649,
  releasedAt: '2026-12-11T18:17:26Z',
  minSystemVersion: '14.0',
  arm64: {
    dmg: { filename: 'HEAV3NS-CODE-v16.4.9-macOS-arm64.dmg', sha256: '725d8629d01bc3f51b66148996e26a95244aa5133342e2f25afef33d271a2c18', size: '74 MB' },
    zip: { filename: 'HEAV3NS-CODE-v16.4.9-macOS-arm64.zip', sha256: '7afc21fa86f49678791f7859333d77418db0ac03cdafb3cd97b71e75ac07cc2b', size: '59 MB' },
  },
} as const;

/**
 * Release for an architecture from the verified fallback.
 * Intel has no pinned fallback asset here, so it uses the canonical alias that
 * the HEAV3NS Worker resolves to the current verified Intel release.
 */
export function fallbackRelease(arch: Arch): ReleaseInfo {
  const { tag } = FALLBACK;
  if (arch === 'arm64') {
    const a = FALLBACK.arm64;
    return {
      version: FALLBACK.version, tag, build: FALLBACK.build, releasedAt: FALLBACK.releasedAt,
      minSystemVersion: FALLBACK.minSystemVersion, arch,
      dmg: { ...a.dmg, url: cdnUrl(a.dmg.filename) },
      zip: { ...a.zip, url: cdnUrl(a.zip.filename) },
      installCommand: installFor(tag),
      verifyCommand: verifyFor(a.dmg.sha256, a.dmg.filename),
      isLive: false,
    };
  }
  return {
    version: FALLBACK.version, tag, build: FALLBACK.build, releasedAt: FALLBACK.releasedAt,
    minSystemVersion: FALLBACK.minSystemVersion, arch,
    dmg: { filename: 'HEAV3NS-CODE-macOS-x86_64.dmg', url: 'https://heav3ns.com/download/dmg?arch=x86_64', sha256: null, size: null },
    zip: { filename: 'HEAV3NS-CODE-macOS-x86_64.zip', url: 'https://heav3ns.com/download/zip?arch=x86_64', sha256: null, size: null },
    installCommand: installFor(tag),
    verifyCommand: null,
    isLive: false,
  };
}

const SHA = /^[a-f0-9]{64}$/;
const TAG = /^v\d+\.\d+\.\d+$/;
const TRUSTED_ASSET_PREFIXES = [`${RELEASES_CDN}/`, `${RELEASES_REPO}/releases/download/`];

function readAsset(raw: unknown, tag: string): ReleaseAsset | null {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const filename = typeof r.filename === 'string' ? r.filename : null;
  const sha256 = typeof r.sha256 === 'string' && SHA.test(r.sha256) ? r.sha256 : null;
  if (!filename || !sha256) return null;
  const candidateUrl = typeof r.url === 'string' ? r.url : githubAssetUrl(tag, filename);
  const trusted = TRUSTED_ASSET_PREFIXES.some((prefix) => candidateUrl.startsWith(prefix)) && candidateUrl.endsWith(`/${filename}`);
  if (!trusted) return null;
  const size = typeof r.sizeFormatted === 'string' ? `${r.sizeFormatted.replace(/B$/, '')}B` : null;
  return { filename, url: candidateUrl, sha256, size };
}

/** Parse the public live manifest; returns null unless it validates. */
export function parseLiveManifest(data: unknown, arch: Arch): ReleaseInfo | null {
  if (!data || typeof data !== 'object') return null;
  const d = data as Record<string, unknown>;
  const tag = typeof d.versionTag === 'string' && TAG.test(d.versionTag) ? d.versionTag : null;
  if (!tag) return null;
  const archs = (d.architectures ?? {}) as Record<string, Record<string, unknown> | undefined>;
  const source = archs[arch] ?? (arch === 'arm64' ? { dmg: d.dmg, zip: d.zip } : undefined);
  const build = typeof d.buildNumber === 'number' ? d.buildNumber : FALLBACK.build;
  const releasedAt = typeof d.releasedAt === 'string' ? d.releasedAt : FALLBACK.releasedAt;
  const minSystemVersion = typeof d.minSystemVersion === 'string' ? d.minSystemVersion : FALLBACK.minSystemVersion;

  if (!source) {
    if (arch !== 'x86_64') return null;
    return {
      version: tag.slice(1),
      tag,
      build,
      releasedAt,
      minSystemVersion,
      arch,
      dmg: { filename: 'HEAV3NS-CODE-macOS-x86_64.dmg', url: 'https://heav3ns.com/download/dmg?arch=x86_64', sha256: null, size: null },
      zip: { filename: 'HEAV3NS-CODE-macOS-x86_64.zip', url: 'https://heav3ns.com/download/zip?arch=x86_64', sha256: null, size: null },
      installCommand: installFor(tag),
      verifyCommand: null,
      isLive: true,
    };
  }

  const dmg = readAsset(source.dmg, tag);
  const zip = readAsset(source.zip, tag);
  if (!dmg || !zip) return null;
  return {
    version: tag.slice(1),
    tag,
    build,
    releasedAt,
    minSystemVersion,
    arch,
    dmg,
    zip,
    installCommand: installFor(tag),
    verifyCommand: verifyFor(dmg.sha256 as string, dmg.filename),
    isLive: true,
  };
}

export function formatReleaseDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime())
    ? iso
    : d.toLocaleDateString('en-US', { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' });
}
