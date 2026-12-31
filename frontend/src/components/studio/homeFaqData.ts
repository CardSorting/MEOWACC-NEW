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
    takeaways: ['Open Access', 'Full HEAV3NS-MICRO Rust engine', 'No credit card'],
    q: 'Are MEOWACC-VS and MEOWACC Native completely Open Access without subscription tiers?',
    a: 'Yes. Subscription tiers have been retired across MEOW/ACC. Both MEOWACC-VS (VS Code & CLI) and MEOWACC Native (macOS Swift/AppKit) include the full HEAV3NS-MICRO Rust runtime, all 5 execution postures, Agent Swarm, Critical Review, REWIND checkpoints, and 0% markup on 65+ BYOK keys and your own subscriptions.',
  },
  {
    id: 'faq-02',
    category: 'getting-started',
    takeaways: ['Shared .heav3ns workspace', 'Swift/AppKit + VS Code', 'Zero paywalls'],
    q: 'How do MEOWACC-VS and MEOWACC Native work together?',
    a: 'Both clients share the same HEAV3NS-MICRO Rust engine, .heav3ns workspace WAL, and MEOW/ACC cloud sync. Sign in once with your free MEOW/ACC account to sync telemetry, personal usage insights, CreditWatch ratings, and MCP harnesses across VS Code and macOS.',
  },
  {
    id: 'faq-03',
    category: 'getting-started',
    takeaways: ['Public Tape free', 'Pro Desk included free on sign-in', 'No raw bulk dumps'],
    q: 'What is included on Velocity Rankings vs. Pro Desk?',
    a: 'The Public Tape benchmark barometer on /rankings is open to everyone without signing in. Signing in with any free MEOW/ACC account automatically unlocks Pro Desk — live 24h/7d attribution, the Org Cost Analyzer, and model-efficiency watchlists.',
  },
  {
    id: 'faq-04',
    category: 'pricing',
    takeaways: ['Open Access', 'No subscription paywalls', 'Up to 250 seats'],
    q: 'Does MEOW/ACC require a paid subscription tier?',
    a: 'No. Subscription tiers have been released — every authenticated MEOW/ACC account receives full access to the native macOS cockpit, VS Code extension, CLI, Agent Swarm, Projects, Bots, Window Overlay, Pro Desk rankings, and optional team FinOps.',
  },
  {
    id: 'faq-05',
    category: 'pricing',
    takeaways: ['0% BYOK token markup', 'Direct provider billing', 'No surprise overages'],
    q: 'Does MEOW/ACC add any token markup on OpenAI, Anthropic, or Gemini BYOK keys?',
    a: 'No—0% token markup across every workspace. You pay model providers directly with your own keys while MEOW/ACC measures real cost-per-completed-task, detects wasted retries, and provides advisory spend observability without ever blocking your sessions.',
  },
  {
    id: 'faq-06',
    category: 'pricing',
    takeaways: ['Instant onboarding', 'Zero lock-in reversibility', 'Keep all local history'],
    q: 'What do I need to start using MEOWACC Native and MEOWACC-VS?',
    a: 'Just create a free MEOW/ACC account and sign in. Your .heav3ns workspace history, skills, and BYOK keys stay local on your machine with zero credit card or subscription required.',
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
    takeaways: ['Up to 250 seats included', 'Audit trail on every change', 'Multi-workspace'],
    q: 'How many teammates and workspaces can we add?',
    a: 'Every MEOW/ACC workspace includes Open Access with up to 250 seats, 32 concurrent workspaces, and optional team FinOps accounting — with every seat change recorded in the immutable audit trail.',
  },
  {
    id: 'faq-10',
    category: 'desktop',
    takeaways: ['Native macOS + VS Code', 'Open Access contract', '5-minute live heartbeat'],
    q: 'How does MEOW/ACC sync permissions and telemetry with MEOWACC Native and MEOWACC-VS?',
    a: 'Both MEOWACC Native and MEOWACC-VS authenticate against your MEOW/ACC workspace via device-code OAuth or email sign-in, syncing the Open Access capability contract, telemetry preferences, CreditWatch ratings, and personal usage insights automatically.',
  },
  {
    id: 'faq-11',
    category: 'desktop',
    takeaways: ['Explicit consent gate', 'Structural metrics only', 'Zero source-code uploads'],
    q: 'What telemetry does MEOWACC capture when linked to a MEOW/ACC workspace?',
    a: 'Before syncing telemetry, users review and accept the Terms, Privacy Policy, and Structural Telemetry Agreement (v2026.12). Only non-PII structural turn metrics—latency, token counts, tool calls, verification outcome, and cost—are shipped; source code and secrets stay local.',
  },
  {
    id: 'faq-12',
    category: 'desktop',
    takeaways: ['All 5 postures unlocked', 'Finance = Plan/Ask only', 'Turn Undo built in'],
    q: 'How are execution postures and Finance read-only roles handled?',
    a: 'Every Owner, Lead, and Engineer seat has full Open Access to all 5 execution postures (Plan, Ask, Accept Edits, Auto-Review, Full Access) plus Agent Swarm, Critical Review, Projects, Bots, and Computer Use. Only Finance auditor seats are scoped to read-only Plan and Ask postures.',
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
