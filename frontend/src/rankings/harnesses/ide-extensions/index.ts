// [LAYER: UI]
import { clineFamilyHarnesses } from './clineFamily';
import { copilotAndIdeHarnesses } from './copilotAndIde';

export const IDE_EXTENSION_HARNESS_MODULES = [
  ...clineFamilyHarnesses,
  ...copilotAndIdeHarnesses,
];
