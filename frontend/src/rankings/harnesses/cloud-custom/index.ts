// [LAYER: UI]
import { cloudAgentHarnesses } from './cloudAgents';
import { customMcpHarness } from './customMcp';

export const CLOUD_CUSTOM_HARNESS_MODULES = [...cloudAgentHarnesses, customMcpHarness];
