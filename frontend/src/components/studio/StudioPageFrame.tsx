// [LAYER: UI]
import { Suspense, type ReactNode } from 'react';
import type { Metadata } from 'next';
import { StudioHeader, type StudioHeaderCurrent } from './StudioHeader';
import { StudioFooter } from './StudioFooter';
import { AnalyticsAuthGate } from '../rankings/AnalyticsAuthGate';
import type { RankingsRouteKey } from '../../rankings/curatedTypes';

interface StudioPageFrameProps {
  current?: StudioHeaderCurrent;
  tone?: 'blush' | 'pink';
  preset?: 'account' | 'auth' | 'connect' | 'onboarding';
  shellClassName?: string;
  mainClassName?: string;
  flexMain?: boolean;
  analyticsSection?: RankingsRouteKey;
  children: ReactNode;
}

const PRESET_MAP: Record<
  NonNullable<StudioPageFrameProps['preset']>,
  { current: StudioHeaderCurrent; shellClassName: string; mainClassName?: string; flexMain?: boolean }
> = {
  account: { current: 'account', shellClassName: 'acct-shell', flexMain: true },
  auth: { current: 'auth', shellClassName: 'auth-shell', mainClassName: 'auth-main' },
  connect: { current: 'connect', shellClassName: 'acct-shell', flexMain: true },
  onboarding: { current: 'account', shellClassName: 'onb-shell', flexMain: true },
};

export function StudioPageFrame({
  current,
  tone = 'blush',
  preset,
  shellClassName,
  mainClassName,
  flexMain = false,
  analyticsSection,
  children,
}: StudioPageFrameProps) {
  const cfg = preset ? PRESET_MAP[preset] : undefined;
  const resolvedCurrent = current ?? cfg?.current;
  const resolvedShell = shellClassName ?? cfg?.shellClassName;
  const resolvedMain = mainClassName ?? cfg?.mainClassName;
  const resolvedFlex = flexMain || Boolean(cfg?.flexMain);

  const gated = analyticsSection ? (
    <AnalyticsAuthGate section={analyticsSection}>{children}</AnalyticsAuthGate>
  ) : (
    children
  );
  const body =
    resolvedMain || resolvedFlex ? (
      <main id="main" className={resolvedMain} style={resolvedFlex ? { flex: 1 } : undefined}>
        {gated}
      </main>
    ) : (
      gated
    );
  const content = (
    <>
      <StudioHeader tone={tone} current={resolvedCurrent} />
      {body}
      <StudioFooter />
    </>
  );
  return resolvedShell ? <div className={resolvedShell}>{content}</div> : content;
}

export function AnalyticsPageFrame({
  section,
  children,
}: {
  section: RankingsRouteKey;
  children: ReactNode;
}) {
  return (
    <StudioPageFrame current="analytics" analyticsSection={section}>
      {children}
    </StudioPageFrame>
  );
}

export function ChessSuspenseFrame({ children }: { children: ReactNode }) {
  return <Suspense fallback={<div className="cw-realm" />}>{children}</Suspense>;
}

export function buildCatalogIdParams(items: ReadonlyArray<{ id: string }>): Array<{ id: string }> {
  return items.map((item) => ({ id: item.id }));
}

export async function buildCatalogEntityMetadata<T extends { id: string }>(
  params: Promise<{ id: string }>,
  resolveGuide: (id: string) => T,
  formatMeta: (guide: T) => Metadata,
): Promise<Metadata> {
  const { id } = await params;
  return formatMeta(resolveGuide(id));
}
