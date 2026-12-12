// [LAYER: UI]
import { claudeCodeHarness } from './claudeCode';
import { codexCliHarness } from './codexCli';
import { geminiCliHarness } from './geminiCli';
import { openCliHarnesses } from './openCli';

export const CLI_AGENT_HARNESS_MODULES = [
  claudeCodeHarness,
  codexCliHarness,
  geminiCliHarness,
  ...openCliHarnesses,
];
