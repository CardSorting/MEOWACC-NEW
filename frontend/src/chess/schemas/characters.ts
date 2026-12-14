// [LAYER: DOMAIN]
// Canonical `meowacc.chess.roster/v1` schema for the Order of Six Nekomimi Chess Strategists.
// Every engine metric mirrors the exact compiled offline search parameters in `MeowChessAI.swift`
// and canonical character profiles in `CompanionModels.swift`.

export const CHESS_ROSTER_SCHEMA = 'meowacc.chess.roster/v1' as const;

export type ChessCharacterId = 'kuroha' | 'haku' | 'sora' | 'yoru' | 'mikan' | 'nori';

export type ChessPieceAffinity = 'Queen' | 'Knight' | 'Bishop' | 'Rook' | 'Pawn' | 'King';

export interface ChessCharacterEngineSpec {
  readonly tierNumber: number;
  readonly estimatedOfflineStrength: number;
  readonly searchDepth: number;
  readonly maxNodes: number;
  readonly quiescence: boolean;
  readonly aggressionBonus: number;
  readonly positionalBonus: number;
  readonly randomnessBandCp: number;
}

export interface ChessCharacterWardrobe {
  readonly hairstyle: string;
  readonly earAccessory: string;
  readonly outfitCollection: string;
  readonly outfitNote: string;
  readonly deskRelic: string;
  readonly paletteLabel: string;
}

export interface ChessCharacterDossier {
  readonly id: ChessCharacterId;
  readonly name: string;
  readonly jpTitle: string;
  readonly styleTitle: string;
  readonly roleTitle: string;
  readonly rarity: 4 | 5;
  readonly pieceAffinity: ChessPieceAffinity;
  readonly pieceSpritePath: string;
  readonly portraitPath: string;
  readonly elementName: string;
  readonly accentColor: string;
  readonly secondaryColor: string;
  readonly glowRgba: string;
  readonly openingQuip: string;
  readonly welcomeLine: string;
  readonly returnLine: string;
  readonly personalitySummary: string;
  readonly tacticalDoctrine: string;
  readonly signatureOpenings: readonly string[];
  readonly engineSpec: ChessCharacterEngineSpec;
  readonly wardrobe: ChessCharacterWardrobe;
}

export const CHESS_CHARACTER_ROSTER: readonly ChessCharacterDossier[] = [
  {
    id: 'kuroha',
    name: 'Kuroha',
    jpTitle: 'クロハ · 漆黒のクイーン',
    styleTitle: 'Atelier Strategist',
    roleTitle: 'Lead Systems Engineer',
    rarity: 5,
    pieceAffinity: 'Queen',
    pieceSpritePath: '/chess/pieces/bQ.webp',
    portraitPath: '/chess/characters/kuroha.webp',
    elementName: 'Astral Violet',
    accentColor: '#a78bfa',
    secondaryColor: '#38bdf8',
    glowRgba: 'rgba(139, 92, 246, 0.34)',
    openingQuip: 'Full precision engaged. Show me your sharpest line.',
    welcomeLine: "Workstation warmed up. Send a task whenever you're ready.",
    returnLine: 'Welcome back — your workspace state is right where you left it.',
    personalitySummary:
      'Fast, focused, and exacting — commands the board like a sovereign systems architect hunting clean forced lines.',
    tacticalDoctrine:
      'Zero randomness tolerance with full 48k-node quiescence horizon. Punishes loose kingside structures and seizes open files with queen-side precision.',
    signatureOpenings: ['Sicilian Najdorf', 'Queen’s Gambit Declined', 'Ruy Lopez'],
    engineSpec: {
      tierNumber: 6,
      estimatedOfflineStrength: 1800,
      searchDepth: 3,
      maxNodes: 48_000,
      quiescence: true,
      aggressionBonus: 6,
      positionalBonus: 10,
      randomnessBandCp: 0,
    },
    wardrobe: {
      hairstyle: 'Signature Ombré Bob',
      earAccessory: 'Cyan Cyber Cuff',
      outfitCollection: 'Meow/ACC Signature',
      outfitNote: 'Obsidian tech-zip collar with cyan-lilac piping and sovereign lapels.',
      deskRelic: 'Holo-Terminal',
      paletteLabel: 'Obsidian & Cyan',
    },
  },
  {
    id: 'haku',
    name: 'Haku',
    jpTitle: 'ハク · 翠玉のナイト',
    styleTitle: 'Tactical Inspector',
    roleTitle: 'Quality Inspector',
    rarity: 5,
    pieceAffinity: 'Knight',
    pieceSpritePath: '/chess/pieces/wN.webp',
    portraitPath: '/chess/characters/haku.webp',
    elementName: 'Verdant Pulse',
    accentColor: '#34d399',
    secondaryColor: '#a7f3d0',
    glowRgba: 'rgba(52, 211, 153, 0.30)',
    openingQuip: 'Every undefended piece is a failing test case. Ready?',
    welcomeLine: 'Verification board clear. Every claim here stays backed by evidence.',
    returnLine: 'Welcome back. All recorded receipts remain intact.',
    personalitySummary:
      'Exact, transparent, and ruthless about hanging pieces — treats tactical forks like automated regression assertions.',
    tacticalDoctrine:
      'High aggression (+10) combined with 32k-node quiescence search. Probes weak dark/light outposts and forces concrete knight-fork sequences.',
    signatureOpenings: ['Fried Liver Attack', 'King’s Indian Defense', 'Scotch Game'],
    engineSpec: {
      tierNumber: 5,
      estimatedOfflineStrength: 1620,
      searchDepth: 3,
      maxNodes: 32_000,
      quiescence: true,
      aggressionBonus: 10,
      positionalBonus: 6,
      randomnessBandCp: 4,
    },
    wardrobe: {
      hairstyle: 'Asymmetrical Crop',
      earAccessory: 'Emerald Signal Clip',
      outfitCollection: 'Technical Workstation',
      outfitNote: 'Tailored charcoal-ivory inspector blazer with crisp collar trims.',
      deskRelic: 'Verification Board',
      paletteLabel: 'Ivory & Emerald',
    },
  },
  {
    id: 'sora',
    name: 'Sora',
    jpTitle: 'ソラ · 銀嶺のビショップ',
    styleTitle: 'Positional Archivist',
    roleTitle: 'Calm Archivist',
    rarity: 5,
    pieceAffinity: 'Bishop',
    pieceSpritePath: '/chess/pieces/wB.webp',
    portraitPath: '/chess/characters/sora.webp',
    elementName: 'Cerulean Frost',
    accentColor: '#60a5fa',
    secondaryColor: '#c4b5fd',
    glowRgba: 'rgba(96, 165, 250, 0.30)',
    openingQuip: 'Clean structure and quiet squares win long endgames.',
    welcomeLine: 'Indexes neat and quiet. Ready to inspect or organize.',
    returnLine: 'Good to see you again. Everything recorded here stayed safe.',
    personalitySummary:
      'Measured, methodical, and unhurried — prefers long diagonal control and unbreakable pawn chains over reckless sacrifices.',
    tacticalDoctrine:
      'Peak positional weight (+14, aggression 0) with quiescence stability. Steers games into clean bishop-pair endgames and patient squeezes.',
    signatureOpenings: ['Catalan Opening', 'Caro-Kann Classical', 'English Symmetry'],
    engineSpec: {
      tierNumber: 4,
      estimatedOfflineStrength: 1480,
      searchDepth: 2,
      maxNodes: 22_000,
      quiescence: true,
      aggressionBonus: 0,
      positionalBonus: 14,
      randomnessBandCp: 8,
    },
    wardrobe: {
      hairstyle: 'Layered Archivist Cut',
      earAccessory: 'Atelier Pearl Clip',
      outfitCollection: 'Editorial Fashion',
      outfitNote: 'Slate-navy embroidered collar draped with a midnight-lavender stole.',
      deskRelic: 'Blueprint Slate',
      paletteLabel: 'Slate & Cerulean',
    },
  },
  {
    id: 'yoru',
    name: 'Yoru',
    jpTitle: 'ヨル · 星夜のルーク',
    styleTitle: 'Night-Shift Teacher',
    roleTitle: 'Night-Shift Companion',
    rarity: 4,
    pieceAffinity: 'Rook',
    pieceSpritePath: '/chess/pieces/bR.webp',
    portraitPath: '/chess/characters/yoru.webp',
    elementName: 'Starlight Indigo',
    accentColor: '#818cf8',
    secondaryColor: '#c4b5fd',
    glowRgba: 'rgba(129, 140, 248, 0.30)',
    openingQuip: 'Take your time. Tap Hint anytime if you want to compare ideas.',
    welcomeLine: 'Tea is warm, lamps are low. Take your time.',
    returnLine: 'Welcome back. No rush — your session waited quietly.',
    personalitySummary:
      'Warm, calm, and steadfast through midnight sessions — teaches solid rook endgames without rush or pressure.',
    tacticalDoctrine:
      'Balanced positional bias (+8) with gentle variance (22cp) so improving players can test plans safely while still getting honest resistance.',
    signatureOpenings: ['London System', 'Italian Giuoco Pianissimo', 'Slav Defense'],
    engineSpec: {
      tierNumber: 3,
      estimatedOfflineStrength: 1300,
      searchDepth: 2,
      maxNodes: 14_000,
      quiescence: true,
      aggressionBonus: 2,
      positionalBonus: 8,
      randomnessBandCp: 22,
    },
    wardrobe: {
      hairstyle: 'Moonlight Waves',
      earAccessory: 'Crescent Starlight Stud',
      outfitCollection: 'Soft Lounge',
      outfitNote: 'Warm midnight-knit cardigan built for late-night board study.',
      deskRelic: 'Steaming Tea Mug',
      paletteLabel: 'Midnight & Lavender',
    },
  },
  {
    id: 'mikan',
    name: 'Mikan',
    jpTitle: 'ミカン · 琥珀のポーン',
    styleTitle: 'Curious Gambiteer',
    roleTitle: 'Curious Explorer',
    rarity: 4,
    pieceAffinity: 'Pawn',
    pieceSpritePath: '/chess/pieces/wP.webp',
    portraitPath: '/chess/characters/mikan.webp',
    elementName: 'Solar Amber',
    accentColor: '#fb923c',
    secondaryColor: '#fbbf24',
    glowRgba: 'rgba(251, 146, 60, 0.30)',
    openingQuip: "Ooh, I'm trying sharp lines today — watch your center!",
    welcomeLine: 'Trail map open! Point me toward the next mystery in the repo.',
    returnLine: 'Hey, welcome back! Ready to explore the next corner?',
    personalitySummary:
      'Bright, inquisitive, and fearless with pawn storms — dives headfirst into wild open positions and sharp gambits.',
    tacticalDoctrine:
      'Highest aggression weight (+12) with lively 40cp move exploration. Pushes center pawns boldly and invites tactical complications early.',
    signatureOpenings: ['King’s Gambit', 'Evans Gambit', 'Scandinavian Defense'],
    engineSpec: {
      tierNumber: 2,
      estimatedOfflineStrength: 1150,
      searchDepth: 2,
      maxNodes: 9_000,
      quiescence: false,
      aggressionBonus: 12,
      positionalBonus: 2,
      randomnessBandCp: 40,
    },
    wardrobe: {
      hairstyle: 'Explorer Twin-Braids',
      earAccessory: 'Brass Compass Pin',
      outfitCollection: 'Streetwear',
      outfitNote: 'Relaxed olive technical parka with amber piping and pocket compass.',
      deskRelic: 'Trail Blueprint',
      paletteLabel: 'Apricot & Olive',
    },
  },
  {
    id: 'nori',
    name: 'Nori',
    jpTitle: 'ノリ · 翡翠のキング',
    styleTitle: 'Friendly Creative',
    roleTitle: 'Creative Companion',
    rarity: 4,
    pieceAffinity: 'King',
    pieceSpritePath: '/chess/pieces/wK.webp',
    portraitPath: '/chess/characters/nori.webp',
    elementName: 'Seafoam Mint',
    accentColor: '#2dd4bf',
    secondaryColor: '#6ee7b7',
    glowRgba: 'rgba(45, 212, 191, 0.28)',
    openingQuip: "Let's sketch something fun on the board — no pressure!",
    welcomeLine: "Sketchpad open and desk cleared. Let's craft something memorable.",
    returnLine: "Glad you're back! The studio stayed tidy while you were away.",
    personalitySummary:
      'Playful, welcoming, and imaginative — the ideal sparring partner for learning piece harmony, opening patterns, and zero-stress warmups.',
    tacticalDoctrine:
      'Approachable depth-1 search (3.5k nodes, 65cp playful band) designed for warmups, tactical drills, and creative casual play.',
    signatureOpenings: ['Four Knights Game', 'Vienna Game', 'Philidor Defense'],
    engineSpec: {
      tierNumber: 1,
      estimatedOfflineStrength: 900,
      searchDepth: 1,
      maxNodes: 3_500,
      quiescence: false,
      aggressionBonus: 4,
      positionalBonus: 0,
      randomnessBandCp: 65,
    },
    wardrobe: {
      hairstyle: 'Atelier Choppy Bob',
      earAccessory: 'Seafoam Atelier Clip',
      outfitCollection: 'Creative Atelier',
      outfitNote: 'Cozy dark botanical-knit sweater crafted for relaxed studio play.',
      deskRelic: 'Atelier Sketchpad',
      paletteLabel: 'Mocha & Seafoam',
    },
  },
];

export const CHESS_CHARACTER_SLUGS: readonly ChessCharacterId[] = CHESS_CHARACTER_ROSTER.map(
  (c) => c.id
);

export function getCharacterBySlug(slug: string): ChessCharacterDossier | undefined {
  const norm = slug.trim().toLowerCase();
  return CHESS_CHARACTER_ROSTER.find((c) => c.id === norm);
}
