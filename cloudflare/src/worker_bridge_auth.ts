// [LAYER: INFRASTRUCTURE]
// Shared constant-time secret verification, Bearer extraction, and private JSON response
// helpers for Cloudflare Worker internal D1/R2 bridges and admin sovereign telemetry routes.

export async function sha256Bytes(data: Uint8Array): Promise<Uint8Array> {
  const copy = new Uint8Array(data.byteLength);
  copy.set(data);
  const digest = await crypto.subtle.digest("SHA-256", copy);
  return new Uint8Array(digest);
}

export function bytesToHex(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 1) {
    out += bytes[i].toString(16).padStart(2, "0");
  }
  return out;
}

export async function constantTimeEqualSecret(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [da, db] = await Promise.all([
    sha256Bytes(enc.encode(a)),
    sha256Bytes(enc.encode(b)),
  ]);
  let diff = da.length ^ db.length;
  for (let i = 0; i < da.length; i += 1) {
    diff |= da[i] ^ db[i];
  }
  return diff === 0;
}

export function isPlaceholderSecret(secret: string): boolean {
  const lower = secret.toLowerCase();
  return (
    lower.includes("changeme") ||
    lower.includes("replace") ||
    lower.includes("placeholder") ||
    lower.includes("example") ||
    (secret.length > 0 && lower === "0".repeat(secret.length))
  );
}

export function extractBearerToken(request: Request): string | null {
  const auth = request.headers.get("authorization");
  if (!auth) return null;
  const trimmed = auth.trim();
  if (!trimmed.toLowerCase().startsWith("bearer ")) return null;
  const token = trimmed.slice(7).trim();
  return token.length > 0 ? token : null;
}

export function scopedJsonResponse(
  payload: unknown,
  status: number,
  headers: Record<string, string>
): Response {
  return Response.json(payload, {
    status,
    headers: { ...headers },
  });
}
