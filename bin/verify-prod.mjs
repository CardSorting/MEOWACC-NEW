#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Automated strict post-deploy production smoke verification for MEOW/ACC (`meowacc.com`).

const BASE = (process.env.MEOWACC_BASE_URL || 'https://meowacc.com').replace(/\/+$/, '');

async function assertOk(path, opts = {}) {
  const url = `${BASE}${path}`;
  const res = await fetch(url, { redirect: 'follow', ...opts });
  if (opts.expectStatus && res.status !== opts.expectStatus) {
    throw new Error(`${path}: expected HTTP ${opts.expectStatus}, got ${res.status}`);
  }
  if (!opts.expectStatus && !res.ok) {
    throw new Error(`${path}: HTTP ${res.status}`);
  }
  return res;
}

async function main() {
  console.log(`Verifying live MEOW/ACC deployment at ${BASE}…`);

  // 1. Edge & DB health
  const health = await (await assertOk('/healthz')).json();
  const ready = await (await assertOk('/readyz')).json();
  if (health.status !== 'ok' || ready.status !== 'ok') {
    throw new Error(`Health check failed: healthz=${JSON.stringify(health)} readyz=${JSON.stringify(ready)}`);
  }
  console.log('✓ /healthz & /readyz OK (D1 connected)');

  // 2. Public HTML surfaces
  for (const p of [
    '/',
    '/providers',
    '/harnesses',
    '/arena',
    '/arena/shuttles',
    '/arena/leaderboard',
    '/arena/cli',
    '/arena/methodology',
    '/connect',
    '/harnesses/trends',
    '/harnesses/trends/frontier',
    '/harnesses/trends/plumbing',
    '/harnesses/trends/throughput',
    '/harnesses/trends/latency',
    '/harnesses/trends/cache',
    '/harnesses/trends/volume',
    '/harnesses/trends/ecosystem',
    '/harnesses/meowacc',
    '/harnesses/claude-code',
    '/account/insights',
    '/providers/openai',
    '/providers/ollama',
    '/categories',
    '/protocols',
    '/meow10',
    '/movers',
    '/new',
    '/screener',
    '/signals',
    '/heatmap',
    '/charts',
    '/converter',
    '/watchlist',
    '/models/gpt-5-6-terra',
    '/models/gpt-6-luna',
    '/compare',
    '/snapshots',
    '/widgets',
    '/methodology',
    '/releases',
    '/analytics',
    '/chess',
    '/chess/leaderboard',
    '/chess/characters',
    '/chess/characters/kuroha',
    '/chess/matches',
    '/chess/codex',
  ]) {
    const r = await assertOk(p);
    const ct = r.headers.get('content-type') || '';
    if (!ct.includes('text/html')) {
      throw new Error(`${p}: expected text/html, got ${ct}`);
    }
  }
  console.log('✓ All 25 public CMC, harnesses & studio routes return 200 HTML');

  // 3. GLXB v2 static shards
  for (const shard of ['/rankings/shards/manifest.jsonb', '/rankings/shards/shard_0007_market.jsonb']) {
    const r = await assertOk(shard);
    const buf = new Uint8Array(await r.arrayBuffer());
    const magic = String.fromCharCode(...buf.slice(0, 4));
    if (magic !== 'GLXB') {
      throw new Error(`${shard}: expected GLXB magic, got ${magic}`);
    }
  }
  console.log('✓ GLXB v2 manifest & shard_0007_market.jsonb verified');

  // 4. Strict non-zero live /api/market/v1/* + Edge ETag 304 + Canonical Arbitrage + Live SVG Badge
  const snapResp = await assertOk('/api/market/v1/snapshot');
  const etag = snapResp.headers.get('etag');
  const snap = await snapResp.json();
  if (
    snap.schema !== 'meowacc.market/v1' ||
    !Array.isArray(snap.assets) ||
    snap.assets.length === 0 ||
    !Array.isArray(snap.exchanges) ||
    snap.exchanges.length < 60 ||
    (snap.global?.total_turns ?? 0) === 0
  ) {
    throw new Error(
      `/api/market/v1/snapshot failed strict non-zero telemetry check: assets=${snap.assets?.length}, turns=${snap.global?.total_turns}, exchanges=${snap.exchanges?.length}`,
    );
  }
  if (!etag) {
    throw new Error('/api/market/v1/snapshot missing ETag header');
  }
  await assertOk('/api/market/v1/snapshot', {
    headers: { 'If-None-Match': etag },
    expectStatus: 304,
  });

  const assetResp = await assertOk('/api/market/v1/assets/gpt-5-6-terra');
  const assetJson = await assetResp.json();
  if ((assetJson.asset?.arbitrage?.venue_count ?? 0) < 2) {
    throw new Error(`/api/market/v1/assets/gpt-5-6-terra expected >=2 venues, got ${assetJson.asset?.arbitrage?.venue_count}`);
  }

  const catResp = await assertOk('/api/market/v1/categories');
  const catJson = await catResp.json();
  if (!Array.isArray(catJson.categories) || catJson.categories.length < 5) {
    throw new Error(`/api/market/v1/categories expected >=5 sectors, got ${catJson.categories?.length}`);
  }
  const moversResp = await assertOk('/api/market/v1/movers');
  const moversJson = await moversResp.json();
  if (!Array.isArray(moversJson.movers?.gainers) || moversJson.movers.gainers.length === 0) {
    throw new Error(`/api/market/v1/movers expected non-empty gainers, got ${moversJson.movers?.gainers?.length}`);
  }
  if (!Array.isArray(snap.global?.chart_series) || snap.global.chart_series.length === 0) {
    throw new Error('/api/market/v1/snapshot missing non-empty global.chart_series');
  }
  if (!snap.global?.season_index || typeof snap.global.season_index.score !== 'number') {
    throw new Error('/api/market/v1/snapshot missing global.season_index');
  }

  const badgeResp = await assertOk('/api/market/v1/badge/openai/gpt-5.6-terra.svg');
  const badgeSvg = await badgeResp.text();
  if (!badgeSvg.includes('<svg') || !badgeSvg.includes('% ship')) {
    throw new Error(`/api/market/v1/badge returned non-live SVG: ${badgeSvg.slice(0, 140)}`);
  }
  const canonBadgeResp = await assertOk('/api/market/v1/badge/canonical/gpt-5-6-terra.svg?metric=cap');
  const canonBadgeSvg = await canonBadgeResp.text();
  if (!canonBadgeSvg.includes('<svg') || !canonBadgeSvg.includes('vTOK')) {
    throw new Error(`/api/market/v1/badge/canonical returned unexpected SVG: ${canonBadgeSvg.slice(0, 140)}`);
  }
  const tickerResp = await assertOk('/api/market/v1/ticker.svg');
  const tickerSvg = await tickerResp.text();
  if (!tickerSvg.includes('<svg') || !tickerSvg.includes('MEOW/ACC')) {
    throw new Error(`/api/market/v1/ticker.svg returned unexpected SVG: ${tickerSvg.slice(0, 140)}`);
  }
  const snapsResp = await assertOk('/api/market/v1/snapshots');
  const snapsJson = await snapsResp.json();
  if (snapsJson.schema !== 'meowacc.market/v1' || !Array.isArray(snapsJson.publications)) {
    throw new Error('/api/market/v1/snapshots invalid schema or missing publications array');
  }
  const signalsResp = await assertOk('/api/market/v1/signals');
  const signalsJson = await signalsResp.json();
  if (signalsJson.schema !== 'meowacc.market/v1' || !Array.isArray(signalsJson.signals) || signalsJson.signals.length === 0) {
    throw new Error(`/api/market/v1/signals expected non-empty signals, got ${signalsJson.signals?.length}`);
  }
  const protosResp = await assertOk('/api/market/v1/protocols');
  const protosJson = await protosResp.json();
  if (!Array.isArray(protosJson.protocols) || protosJson.protocols.length < 3) {
    throw new Error(`/api/market/v1/protocols expected >=3 protocols, got ${protosJson.protocols?.length}`);
  }
  const idxResp = await assertOk('/api/market/v1/index');
  const idxJson = await idxResp.json();
  if (idxJson.index?.symbol !== 'MEOW10' || (idxJson.index?.constituent_count ?? 0) === 0) {
    throw new Error(`/api/market/v1/index invalid payload: ${JSON.stringify(idxJson.index)}`);
  }
  const idxBadgeResp = await assertOk('/api/market/v1/badge/index/meow10.svg');
  const idxBadgeSvg = await idxBadgeResp.text();
  if (!idxBadgeSvg.includes('<svg') || !idxBadgeSvg.includes('MEOW10')) {
    throw new Error(`/api/market/v1/badge/index/meow10.svg invalid SVG: ${idxBadgeSvg.slice(0, 120)}`);
  }
  console.log(
    `✓ /api/market/v1/snapshot (${snap.assets.length} canonical assets, ${snap.global.total_turns} turns, ${snap.exchanges.length} exchanges, ${catJson.categories.length} categories, ${protosJson.protocols.length} protocols, MEOW10=${idxJson.index.value}), /movers, /signals (${signalsJson.signals.length}), /snapshots, edge ETag 304, arbitrage (${assetJson.asset.arbitrage.venue_count} venues), and live SVGs OK`,
  );

  const harnessesResp = await assertOk('/api/market/v1/harnesses');
  const harnessesJson = await harnessesResp.json();
  if (
    harnessesJson.schema !== 'meowacc.market/v1' ||
    !Array.isArray(harnessesJson.harnesses) ||
    harnessesJson.harnesses.length < 45 ||
    (harnessesJson.observed_harnesses ?? 0) === 0
  ) {
    throw new Error(
      `/api/market/v1/harnesses failed strict check: observed=${harnessesJson.observed_harnesses}, total=${harnessesJson.harnesses?.length}`,
    );
  }

  const harnessTrendsResp = await assertOk('/api/market/v1/harnesses/trends');
  const harnessTrendsEtag = harnessTrendsResp.headers.get('etag');
  const harnessTrendsJson = await harnessTrendsResp.json();
  if (
    harnessTrendsJson.schema !== 'meowacc.market.harness_trends/v1' ||
    !Array.isArray(harnessTrendsJson.trends) ||
    harnessTrendsJson.trends.length !== 7 ||
    (harnessTrendsJson.telemetry_sources?.observed_harnesses ?? 0) === 0
  ) {
    throw new Error(
      `/api/market/v1/harnesses/trends failed strict check: trends=${harnessTrendsJson.trends?.length}, observed=${harnessTrendsJson.telemetry_sources?.observed_harnesses}`,
    );
  }
  if (harnessTrendsEtag) {
    await assertOk('/api/market/v1/harnesses/trends', {
      headers: { 'If-None-Match': harnessTrendsEtag },
      expectStatus: 304,
    });
  }
  const frontierTrendResp = await assertOk('/api/market/v1/harnesses/trends/frontier');
  const frontierTrendJson = await frontierTrendResp.json();
  if (
    frontierTrendJson.active_trend !== 'frontier' ||
    !Array.isArray(frontierTrendJson.trends) ||
    frontierTrendJson.trends.length !== 1
  ) {
    throw new Error(
      `/api/market/v1/harnesses/trends/frontier invalid payload: active=${frontierTrendJson.active_trend}`,
    );
  }

  const mcpWellKnown = await (await assertOk('/.well-known/mcp.json')).json();
  if (mcpWellKnown.transport !== 'streamable_http' || mcpWellKnown.zeroPiiFirewall !== true) {
    throw new Error(`/.well-known/mcp.json invalid payload: ${JSON.stringify(mcpWellKnown)}`);
  }

  // Verify live RFC 7591 Dynamic Client Registration (SSRF rejected + stateless signed client_id issued)
  const badDcr = await fetch(`${BASE}/oauth/register`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ client_name: 'Bad', redirect_uris: ['javascript:alert(1)'] }),
  });
  if (badDcr.status !== 400) {
    throw new Error(`POST /oauth/register must reject javascript: URI with 400, got ${badDcr.status}`);
  }
  const okDcr = await assertOk('/oauth/register', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      client_name: 'Verify Prod MCP Probe',
      redirect_uris: ['http://127.0.0.1:43210/callback'],
    }),
  });
  const okDcrJson = await okDcr.json();
  if (!String(okDcrJson.client_id || '').startsWith('meow_cli_v1.')) {
    throw new Error(`POST /oauth/register did not return stateless signed client_id: ${JSON.stringify(okDcrJson)}`);
  }

  const harnessDetailResp = await assertOk('/api/market/v1/harnesses/meowacc');
  const harnessDetailJson = await harnessDetailResp.json();
  if (
    harnessDetailJson.harness?.id !== 'meowacc' ||
    !Array.isArray(harnessDetailJson.harness?.provider_breakdown) ||
    harnessDetailJson.harness.provider_breakdown.length === 0 ||
    !Array.isArray(harnessDetailJson.harness?.provider_model_matrix) ||
    harnessDetailJson.harness.provider_model_matrix.length === 0
  ) {
    throw new Error(
      `/api/market/v1/harnesses/meowacc missing provider_breakdown or provider_model_matrix`,
    );
  }

  const harnessBadgeResp = await assertOk('/api/market/v1/badge/harness/meowacc.svg');
  const harnessBadgeSvg = await harnessBadgeResp.text();
  if (!harnessBadgeSvg.includes('<svg') || !harnessBadgeSvg.includes('MEOWACC')) {
    throw new Error(`/api/market/v1/badge/harness/meowacc.svg invalid SVG: ${harnessBadgeSvg.slice(0, 140)}`);
  }

  const mcpDiscResp = await assertOk('/.well-known/mcp.json');
  const mcpDiscJson = await mcpDiscResp.json();
  if (
    mcpDiscJson.authentication?.required !== true ||
    mcpDiscJson.authentication?.tierRequired !== false ||
    !Array.isArray(mcpDiscJson.tools) ||
    mcpDiscJson.tools.length < 10
  ) {
    throw new Error(`/.well-known/mcp.json missing auth metadata or >=10 tools: ${JSON.stringify(mcpDiscJson)}`);
  }

  const prmResp = await assertOk('/.well-known/oauth-protected-resource');
  const prmJson = await prmResp.json();
  if (
    prmJson.resource !== 'https://meowacc.com/mcp' ||
    prmJson.tier_required !== false ||
    !Array.isArray(prmJson.authorization_servers) ||
    !prmJson.authorization_servers.includes('https://meowacc.com')
  ) {
    throw new Error(`/.well-known/oauth-protected-resource invalid: ${JSON.stringify(prmJson)}`);
  }

  const oasResp = await assertOk('/.well-known/oauth-authorization-server');
  const oasJson = await oasResp.json();
  if (
    !Array.isArray(oasJson.code_challenge_methods_supported) ||
    !oasJson.code_challenge_methods_supported.includes('S256') ||
    !String(oasJson.registration_endpoint || '').endsWith('/oauth/register')
  ) {
    throw new Error(`/.well-known/oauth-authorization-server invalid: ${JSON.stringify(oasJson)}`);
  }

  const authMcpHtml = await assertOk('/auth/mcp');
  if (!(authMcpHtml.headers.get('content-type') || '').toLowerCase().includes('text/html')) {
    throw new Error(`/auth/mcp did not return HTML`);
  }

  // Strict fail-closed check: unauthenticated POST /mcp MUST return 401 + RFC 9728 WWW-Authenticate
  const unauthMcpResp = await fetch(`${BASE}/mcp`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }),
  });
  const wwwAuth = unauthMcpResp.headers.get('www-authenticate') || '';
  if (unauthMcpResp.status !== 401 || !wwwAuth.includes('oauth-protected-resource')) {
    throw new Error(
      `POST /mcp unauthenticated must fail closed with 401 + WWW-Authenticate, got HTTP ${unauthMcpResp.status} (${wwwAuth})`,
    );
  }

  // Public stateless classifier preview for the /harnesses workbench
  const previewResp = await assertOk('/api/market/v1/classify-preview', {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json' },
    body: JSON.stringify({
      extension_id: 'rooveterinaryinc.roo-cline',
      api_host: 'https://openrouter.ai/api/v1',
      model: 'claude-sonnet-4.5',
    }),
  });
  const clsSc = await previewResp.json();
  if (
    clsSc?.classification?.harness_id !== 'roo-code' ||
    clsSc?.classification?.source !== 'extension_id' ||
    clsSc?.provider_classification?.provider_id !== 'openrouter' ||
    clsSc?.provider_classification?.source !== 'api_host_endpoint'
  ) {
    throw new Error(`POST /api/market/v1/classify-preview failed: ${JSON.stringify(clsSc)}`);
  }

  const fdResp = await assertOk('/harnesses/factory-droid');
  const fdCt = (fdResp.headers.get('content-type') || '').toLowerCase();
  if (!fdCt.includes('text/html')) {
    throw new Error(`/harnesses/factory-droid expected text/html, got ${fdCt}`);
  }
  for (const shardFile of [
    '/rankings/shards/shard_0008_harnesses.jsonb',
    '/rankings/shards/shard_0009_categories.jsonb',
    '/rankings/shards/shard_0010_methods.jsonb',
  ]) {
    const sResp = await assertOk(shardFile);
    const sBuf = new Uint8Array(await sResp.arrayBuffer());
    if (sBuf.length < 32 || String.fromCharCode(...sBuf.slice(0, 4)) !== 'GLXB') {
      throw new Error(`${shardFile} invalid GLXB binary header`);
    }
  }

  const methodsResp = await assertOk('/api/market/v1/methods');
  const methodsJson = await methodsResp.json();
  if (
    methodsJson.schema !== 'meowacc.market.methods/v1' ||
    !Array.isArray(methodsJson.harness_categories) ||
    !Array.isArray(methodsJson.classification_methods) ||
    !Array.isArray(methodsJson.provider_methods) ||
    (methodsJson.pool?.stripe_count ?? 0) < 16
  ) {
    throw new Error(`/api/market/v1/methods invalid payload: ${JSON.stringify(methodsJson).slice(0, 200)}`);
  }

  // Verify /api/market/v1/stream SSE passthrough emits `event: ready` without edge buffering
  const streamCtrl = new AbortController();
  const streamTimer = setTimeout(() => streamCtrl.abort(), 6000);
  try {
    const streamResp = await fetch(`${BASE}/api/market/v1/stream`, {
      headers: { Accept: 'text/event-stream' },
      signal: streamCtrl.signal,
    });
    if (!streamResp.ok) {
      throw new Error(`/api/market/v1/stream returned HTTP ${streamResp.status}`);
    }
    const reader = streamResp.body?.getReader();
    if (!reader) throw new Error('/api/market/v1/stream missing response body');
    const { value } = await reader.read();
    const firstChunk = new TextDecoder().decode(value ?? new Uint8Array());
    streamCtrl.abort();
    if (!firstChunk.includes('event: ready') || !firstChunk.includes('meowacc.market.stream/v1')) {
      throw new Error(`/api/market/v1/stream unexpected initial SSE frame: ${firstChunk.slice(0, 140)}`);
    }
  } finally {
    clearTimeout(streamTimer);
  }

  console.log(
    `✓ /api/market/v1/harnesses (${harnessesJson.observed_harnesses} live / ${harnessesJson.harnesses.length} Factory, ${harnessDetailJson.harness.provider_breakdown.length} providers / ${harnessDetailJson.harness.provider_model_matrix.length} provider×model pairs), /api/market/v1/methods (${methodsJson.pool.stripe_count} stripes), /api/market/v1/stream SSE, fail-closed MCP (/mcp 401 + RFC 9728 metadata, ${mcpDiscJson.tools.length} tools), and live /classify-preview OK`,
  );

  // 5. Auth session endpoint strictly no-store & unauthenticated by default
  const sessResp = await assertOk('/api/auth/session');
  const cc = (sessResp.headers.get('cache-control') || '').toLowerCase();
  const sessJson = await sessResp.json();
  if (!cc.includes('no-store') || sessJson.authenticated !== false) {
    throw new Error(`/api/auth/session check failed: cc=${cc} body=${JSON.stringify(sessJson)}`);
  }
  await assertOk('/api/account/insights', { expectStatus: 401 });
  console.log('✓ /api/auth/session (unauthenticated, no-store) & /api/account/insights (401 fail-closed) OK');

  // 6. MA-003 Agent Arena Calendar Shuttle API & Self-Serve CLI asset
  const arenaOverview = await (await assertOk('/api/arena/v1/overview')).json();
  if (
    arenaOverview.schema !== 'meowacc.arena.overview/v1' ||
    arenaOverview.catalog_id !== 'MA-003' ||
    !Array.isArray(arenaOverview.shuttles) ||
    arenaOverview.shuttles.length < 1
  ) {
    throw new Error(`/api/arena/v1/overview invalid payload: ${JSON.stringify(arenaOverview).slice(0, 200)}`);
  }
  const arenaSlots = await (await assertOk('/api/arena/v1/slots')).json();
  if (
    arenaSlots.schema !== 'meowacc.arena.slots/v1' ||
    !Array.isArray(arenaSlots.shuttles) ||
    arenaSlots.shuttles.length < 1
  ) {
    throw new Error(`/api/arena/v1/slots invalid payload: ${JSON.stringify(arenaSlots).slice(0, 200)}`);
  }
  const arenaCliResp = await assertOk('/arena/meow-arena.mjs');
  const arenaCliText = await arenaCliResp.text();
  if (!arenaCliText.includes('HEAV3NS AGENT ARENA') || !arenaCliText.includes('preflight_digest')) {
    throw new Error('/arena/meow-arena.mjs did not return valid self-serve CLI script');
  }
  for (const art of [
    '/home/home-arena-ensemble.webp',
    '/home/home-arena-pedagogy.webp',
    '/arena/kuroha-boss.webp',
    '/arena/haku-xray.webp',
    '/arena/sora-replay.webp',
    '/arena/mikan-shuttle.webp',
    '/arena/yoru-ops.webp',
    '/arena/demo-launch-poster.webp',
    '/arena/throne-crown.webp',
    '/arena/nori-divisions.webp',
  ]) {
    const imgResp = await assertOk(art);
    const imgCt = (imgResp.headers.get('content-type') || '').toLowerCase();
    if (!imgCt.includes('image/webp')) {
      throw new Error(`${art}: expected image/webp, got ${imgCt}`);
    }
  }
  const videoRangeResp = await assertOk('/api/arena/v1/media/launch-demo.mp4', {
    headers: { Range: 'bytes=0-1023' },
    expectStatus: 206,
  });
  const videoCt = (videoRangeResp.headers.get('content-type') || '').toLowerCase();
  const videoCr = videoRangeResp.headers.get('content-range') || '';
  if (!videoCt.includes('video/mp4') || !videoCr.startsWith('bytes 0-1023/')) {
    throw new Error(`/api/arena/v1/media/launch-demo.mp4 Range check failed: ct=${videoCt} cr=${videoCr}`);
  }
  console.log(
    `✓ MA-003 Agent Arena (/arena + 4 sub-routes, 6 WebP plates, R2 Range 206 demo video [${videoCr}], /api/arena/v1/overview, /api/arena/v1/slots [${arenaSlots.shuttles.length} shuttles], /arena/meow-arena.mjs) OK`,
  );

  console.log('ALL STRICT PRODUCTION SMOKE CHECKS PASSED.');
}

main().catch((err) => {
  console.error('PRODUCTION VERIFICATION FAILED:', err.message);
  process.exit(1);
});
