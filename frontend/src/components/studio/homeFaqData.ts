// [LAYER: UI]
//! Categorized landing-page FAQ with scannable takeaway chips and Schema.org FAQPage JSON-LD
//! following GALXAI's landing-page conversion & AEO strategy.

export type HomeFaqCategory = 'getting-started' | 'pricing' | 'finops' | 'desktop';

export interface HomeFaqItem {
  id: string;
  category: HomeFaqCategory;
  takeaways: readonly string[];
  q: string;
  a: string;
}

export const HOME_FAQ_CATEGORIES: ReadonlyArray<{
  id: 'all' | HomeFaqCategory;
  label: string;
}> = [
  { id: 'getting-started', label: 'Getting started' },
  { id: 'pricing', label: 'Pricing & billing' },
  { id: 'finops', label: 'FinOps & teams' },
  { id: 'desktop', label: 'Desktop & privacy' },
  { id: 'all', label: 'All questions' },
];

export const HOME_FAQ_ITEMS: readonly HomeFaqItem[] = [
  {
    id: 'faq-01',
    category: 'getting-started',
    takeaways: ['$0 Classic in VS Code', 'Full HEAV3NS-MICRO Rust engine', 'No credit card'],
    q: 'Can I use MEOWACC-VS Classic for $0/month forever without a credit card?',
    a: 'Yes. MEOWACC-VS Classic is free forever inside VS Code (plus CLI) with the full HEAV3NS-MICRO Rust runtime, LUMI sidebar, built-in free models, REWIND checkpoints, and 0% markup on 65+ BYOK keys and your own subscriptions.',
  },
  {
    id: 'faq-02',
    category: 'getting-started',
    takeaways: ['$8/mo annual · $10/mo monthly', 'Pure Swift/AppKit Mac app', 'Craft-funded maintenance'],
    q: 'What unlocks when I upgrade from Classic ($0) to the Native Mac cockpit ($8/mo)?',
    a: 'Native ($8/mo billed annually or $10/mo monthly) unlocks the signed, notarized Swift/AppKit macOS cockpit (MEOWACC / HEAV3NS-CODE) with zero Electron overhead, 4 concurrent Mac Pods, Agent Swarm (Legion), Auto-Review posture, Double-Wrapped Computer Use, Sparkle auto-updates, and Pro Desk live rankings — while directly funding ongoing Apple notarization and 65-provider maintenance.',
  },
  {
    id: 'faq-03',
    category: 'getting-started',
    takeaways: ['Public Tape free', 'Pro Desk unlocked on Studio+', 'No raw bulk dumps'],
    q: 'What is included free on Velocity Rankings vs. Pro Desk?',
    a: 'The Public Tape benchmark barometer on /rankings is open to everyone so engineers can see verified ship rates and latency. Pro Desk unlocks live 24h/7d attribution, the Org Cost Analyzer, and model-efficiency watchlists inside your authenticated desk.',
  },
  {
    id: 'faq-04',
    category: 'pricing',
    takeaways: ['Flat org pricing', 'Up to 15 or 250 seats', 'Save up to 90% vs per-seat'],
    q: 'Why does MEOW/ACC charge flat org tiers instead of $39–$49 per seat every month?',
    a: 'Per-seat AI IDE contracts punish studios for giving engineering leads and finance auditors visibility. Small Studio ($39/mo annual) covers up to 15 seats flat ($2.60/seat at capacity) and Enterprise ($249/mo annual) covers up to 250 seats ($1.00/seat at capacity).',
  },
  {
    id: 'faq-05',
    category: 'pricing',
    takeaways: ['0% BYOK token markup', 'Direct provider billing', 'No surprise overages'],
    q: 'Does MEOW/ACC add any token markup on OpenAI, Anthropic, or Gemini BYOK keys?',
    a: 'No—0% token markup across Solo, Small Studio, and Enterprise. You pay model providers directly with your own keys while MEOW/ACC measures real cost-per-completed-task, detects wasted retries, and provides advisory spend observability without ever blocking your sessions.',
  },
  {
    id: 'faq-06',
    category: 'pricing',
    takeaways: ['Promo codes at checkout', 'Zero lock-in reversibility', 'Drop back to Classic anytime'],
    q: 'Can we apply promo codes, switch intervals, or cancel Native without losing our work?',
    a: 'Yes. Apply launch promo codes like MEOWFOUNDER, NATIVE20, or STUDIO20 directly during onboarding or in /account/billing, switch between monthly and annual billing (Save 20%) in one click, or cancel anytime — your .heav3ns workspace history, skills, and BYOK keys drop straight back into free MEOWACC-VS Classic.',
  },
  {
    id: 'faq-07',
    category: 'finops',
    takeaways: ['SHA-256 signed OPEX packets', 'GL cost-center mapping', 'Print-ready PDF'],
    q: 'How do quarterly and annual OPEX accounting statements work for finance teams?',
    a: 'Every turn attributed to a seat rolls up by provider, department, and GL cost center (such as GL-6420-AI). At quarter-end or year-end, print a mathematically reconciled, SHA-256-signed accounting packet from /ops/statements separating variable API spend from fixed seats.',
  },
  {
    id: 'faq-08',
    category: 'finops',
    takeaways: ['Read-only Finance seats', '1-click idle seat reclaim', 'Advisory spend alerts'],
    q: 'How do FinOps alerts help spot runaway API spend or ghost seats without blocking engineers?',
    a: 'Set optional org-wide and per-seat monthly spend targets in /ops/budgets and /ops/seats. Because token spend is an estimate from list pricing and cannot reflect provider credits or negotiated tiers, FinOps alerts are strictly advisory observability and never block sessions or strip execution postures. Idle seats can still be reclaimed cleanly in /ops/guardrails before renewal.',
  },
  {
    id: 'faq-09',
    category: 'finops',
    takeaways: ['Seat-count downgrade guard', 'Audit trail on every change', 'Multi-workspace'],
    q: 'What happens if our team grows or shrinks across tiers?',
    a: 'Upgrading immediately expands your seat limit (1 → 15 → 250) and desktop capabilities. Before downgrading to a lower seat ceiling, MEOW/ACC protects active engineers by asking you to reclaim or suspend excess seats first, logging every change to the immutable audit trail.',
  },
  {
    id: 'faq-10',
    category: 'desktop',
    takeaways: ['Native macOS Swift/AppKit', 'Signed & notarized', 'Synced posture matrix'],
    q: 'How do MEOW/ACC tiers sync permissions into the native MEOWACC Mac app?',
    a: 'MEOWACC authenticates against your MEOW/ACC workspace and receives the canonical NativeClientPermissions contract (concurrent window cap, allowed execution postures, Agent Swarm, Swarm Radar, and Critical Review), refreshed automatically every 5 minutes.',
  },
  {
    id: 'faq-11',
    category: 'desktop',
    takeaways: ['Explicit consent gate', 'Structural metrics only', 'Zero source-code uploads'],
    q: 'What telemetry does MEOWACC capture when linked to a MEOW/ACC team?',
    a: 'Before unlocking any workspace, users review and accept the Terms, Privacy Policy, and Structural Telemetry Agreement (v2026.12). Only non-PII structural turn metrics—latency, token counts, tool calls, verification outcome, and cost—are shipped; source code and secrets stay local.',
  },
  {
    id: 'faq-12',
    category: 'desktop',
    takeaways: ['Role-based posture clamp', 'Finance = Plan/Ask only', 'Turn Undo built in'],
    q: 'How are execution postures and Finance read-only roles enforced?',
    a: 'Classic unlocks Plan, Ask, and Accept-Edits; Native ($8/mo annual) and Small Studio add Auto-Review, Agent Swarm, and Computer Use; Enterprise adds Full Access and Critical Review. Finance auditor seats are strictly locked to read-only Plan and Ask postures across both the Mac UI and underlying runtime.',
  },
];

export const HOME_FAQ_JSONLD = {
  '@context': 'https://schema.org',
  '@type': 'FAQPage',
  mainEntity: HOME_FAQ_ITEMS.map((item) => ({
    '@type': 'Question',
    name: item.q,
    acceptedAnswer: {
      '@type': 'Answer',
      text: item.a,
    },
  })),
};
