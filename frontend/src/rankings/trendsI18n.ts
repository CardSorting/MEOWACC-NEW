// [LAYER: UI]
/**
 * Internationalization (i18n) & pedagogical copy dictionary for MEOW/ACC Harness Trends.
 * Uses native BCP-47 `Intl.NumberFormat` formatting (zero runtime bloat) and supports
 * English, Spanish, Japanese, Chinese (Simplified), German, and French.
 */

import type {
  HarnessMetricKey,
  HarnessTrendSlug,
  MetricUnitKind,
  OptimalityDirection,
} from './paretoEngine';

export type TrendsLocale = 'en' | 'es' | 'ja' | 'zh' | 'de' | 'fr';

export const TRENDS_LOCALE_OPTIONS: Array<{
  code: TrendsLocale;
  bcp47: string;
  nativeName: string;
  shortCode: string;
}> = [
  { code: 'en', bcp47: 'en-US', nativeName: 'English', shortCode: 'EN' },
  { code: 'es', bcp47: 'es-ES', nativeName: 'Español', shortCode: 'ES' },
  { code: 'ja', bcp47: 'ja-JP', nativeName: '日本語', shortCode: 'JA' },
  { code: 'zh', bcp47: 'zh-CN', nativeName: '简体中文', shortCode: 'ZH' },
  { code: 'de', bcp47: 'de-DE', nativeName: 'Deutsch', shortCode: 'DE' },
  { code: 'fr', bcp47: 'fr-FR', nativeName: 'Français', shortCode: 'FR' },
];

export const TRENDS_LOCALE_STORAGE_KEY = 'meowacc.trends.locale';

export function isTrendsLocale(raw: string | null | undefined): raw is TrendsLocale {
  return (
    raw === 'en' ||
    raw === 'es' ||
    raw === 'ja' ||
    raw === 'zh' ||
    raw === 'de' ||
    raw === 'fr'
  );
}

export function resolveBrowserTrendsLocale(): TrendsLocale {
  if (typeof window === 'undefined') return 'en';
  try {
    const params = new URLSearchParams(window.location.search);
    const paramLang = params.get('lang')?.trim().toLowerCase().slice(0, 2);
    if (isTrendsLocale(paramLang)) return paramLang;

    const stored = window.localStorage.getItem(TRENDS_LOCALE_STORAGE_KEY)?.trim().toLowerCase();
    if (isTrendsLocale(stored)) return stored;

    const navLang = (navigator.language || 'en').toLowerCase().slice(0, 2);
    if (isTrendsLocale(navLang)) return navLang;
  } catch {
    // Ignore storage/navigator errors
  }
  return 'en';
}

export function getLocaleBcp47(locale: TrendsLocale): string {
  return TRENDS_LOCALE_OPTIONS.find((l) => l.code === locale)?.bcp47 ?? 'en-US';
}

export interface MetricCopy {
  label: string;
  shortLabel: string;
  description: string;
}

export interface TrendPageCopy {
  title: string;
  shortTitle: string;
  tagline: string;
  pedagogyLead: string;
  whatItProves: string;
}

export interface TrendsDictionary {
  hubTitle: string;
  hubSubtitle: string;
  allTrendsNav: string;
  backToHarnesses: string;
  againstJoiner: string;
  findPlaceholder: string;
  searchAriaLabel: string;
  verticalAxisLabel: string;
  horizontalAxisLabel: string;
  logScaleLabel: string;
  linearScaleLabel: string;
  harnessesModeLabel: string;
  pairsModeLabel: string;
  expandLabel: string;
  exitExpandLabel: string;
  exportCsvLabel: string;
  exportSvgLabel: string;
  frontierLegendNote: string;
  resetFiltersLabel: string;
  allCategoriesLabel: string;
  onFrontierBadge: string;
  dominatedBadge: string;
  openHarnessProfile: string;
  openModelProfile: string;
  howToReadTitle: string;
  howToReadSteps: [string, string, string];
  takeawayFrontierTitle: string;
  takeawayInsightTitle: string;
  takeawayCoverageTitle: string;
  coverageNoteZeroPii: string;
  plottedSummary: (plotted: number, frontierCount: number, excludedZero: number, isPairs: boolean) => string;
  omittedZeroCostHint: (count: number) => string;
  emptyChartTitle: string;
  emptyChartBody: string;
  switchToLinearCta: string;
  connectHarnessCta: string;
  exploreTrendCta: string;
  keyboardHint: string;
  cornerCues: {
    higherY_lowerX: string;
    higherY_higherX: string;
    lowerY_lowerX: string;
    lowerY_higherX: string;
  };
  categories: Record<string, string>;
  metrics: Record<HarnessMetricKey, MetricCopy>;
  trends: Record<HarnessTrendSlug, TrendPageCopy>;
}

const EN_DICT: TrendsDictionary = {
  hubTitle: 'Harness Telemetry Trends & Pareto Frontiers',
  hubSubtitle:
    'Each trend isolates one engineering question onto its own dedicated URL so you can compare coding harnesses without chart clutter or misleading single-number leaderboards.',
  allTrendsNav: 'All Trends',
  backToHarnesses: 'Back to Harnesses',
  againstJoiner: 'against',
  findPlaceholder: 'Find harnesses…',
  searchAriaLabel: 'Filter plotted harnesses or model pairs',
  verticalAxisLabel: 'VERTICAL',
  horizontalAxisLabel: 'HORIZONTAL',
  logScaleLabel: 'Log scale',
  linearScaleLabel: 'Linear',
  harnessesModeLabel: 'Harnesses',
  pairsModeLabel: 'Harness × Model pairs',
  expandLabel: 'Expand chart',
  exitExpandLabel: 'Close fullscreen',
  exportCsvLabel: 'Export CSV',
  exportSvgLabel: 'Save SVG',
  frontierLegendNote: 'Dashed line: Pareto frontier. Larger dots reflect higher verified volume.',
  resetFiltersLabel: 'Reset filters',
  allCategoriesLabel: 'All families',
  onFrontierBadge: 'Pareto frontier',
  dominatedBadge: 'Inside frontier',
  openHarnessProfile: 'Harness profile',
  openModelProfile: 'Model asset',
  howToReadTitle: 'How to read this chart',
  howToReadSteps: [
    'Follow the corner arrow to see which direction represents stronger engineering performance on both axes.',
    'The dashed magenta curve connects Pareto-optimal harnesses—no other observed harness beats them on both axes simultaneously.',
    'Click any family dot in the legend to isolate a harness category, or toggle Harness × Model pairs to inspect individual model pairings.',
  ],
  takeawayFrontierTitle: 'Pareto Frontier Leaders',
  takeawayInsightTitle: 'What This Trend Measures',
  takeawayCoverageTitle: 'Sample Coverage & Honesty',
  coverageNoteZeroPii: 'Derived strictly from live Zero-PII HEAV3NS-MICRO & MCP turn receipts.',
  plottedSummary: (plotted, frontierCount, excludedZero, isPairs) => {
    const noun = isPairs ? 'harness × model pairs' : 'harnesses';
    const base = `${plotted} ${noun} plotted · ${frontierCount} on the Pareto frontier`;
    return excludedZero > 0 ? `${base} · ${excludedZero} unmetered / $0 local excluded on log scale` : base;
  },
  omittedZeroCostHint: (count) =>
    `${count} local / subscription ($0 metered) omitted on log USD axis — switch to Linear to view them at $0.`,
  emptyChartTitle: 'No harnesses have live telemetry for both selected axes',
  emptyChartBody:
    'Some axes (such as metered USD cost per turn) require metered cloud turns or a wider time window. Switch to Linear scale, pick another axis, or expand the time window to All.',
  switchToLinearCta: 'Switch to Linear scale',
  connectHarnessCta: 'Connect a harness via MCP',
  exploreTrendCta: 'Open dedicated trend',
  keyboardHint: 'Tip: Press / to search, Tab to step through dots, Esc to exit fullscreen.',
  cornerCues: {
    higherY_lowerX: 'BETTER AND LOWER',
    higherY_higherX: 'HIGHER ON BOTH',
    lowerY_lowerX: 'LOWER ON BOTH',
    lowerY_higherX: 'LOWER Y, HIGHER X',
  },
  categories: {
    cli_agent: 'CLI Agents',
    ai_ide: 'AI IDEs',
    ide_extension: 'IDE Extensions',
    cloud_agent: 'Cloud Agents',
    custom_mcp: 'Custom MCP',
    native_runtime: 'Native Runtime',
  },
  metrics: {
    velocity_score: {
      label: 'Velocity Score',
      shortLabel: 'Velocity',
      description: 'Composite 0–100 engineering velocity blending verified ship rate, KV-cache reuse, and turn speed.',
    },
    plumbing_score: {
      label: 'Plumbing Score',
      shortLabel: 'Plumbing',
      description: '0–100 score isolating harness-controlled overhead (dispatch, orchestration, KV-cache hygiene, ship rate) with zero penalty for upstream provider latency.',
    },
    verified_ship_rate_pct: {
      label: 'Verified Ship Rate',
      shortLabel: 'Ship %',
      description: 'Percentage of coding turns that ended in a verified diff or passing check without retry thrashing.',
    },
    kv_cache_pct: {
      label: 'KV-Cache Reuse',
      shortLabel: 'KV-Cache %',
      description: 'Share of prompt tokens served from prefix cache instead of re-prefilling fresh context every turn.',
    },
    cost_per_turn_usd: {
      label: 'Cost per Turn (USD)',
      shortLabel: 'Cost / turn',
      description: 'Mean metered cloud API spend for one observed turn (logarithmic scale reveals 10× cost spreads).',
    },
    orchestration_p50_ms: {
      label: 'Harness Orchestration (p50)',
      shortLabel: 'Orch p50',
      description: 'Harness-controlled overhead per turn (dispatch, scheduling, tool execution, CAS checkpointing) — excludes external provider wait and human approval wait.',
    },
    dispatch_p50_ms: {
      label: 'Time to Dispatch (p50)',
      shortLabel: 'Dispatch p50',
      description: 'Scheduling and routing efficiency: elapsed time from turn intake until the outbound request leaves the harness.',
    },
    provider_wait_p50_ms: {
      label: 'Provider Response Latency (p50)',
      shortLabel: 'Provider p50',
      description: 'External inference behavior: time spent waiting on the upstream model provider (queue, prefill, streaming, backoff) — isolated from harness plumbing.',
    },
    median_p50_ms: {
      label: 'Median Latency (p50)',
      shortLabel: 'p50 latency',
      description: 'Typical end-to-end turn wall-clock latency from prompt submission to verified tool completion.',
    },
    p95_ms: {
      label: 'Tail Latency (p95)',
      shortLabel: 'p95 latency',
      description: '95th-percentile slow-turn latency exposing stalls, long tool loops, and provider rate queues.',
    },
    qat_verified_ships_per_active_hour: {
      label: 'Quality-Adjusted Throughput (Ships / hr)',
      shortLabel: 'QAT Ships/hr',
      description: 'Useful, runtime-verified work completed per active hour (excludes failed turns, CAS rollbacks, failed CI gates, and idle human approval wait).',
    },
    turns_per_active_hour: {
      label: 'Raw Throughput (Turns / hr)',
      shortLabel: 'Turns/hr',
      description: 'Total turns completed per active execution hour before discounting failed or rolled-back turns.',
    },
    plumbing_speedup_vs_fleet: {
      label: 'Controlled Plumbing Speedup (×)',
      shortLabel: 'Plumbing ×',
      description: 'Geometric-mean orchestration speedup relative to peer harnesses matched on the exact same provider, model, and prompt context bucket.',
    },
    tokens_per_turn: {
      label: 'Tokens per Turn',
      shortLabel: 'Tokens / turn',
      description: 'Average total tokens consumed per turn—lower values indicate tighter context hygiene and fewer retries.',
    },
    verified_token_cap: {
      label: 'Verified Token Cap (vTOK)',
      shortLabel: 'Verified Cap',
      description: 'Ship-weighted token throughput: raw tokens discounted by verified ship rate and velocity.',
    },
    raw_token_volume: {
      label: 'Raw Token Volume',
      shortLabel: 'Raw volume',
      description: 'Total unadjusted prompt, cached, completion, and reasoning tokens processed in the active window.',
    },
    turns: {
      label: 'Observed Turns',
      shortLabel: 'Turns',
      description: 'Count of verified HEAV3NS-MICRO and MCP turn receipts observed for this harness.',
    },
    unique_models_count: {
      label: 'Active Models Used',
      shortLabel: 'Models',
      description: 'Number of distinct canonical AI models observed running inside this coding harness.',
    },
    failure_waste_tax_pct: {
      label: 'Failure Waste Tax',
      shortLabel: 'Waste %',
      description: 'Share of turns lost to failed runs, unshipped diffs, or aborted retries—lower is strictly better.',
    },
  },
  trends: {
    frontier: {
      title: 'Quality vs. Cost Pareto Frontier',
      shortTitle: 'Cost & Quality Frontier',
      tagline: 'Which coding harnesses deliver the highest engineering velocity per dollar or token spent?',
      pedagogyLead:
        'Maps composite Velocity Score against Cost per Turn on a logarithmic scale. Harnesses on the upper-left dashed frontier give you the best verified coding output for every unit of spend.',
      whatItProves:
        'Exposes expensive harnesses whose extra spend does not buy higher verified ship rates—and highlights frontier leaders that dominate at each cost tier.',
    },
    latency: {
      title: 'Speed vs. Reliability Frontier',
      shortTitle: 'Speed vs. Reliability',
      tagline: 'Which harnesses stay fast at p50/p95 latency without sacrificing verified ship rate?',
      pedagogyLead:
        'Plots Verified Ship Rate against median end-to-end turn latency (log scale). The upper-left corner identifies harnesses that ship clean diffs quickly instead of stalling in slow retry loops.',
      whatItProves:
        'Separates genuinely snappy agent loops from harnesses that look fast only because they abort early—or slow agents that stall without improving reliability.',
    },
    cache: {
      title: 'KV-Cache Economics & Context Discipline',
      shortTitle: 'KV-Cache Economics',
      tagline: 'Which harnesses preserve stable prompt prefixes as context size scales?',
      pedagogyLead:
        'Compares KV-Cache Reuse % against average Tokens per Turn. Harnesses with disciplined system-prompt caching sit high on the vertical axis even on deep multi-file turns.',
      whatItProves:
        'Reveals context-prefix churn: a harness that mutates its prompt prefix every turn destroys KV-cache reuse and multiplies real API cost.',
    },
    volume: {
      title: 'Verified Yield vs. Raw Token Volume',
      shortTitle: 'Verified Yield vs. Volume',
      tagline: 'How much raw token volume converts into verified shipped work (vTOK)?',
      pedagogyLead:
        'Plots Verified Token Cap (vTOK) against Raw Token Volume on log-log axes. Harnesses hugging the upper frontier turn raw token burn into real verified diffs rather than retry bloat.',
      whatItProves:
        'Counters vanity token leaderboards: burning 10× more tokens with low ship rate falls beneath leaner, higher-yield harnesses.',
    },
    ecosystem: {
      title: 'Multi-Model Portability & Failure Waste',
      shortTitle: 'Ecosystem & Portability',
      tagline: 'Do multi-model BYOK harnesses maintain high velocity without incurring extra failure waste?',
      pedagogyLead:
        'Contrasts Velocity Score against model diversity and Failure Waste Tax across CLI agents, AI IDEs, IDE extensions, and native desktop runtimes.',
      whatItProves:
        'Shows whether switching models across providers preserves ship rate or introduces harness-specific tool-calling friction.',
    },
    plumbing: {
      title: 'Plumbing vs. Water Heater Frontier',
      shortTitle: 'Plumbing Frontier',
      tagline: 'Which harnesses minimize local orchestration overhead while maximizing quality-adjusted verified throughput?',
      pedagogyLead:
        'Separates harness-controlled plumbing (orchestration & dispatch latency) from upstream provider wait, plotting Quality-Adjusted Throughput (Verified Ships/hr) against Harness Orchestration p50.',
      whatItProves:
        'Proves true architectural harness improvements without confusing provider inference speed for harness efficiency—and exposes harnesses hiding slow local plumbing behind fast providers.',
    },
    throughput: {
      title: 'Quality-Adjusted Throughput vs. Provider Wait',
      shortTitle: 'QAT vs. Provider',
      tagline: 'How much verified engineering work ships per active hour across varying external provider latencies?',
      pedagogyLead:
        'Contrasts Quality-Adjusted Throughput (Verified Ships per active hour) against External Provider Response Latency p50—isolating upstream inference behavior from useful user output.',
      whatItProves:
        'Demonstrates why raw TTFT is misleading: harnesses that execute tools in parallel, preserve KV-cache, and avoid retries ship far more verified work even on slower upstream providers.',
    },
  },
};

const ES_DICT: TrendsDictionary = {
  ...EN_DICT,
  hubTitle: 'Tendencias de Telemetría y Fronteras de Pareto por Harness',
  hubSubtitle:
    'Cada tendencia aísla una pregunta técnica en su propia URL dedicada para comparar harnesses de programación sin saturación visual ni rankings engañosos.',
  allTrendsNav: 'Todas las tendencias',
  backToHarnesses: 'Volver a Harnesses',
  againstJoiner: 'frente a',
  findPlaceholder: 'Buscar harnesses…',
  searchAriaLabel: 'Filtrar harnesses o pares modelo-harness',
  verticalAxisLabel: 'VERTICAL',
  horizontalAxisLabel: 'HORIZONTAL',
  logScaleLabel: 'Escala log',
  linearScaleLabel: 'Lineal',
  harnessesModeLabel: 'Harnesses',
  pairsModeLabel: 'Pares Harness × Modelo',
  expandLabel: 'Ampliar gráfico',
  exitExpandLabel: 'Salir de pantalla completa',
  exportCsvLabel: 'Exportar CSV',
  exportSvgLabel: 'Guardar SVG',
  frontierLegendNote: 'Línea discontinua: frontera de Pareto. Puntos más grandes indican mayor volumen verificado.',
  resetFiltersLabel: 'Restablecer filtros',
  allCategoriesLabel: 'Todas las familias',
  onFrontierBadge: 'Frontera de Pareto',
  dominatedBadge: 'Dentro de la frontera',
  openHarnessProfile: 'Perfil del harness',
  openModelProfile: 'Activo del modelo',
  howToReadTitle: 'Cómo leer este gráfico',
  howToReadSteps: [
    'Sigue la flecha de la esquina para identificar qué dirección representa mejor rendimiento en ambos ejes.',
    'La curva discontinua conecta los harnesses óptimos de Pareto: ninguno otro los supera simultáneamente en ambos ejes.',
    'Haz clic en cualquier familia de la leyenda para aislarla o activa Pares Harness × Modelo para inspeccionar combinaciones concretas.',
  ],
  takeawayFrontierTitle: 'Líderes en la Frontera de Pareto',
  takeawayInsightTitle: 'Qué Demuestra Esta Tendencia',
  takeawayCoverageTitle: 'Cobertura de Muestra y Transparencia',
  coverageNoteZeroPii: 'Calculado únicamente con recibos reales Zero-PII de HEAV3NS-MICRO y MCP.',
  plottedSummary: (plotted, frontierCount, excludedZero, isPairs) => {
    const noun = isPairs ? 'pares harness × modelo' : 'harnesses';
    const base = `${plotted} ${noun} graficados · ${frontierCount} en la frontera de Pareto`;
    return excludedZero > 0 ? `${base} · ${excludedZero} locales ($0) excluidos en escala log` : base;
  },
  omittedZeroCostHint: (count) =>
    `${count} harnesses locales/suscripción ($0) omitidos en eje log USD — cambia a Lineal para verlos en $0.`,
  emptyChartTitle: 'No hay harnesses con telemetría activa en ambos ejes seleccionados',
  emptyChartBody:
    'Algunos ejes requieren turnos medidos en nube o una ventana de tiempo más amplia. Cambia a escala Lineal o selecciona Todos.',
  switchToLinearCta: 'Cambiar a escala Lineal',
  connectHarnessCta: 'Conectar harness vía MCP',
  exploreTrendCta: 'Abrir tendencia dedicada',
  keyboardHint: 'Consejo: Pulsa / para buscar, Tab para recorrer puntos y Esc para salir de pantalla completa.',
  cornerCues: {
    higherY_lowerX: 'MEJOR Y MÁS ECONÓMICO',
    higherY_higherX: 'MAYOR EN AMBOS EJES',
    lowerY_lowerX: 'MENOR EN AMBOS EJES',
    lowerY_higherX: 'MENOR Y, MAYOR X',
  },
  categories: {
    cli_agent: 'Agentes CLI',
    ai_ide: 'IDEs con IA',
    ide_extension: 'Extensiones IDE',
    cloud_agent: 'Agentes en Nube',
    custom_mcp: 'MCP Personalizado',
    native_runtime: 'Entorno Nativo',
  },
  trends: {
    frontier: {
      title: 'Frontera de Pareto: Calidad vs. Costo',
      shortTitle: 'Frontera Costo y Calidad',
      tagline: '¿Qué harnesses entregan la mayor velocidad de ingeniería por dólar o token gastado?',
      pedagogyLead:
        'Compara el índice de Velocidad contra el Costo por Turno en escala logarítmica. Los harnesses en la frontera superior izquierda maximizan resultados verificados por unidad de gasto.',
      whatItProves:
        'Expone harnesses costosos cuyo gasto adicional no mejora la tasa de entregas verificadas y destaca líderes óptimos por nivel de costo.',
    },
    latency: {
      title: 'Frontera de Velocidad vs. Confiabilidad',
      shortTitle: 'Velocidad vs. Confiabilidad',
      tagline: '¿Qué harnesses mantienen baja latencia p50/p95 sin sacrificar entregas verificadas?',
      pedagogyLead:
        'Grafica la Tasa de Entregas Verificadas contra la latencia mediana por turno. La esquina superior izquierda revela agentes rápidos y confiables.',
      whatItProves:
        'Distingue bucles realmente ágiles de harnesses que terminan rápido por fallos tempranos o agentes lentos sin mejora de calidad.',
    },
    cache: {
      title: 'Economía de Caché KV y Disciplina de Contexto',
      shortTitle: 'Economía de Caché KV',
      tagline: '¿Qué harnesses preservan prefijos de prompt estables al crecer el contexto?',
      pedagogyLead:
        'Compara el porcentaje de reutilización de Caché KV frente al promedio de Tokens por Turno.',
      whatItProves:
        'Detecta la invalidación de prefijos que destruye el caché KV y multiplica el costo real de API.',
    },
    volume: {
      title: 'Rendimiento Verificado vs. Volumen Bruto',
      shortTitle: 'Rendimiento vs. Volumen',
      tagline: '¿Cuánto volumen bruto de tokens se convierte realmente en código verificado (vTOK)?',
      pedagogyLead:
        'Compara la Capitalización Verificada (vTOK) contra el Volumen Bruto en ejes log-log.',
      whatItProves:
        'Desmonta rankings basados solo en gasto de tokens al premiar la conversión real en diffs verificados.',
    },
    ecosystem: {
      title: 'Portabilidad Multimodelo y Desperdicio por Fallos',
      shortTitle: 'Ecosistema y Portabilidad',
      tagline: '¿Mantienen alta velocidad los harnesses multimodelo sin elevar el impuesto por fallos?',
      pedagogyLead:
        'Contrasta el puntaje de Velocidad frente a la diversidad de modelos y la tasa de desperdicio por fallos.',
      whatItProves:
        'Muestra si alternar modelos entre proveedores mantiene la fiabilidad de llamadas a herramientas.',
    },
    plumbing: {
      title: 'Frontera de Orquestación (Plomería vs. Proveedor)',
      shortTitle: 'Frontera de Orquestación',
      tagline: '¿Qué harnesses minimizan su sobrecarga local mientras maximizan el rendimiento verificado por hora?',
      pedagogyLead:
        'Separa la orquestación y despacho del harness frente a la latencia externa del proveedor, graficando Entregas Verificadas/h contra Orquestación p50.',
      whatItProves:
        'Demuestra mejoras arquitectónicas reales del harness sin confundirlas con la velocidad de inferencia del proveedor.',
    },
    throughput: {
      title: 'Rendimiento Ajustado por Calidad vs. Espera del Proveedor',
      shortTitle: 'QAT vs. Proveedor',
      tagline: '¿Cuánto trabajo verificado se completa por hora activa pese a la latencia del proveedor?',
      pedagogyLead:
        'Compara Entregas Verificadas por hora activa frente a la latencia de respuesta externa del proveedor.',
      whatItProves:
        'Muestra por qué el TTFT aislado engaña: la paralelización de herramientas y el caché KV multiplican el trabajo útil.',
    },
  },
};

const JA_DICT: TrendsDictionary = {
  ...EN_DICT,
  hubTitle: 'ハーネス別テレメトリ傾向とパレート最適フロンティア',
  hubSubtitle:
    '1つの問いごとに専用URLページへ分離し、グラフの過密や誤解を招く単一指標ランキングを排除して比較できます。',
  allTrendsNav: 'すべての傾向',
  backToHarnesses: 'ハーネス一覧へ',
  againstJoiner: '×',
  findPlaceholder: 'ハーネスを検索…',
  searchAriaLabel: 'ハーネスまたはモデル組み合わせを絞り込み',
  verticalAxisLabel: '縦軸',
  horizontalAxisLabel: '横軸',
  logScaleLabel: '対数スケール',
  linearScaleLabel: '線形',
  harnessesModeLabel: 'ハーネス単位',
  pairsModeLabel: 'ハーネス × モデル別',
  expandLabel: '全画面で表示',
  exitExpandLabel: '全画面を閉じる',
  exportCsvLabel: 'CSV出力',
  exportSvgLabel: 'SVG保存',
  frontierLegendNote: '破線：パレート最適フロンティア。大きな点ほど検証済みトークン量が多いことを示します。',
  resetFiltersLabel: 'フィルタ解除',
  allCategoriesLabel: '全カテゴリ',
  onFrontierBadge: 'パレート最適',
  dominatedBadge: 'フロンティア内側',
  openHarnessProfile: 'ハーネス詳細',
  openModelProfile: 'モデル詳細',
  howToReadTitle: 'このグラフの読み方',
  howToReadSteps: [
    'グラフ隅の矢印が、両軸ともにより優れている方向を示します。',
    '破線上のハーネスはパレート最適であり、両軸同時に上回る他のハーネスは観測されていません。',
    '凡例のカテゴリをクリックして絞り込むか、「ハーネス × モデル別」で個別の組み合わせを確認できます。',
  ],
  takeawayFrontierTitle: 'パレート最適リーダー',
  takeawayInsightTitle: 'この傾向が示すこと',
  takeawayCoverageTitle: 'データ網羅性と透明性',
  coverageNoteZeroPii: 'Zero-PII の HEAV3NS-MICRO / MCP 実測レシートのみから算出。',
  plottedSummary: (plotted, frontierCount, excludedZero, isPairs) => {
    const noun = isPairs ? '組のペア' : '件のハーネス';
    const base = `${plotted}${noun}を表示・パレート最適 ${frontierCount}件`;
    return excludedZero > 0 ? `${base}・対数軸で$0ローカル ${excludedZero}件を除外` : base;
  },
  omittedZeroCostHint: (count) =>
    `対数USD軸ではローカル/定額($0)の${count}件を除外中。線形スケールに切り替えると$0位置に表示されます。`,
  emptyChartTitle: '選択した2軸の実測データを持つハーネスがありません',
  emptyChartBody: '線形スケールへの切替、別軸の選択、または期間を「All」に広げてください。',
  switchToLinearCta: '線形スケールに切替',
  connectHarnessCta: 'MCPでハーネスを接続',
  exploreTrendCta: '専用ページで開く',
  keyboardHint: 'ヒント: / で検索、Tab で各点へ移動、Esc で全画面終了。',
  cornerCues: {
    higherY_lowerX: '高品質・低コスト側',
    higherY_higherX: '両軸とも高水準',
    lowerY_lowerX: '両軸とも最小側',
    lowerY_higherX: '低Y・高X側',
  },
  categories: {
    cli_agent: 'CLIエージェント',
    ai_ide: 'AI IDE',
    ide_extension: 'IDE拡張',
    cloud_agent: 'クラウドエージェント',
    custom_mcp: 'カスタムMCP',
    native_runtime: 'ネイティブ実行環境',
  },
  trends: {
    frontier: {
      title: '品質 × コスト パレート最適フロンティア',
      shortTitle: 'コスト・品質フロンティア',
      tagline: '1ターンあたりのコストやトークンに対して最も高い開発ベロシティを出すハーネスはどれか？',
      pedagogyLead: 'ベロシティ指標と1ターンあたりコスト（対数軸）を比較します。左上の破線上が各コスト帯の最有力ハーネスです。',
      whatItProves: 'コスト増加が検証済みShip率に結びついていないハーネスと、真に効率的なリーダーを明確化します。',
    },
    latency: {
      title: '応答速度 × 信頼性フロンティア',
      shortTitle: '速度 × 信頼性',
      tagline: '検証済みShip率を落とさずに p50/p95 レイテンシを低く保てるハーネスは？',
      pedagogyLead: '検証済みShip率と中央値レイテンシ（対数軸）を可視化し、高速かつ安定したエージェントを抽出します。',
      whatItProves: '早期エラーで速く見えるだけの挙動と、本当に高速に差分を完遂するハーネスを見分けます。',
    },
    cache: {
      title: 'KVキャッシュ効率とコンテキスト規律',
      shortTitle: 'KVキャッシュ経済性',
      tagline: 'コンテキストが増大してもプロンプト接頭辞のキャッシュ再利用を維持できるか？',
      pedagogyLead: 'KVキャッシュ再利用率と1ターン平均トークン数を対比します。',
      whatItProves: 'プロンプト接頭辞の頻繁な書き換えによるキャッシュ崩壊とコスト増を可視化します。',
    },
    volume: {
      title: '検証済みトークン価値 × 総トークン量',
      shortTitle: '検証歩留まり × 総量',
      tagline: '消費した総トークン量のうち、どれだけが検証済み成果（vTOK）へ変換されているか？',
      pedagogyLead: '対数-対数軸で検証済みキャップ（vTOK）と生トークン量を比較します。',
      whatItProves: 'リトライ浪費による見かけのトークン消費ではなく、実生産性を評価します。',
    },
    ecosystem: {
      title: 'マルチモデル対応と失敗浪費率',
      shortTitle: 'エコシステム・可搬性',
      tagline: '複数モデルに対応するハーネスは失敗浪費を増やさずに高ベロシティを維持できるか？',
      pedagogyLead: '対応モデル数・失敗浪費率とベロシティ指標の関係を分析します。',
      whatItProves: 'プロバイダ切替時のツール呼び出し互換性と安定性を明らかにします。',
    },
    plumbing: {
      title: '配管オーバーヘッド × 品質調整スループット',
      shortTitle: 'オーケストレーション効率',
      tagline: '外部プロバイダ待機を分離し、ハーネス自体の制御遅延と検証済みスループットを比較します。',
      pedagogyLead: '品質調整スループット（検証済みShip数/時間）とハーネス・オーケストレーション中央値（p50）を対比します。',
      whatItProves: 'モデルの推論速度ではなく、ハーネス構造そのものの高速化を厳密に証明します。',
    },
    throughput: {
      title: '品質調整スループット × プロバイダ応答遅延',
      shortTitle: 'QAT × プロバイダ遅延',
      tagline: '外部推論の応答遅延が変動しても、どれだけ多くの検証済み成果を出荷できるか？',
      pedagogyLead: 'アクティブ時間あたりの検証済みShip数と外部プロバイダ応答遅延（p50）を比較します。',
      whatItProves: '単一TTFTでは見えないDAG並列化とキャッシュ規律の実生産性への寄与を示します。',
    },
  },
};

const ZH_DICT: TrendsDictionary = {
  ...EN_DICT,
  hubTitle: '编程 Harness 遥测趋势与帕累托前沿',
  hubSubtitle:
    '将每个工程权衡拆分到独立 URL 页面，避免图表过度拥挤和单一指标排行榜带来的误导。',
  allTrendsNav: '全部趋势',
  backToHarnesses: '返回 Harnesses',
  againstJoiner: '对比',
  findPlaceholder: '搜索 Harness…',
  searchAriaLabel: '筛选已绘制的 Harness 或模型组合',
  verticalAxisLabel: '纵轴',
  horizontalAxisLabel: '横轴',
  logScaleLabel: '对数刻度',
  linearScaleLabel: '线性刻度',
  harnessesModeLabel: '按 Harness',
  pairsModeLabel: 'Harness × 模型组合',
  expandLabel: '全屏查看',
  exitExpandLabel: '退出全屏',
  exportCsvLabel: '导出 CSV',
  exportSvgLabel: '保存 SVG',
  frontierLegendNote: '虚线：帕累托前沿。圆点越大代表已验证 Token 产出越高。',
  resetFiltersLabel: '重置筛选',
  allCategoriesLabel: '全部分类',
  onFrontierBadge: '帕累托前沿',
  dominatedBadge: '前沿内侧',
  openHarnessProfile: '查看 Harness 详情',
  openModelProfile: '查看模型详情',
  howToReadTitle: '如何阅读此图表',
  howToReadSteps: [
    '查看图内角落箭头，快速判断两个维度同时更优的方向。',
    '品红色虚线连接帕累托最优 Harness——没有任何其他实测 Harness 能在双轴同时超越它们。',
    '点击图例中的分类圆点可单独聚焦某类工具，或切换至「Harness × 模型组合」下钻分析。',
  ],
  takeawayFrontierTitle: '帕累托前沿领跑者',
  takeawayInsightTitle: '该趋势揭示的规律',
  takeawayCoverageTitle: '样本覆盖与数据透明',
  coverageNoteZeroPii: '严格基于 Zero-PII 的 HEAV3NS-MICRO 与 MCP 实时遥测回执计算。',
  plottedSummary: (plotted, frontierCount, excludedZero, isPairs) => {
    const noun = isPairs ? '组 Harness × 模型' : '个 Harness';
    const base = `已绘制 ${plotted} ${noun} · 帕累托前沿 ${frontierCount} 个`;
    return excludedZero > 0 ? `${base} · 对数轴已排除 ${excludedZero} 个 $0 本地项` : base;
  },
  omittedZeroCostHint: (count) =>
    `对数美元刻度已隐藏 ${count} 个本地/订阅（$0 计费）项 — 切换为线性刻度可在 $0 处查看。`,
  emptyChartTitle: '当前所选双轴暂无实测遥测数据',
  emptyChartBody: '可切换为线性刻度、更换指标轴，或将时间窗口扩展至 All。',
  switchToLinearCta: '切换为线性刻度',
  connectHarnessCta: '通过 MCP 接入 Harness',
  exploreTrendCta: '打开专属趋势页',
  keyboardHint: '提示：按 / 搜索，Tab 遍历数据点，Esc 退出全屏。',
  cornerCues: {
    higherY_lowerX: '更强且更省',
    higherY_higherX: '双轴更高更优',
    lowerY_lowerX: '双轴更低更优',
    lowerY_higherX: '低纵轴、高横轴',
  },
  categories: {
    cli_agent: 'CLI 智能体',
    ai_ide: 'AI IDE',
    ide_extension: 'IDE 插件',
    cloud_agent: '云端智能体',
    custom_mcp: '自定义 MCP',
    native_runtime: '原生桌面运行环境',
  },
  trends: {
    frontier: {
      title: '质量与成本帕累托前沿',
      shortTitle: '成本与质量前沿',
      tagline: '哪些编程 Harness 在单位成本或 Token 下交付最高的工程速率？',
      pedagogyLead: '在对数刻度上将综合速率分与单轮成本对比，左上方虚线即为各成本区间的最优解。',
      whatItProves: '识别高开销却未换来更高验证交付率的工具，凸显真正具性价比的前沿领跑者。',
    },
    latency: {
      title: '速度与可靠性前沿',
      shortTitle: '速度与可靠性',
      tagline: '哪些 Harness 在保持低 p50/p95 延迟的同时维持高验证交付率？',
      pedagogyLead: '将验证交付率与中位轮次延迟（对数轴）对比，左上角代表既快又稳的执行链路。',
      whatItProves: '区分真正高效的智能体循环与因提前失败而显得“快”的假象。',
    },
    cache: {
      title: 'KV 缓存经济性与上下文纪律',
      shortTitle: 'KV 缓存经济性',
      tagline: '当上下文规模增长时，哪些 Harness 能保持稳定的提示词前缀复用？',
      pedagogyLead: '对比 KV 缓存复用率与单轮平均 Token 消耗。',
      whatItProves: '揭示提示词前缀抖动如何破坏缓存命中并成倍放大实际 API 账单。',
    },
    volume: {
      title: '已验证产出与原始 Token 消耗',
      shortTitle: '验证产出与规模',
      tagline: '原始 Token 吞吐量中有多少真正转化为已验证代码产出（vTOK）？',
      pedagogyLead: '在双对数坐标中对比已验证 Token 市值（vTOK）与原始 Token 消耗。',
      whatItProves: '消除无效重试刷量带来的虚假排名，聚焦真实有效产出。',
    },
    ecosystem: {
      title: '多模型可移植性与失败损耗',
      shortTitle: '生态与可移植性',
      tagline: '支持多模型的 Harness 能否在不推高失败损耗的前提下维持高速率？',
      pedagogyLead: '对照综合速率、活跃模型数量与失败损耗税。',
      whatItProves: '检验跨供应商切换模型时工具调用与上下文编排的稳健性。',
    },
    plumbing: {
      title: '编排管道开销与质量调整吞吐量前沿',
      shortTitle: '编排管道前沿',
      tagline: '剥离上游供应商推理延迟后，哪些 Harness 拥有最低的本地编排开销和最高的有效交付吞吐量？',
      pedagogyLead: '将质量调整吞吐量（每活跃小时验证交付数）与 Harness 编排中位耗时（p50）对比。',
      whatItProves: '精准量化 Harness 自身架构优化（调度、并行工具、CAS），而不与模型推理速度混为一谈。',
    },
    throughput: {
      title: '质量调整吞吐量与供应商响应延迟',
      shortTitle: 'QAT 与供应商延迟',
      tagline: '在不同外部供应商推理延迟下，每活跃小时能交付多少真正通过验证的工作？',
      pedagogyLead: '对比每活跃小时验证交付数与外部供应商响应延迟（p50）。',
      whatItProves: '揭示单一 TTFT 的局限：并行工具与稳定 KV 缓存能在上游较慢时依然大幅提升有效产出。',
    },
  },
};

const DE_DICT: TrendsDictionary = {
  ...EN_DICT,
  hubTitle: 'Harness-Telemetrie-Trends & Pareto-Frontiers',
  hubSubtitle:
    'Jeder Trend isoliert eine konkrete Engineering-Frage auf einer eigenen URL — für klare Vergleiche ohne überladene Dashboards.',
  allTrendsNav: 'Alle Trends',
  backToHarnesses: 'Zurück zu Harnesses',
  againstJoiner: 'gegenüber',
  findPlaceholder: 'Harnesses suchen…',
  verticalAxisLabel: 'VERTIKAL',
  horizontalAxisLabel: 'HORIZONTAL',
  logScaleLabel: 'Log-Skala',
  linearScaleLabel: 'Linear',
  harnessesModeLabel: 'Harnesses',
  pairsModeLabel: 'Harness × Modell-Paare',
  expandLabel: 'Vollbild',
  exitExpandLabel: 'Vollbild schließen',
  exportCsvLabel: 'CSV exportieren',
  exportSvgLabel: 'SVG speichern',
  frontierLegendNote: 'Gestrichelte Linie: Pareto-Frontier. Größere Punkte zeigen höheres verifiziertes Volumen.',
  resetFiltersLabel: 'Filter zurücksetzen',
  allCategoriesLabel: 'Alle Familien',
  onFrontierBadge: 'Pareto-Frontier',
  dominatedBadge: 'Innerhalb Frontier',
  openHarnessProfile: 'Harness-Profil',
  openModelProfile: 'Modell-Profil',
  howToReadTitle: 'So lesen Sie dieses Diagramm',
  howToReadSteps: [
    'Der Eckpfeil zeigt unmittelbar, welche Richtung auf beiden Achsen die bessere Engineering-Leistung bedeutet.',
    'Die gestrichelte Kurve verbindet Pareto-optimale Harnesses — kein anderer Harness schlägt sie gleichzeitig auf beiden Achsen.',
    'Klicken Sie auf eine Kategorie in der Legende zum Filtern oder wechseln Sie zu Harness × Modell-Paaren.',
  ],
  takeawayFrontierTitle: 'Pareto-Frontier-Führer',
  takeawayInsightTitle: 'Was dieser Trend belegt',
  takeawayCoverageTitle: 'Datenabdeckung & Transparenz',
  exploreTrendCta: 'Trend-Seite öffnen',
  cornerCues: {
    higherY_lowerX: 'BESSER UND GÜNSTIGER',
    higherY_higherX: 'HÖHER AUF BEIDEN ACHSEN',
    lowerY_lowerX: 'NIEDRIGER AUF BEIDEN ACHSEN',
    lowerY_higherX: 'NIEDRIGERES Y, HÖHERES X',
  },
  categories: {
    cli_agent: 'CLI-Agenten',
    ai_ide: 'KI-IDEs',
    ide_extension: 'IDE-Erweiterungen',
    cloud_agent: 'Cloud-Agenten',
    custom_mcp: 'Eigene MCPs',
    native_runtime: 'Native Runtime',
  },
};

const FR_DICT: TrendsDictionary = {
  ...EN_DICT,
  hubTitle: 'Tendances de Télémétrie & Frontières de Pareto des Harnesses',
  hubSubtitle:
    'Chaque tendance isole une question d’ingénierie sur sa propre URL dédiée afin de comparer les harnesses sans surcharge visuelle.',
  allTrendsNav: 'Toutes les tendances',
  backToHarnesses: 'Retour aux Harnesses',
  againstJoiner: 'contre',
  findPlaceholder: 'Rechercher un harness…',
  verticalAxisLabel: 'VERTICAL',
  horizontalAxisLabel: 'HORIZONTAL',
  logScaleLabel: 'Échelle log',
  linearScaleLabel: 'Linéaire',
  harnessesModeLabel: 'Harnesses',
  pairsModeLabel: 'Paires Harness × Modèle',
  expandLabel: 'Agrandir',
  exitExpandLabel: 'Fermer plein écran',
  exportCsvLabel: 'Exporter CSV',
  exportSvgLabel: 'Enregistrer SVG',
  frontierLegendNote: 'Ligne pointillée : frontière de Pareto. Les plus gros points reflètent un volume vérifié supérieur.',
  resetFiltersLabel: 'Réinitialiser',
  allCategoriesLabel: 'Toutes les familles',
  onFrontierBadge: 'Frontière de Pareto',
  dominatedBadge: 'Sous la frontière',
  openHarnessProfile: 'Profil du harness',
  openModelProfile: 'Fiche du modèle',
  howToReadTitle: 'Comment lire ce graphique',
  howToReadSteps: [
    'Suivez la flèche d’angle pour voir quelle direction améliore simultanément les deux axes.',
    'La courbe pointillée relie les harnesses Pareto-optimaux : aucun autre harness observé ne les surpasse sur les deux axes à la fois.',
    'Cliquez sur une famille dans la légende pour la filtrer, ou affichez les paires Harness × Modèle.',
  ],
  takeawayFrontierTitle: 'Leaders sur la Frontière de Pareto',
  takeawayInsightTitle: 'Ce que montre cette tendance',
  takeawayCoverageTitle: 'Couverture et honnêteté des données',
  exploreTrendCta: 'Ouvrir la tendance',
  cornerCues: {
    higherY_lowerX: 'MEILLEUR ET MOINS CHER',
    higherY_higherX: 'PLUS ÉLEVÉ SUR LES DEUX AXES',
    lowerY_lowerX: 'PLUS BAS SUR LES DEUX AXES',
    lowerY_higherX: 'Y PLUS BAS, X PLUS HAUT',
  },
  categories: {
    cli_agent: 'Agents CLI',
    ai_ide: 'IDEs IA',
    ide_extension: 'Extensions IDE',
    cloud_agent: 'Agents Cloud',
    custom_mcp: 'MCP Personnalisé',
    native_runtime: 'Runtime Natif',
  },
};

export const TRENDS_DICTIONARIES: Record<TrendsLocale, TrendsDictionary> = {
  en: EN_DICT,
  es: ES_DICT,
  ja: JA_DICT,
  zh: ZH_DICT,
  de: DE_DICT,
  fr: FR_DICT,
};

export function getTrendsDict(locale: TrendsLocale): TrendsDictionary {
  return TRENDS_DICTIONARIES[locale] ?? EN_DICT;
}

export function getCornerCueLabel(
  dict: TrendsDictionary,
  xBetter: OptimalityDirection,
  yBetter: OptimalityDirection,
): string {
  if (yBetter === 'higher' && xBetter === 'lower') return dict.cornerCues.higherY_lowerX;
  if (yBetter === 'higher' && xBetter === 'higher') return dict.cornerCues.higherY_higherX;
  if (yBetter === 'lower' && xBetter === 'lower') return dict.cornerCues.lowerY_lowerX;
  return dict.cornerCues.lowerY_higherX;
}

/**
 * Locale-aware formatter using native `Intl.NumberFormat` for crisp international display.
 */
export function formatMetricValue(
  value: number | null | undefined,
  unit: MetricUnitKind,
  locale: TrendsLocale,
  compact = false,
): string {
  if (value == null || !Number.isFinite(value)) return '—';
  const bcp47 = getLocaleBcp47(locale);

  try {
    switch (unit) {
      case 'usd': {
        if (value === 0) {
          return new Intl.NumberFormat(bcp47, {
            style: 'currency',
            currency: 'USD',
            maximumFractionDigits: 0,
          }).format(0);
        }
        const digits = value < 0.01 ? 4 : value < 0.1 ? 3 : value < 1 ? 2 : value < 10 ? 2 : 0;
        return new Intl.NumberFormat(bcp47, {
          style: 'currency',
          currency: 'USD',
          minimumFractionDigits: compact ? 0 : Math.min(2, digits),
          maximumFractionDigits: digits,
        }).format(value);
      }
      case 'percent': {
        const nf = new Intl.NumberFormat(bcp47, {
          maximumFractionDigits: compact ? 0 : 1,
        });
        return `${nf.format(value)}%`;
      }
      case 'score': {
        return new Intl.NumberFormat(bcp47, {
          maximumFractionDigits: compact ? 0 : 1,
        }).format(value);
      }
      case 'ms': {
        if (value >= 1000) {
          const secs = value / 1000;
          const nf = new Intl.NumberFormat(bcp47, {
            maximumFractionDigits: secs >= 10 ? 0 : 1,
          });
          return `${nf.format(secs)}s`;
        }
        const nf = new Intl.NumberFormat(bcp47, { maximumFractionDigits: 0 });
        return `${nf.format(value)}ms`;
      }
      case 'tokens': {
        return new Intl.NumberFormat(bcp47, {
          notation: 'compact',
          compactDisplay: 'short',
          maximumFractionDigits: value >= 1_000_000 ? 1 : 0,
        }).format(value);
      }
      case 'count': {
        return new Intl.NumberFormat(bcp47, {
          notation: value >= 10_000 ? 'compact' : 'standard',
          maximumFractionDigits: value >= 10_000 ? 1 : 0,
        }).format(Math.round(value));
      }
      case 'rate': {
        const nf = new Intl.NumberFormat(bcp47, {
          maximumFractionDigits: value >= 100 || compact ? 0 : 1,
        });
        return `${nf.format(value)}/hr`;
      }
      case 'multiplier': {
        const nf = new Intl.NumberFormat(bcp47, {
          maximumFractionDigits: value >= 10 ? 1 : 2,
        });
        return `${nf.format(value)}×`;
      }
    }
  } catch {
    return String(Math.round(value * 100) / 100);
  }
}
