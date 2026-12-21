// [LAYER: INFRASTRUCTURE]
// Minimal ambient declarations for Cloudflare Workers `nodejs_compat` built-ins.

declare module "node:crypto" {
  export interface Hash {
    update(data: Uint8Array | string): this;
    digest(encoding: "hex"): string;
    digest(): Uint8Array;
  }
  export function createHash(algorithm: "sha256" | "sha512"): Hash;
}
