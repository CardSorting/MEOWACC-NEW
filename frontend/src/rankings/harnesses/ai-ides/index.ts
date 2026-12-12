// [LAYER: UI]
import { antigravityHarness } from './antigravity';
import { cursorHarness } from './cursor';
import { windsurfHarness } from './windsurf';
import { zedAndEmergingHarnesses } from './zedAndEmerging';

export const AI_IDE_HARNESS_MODULES = [
  cursorHarness,
  windsurfHarness,
  antigravityHarness,
  ...zedAndEmergingHarnesses,
];
