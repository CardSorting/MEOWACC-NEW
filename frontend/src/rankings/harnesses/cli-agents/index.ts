// [LAYER: UI]
import { claudeCodeHarness } from './claudeCode';
import { codexCliHarness } from './codexCli';
import { geminiCliHarness } from './geminiCli';
import { openCliHarnesses } from './openCli';
import { terminalSpecialistHarnesses } from './terminalSpecialists';

export const CLI_AGENT_HARNESS_MODULES = [
  claudeCodeHarness,
  codexCliHarness,
  geminiCliHarness,
  ...openCliHarnesses,
  ...terminalSpecialistHarnesses,
];
