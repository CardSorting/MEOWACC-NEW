import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import zlib from "node:zlib";

import worker from "../src/worker.ts";

const ADMIN_SECRET = "meowacc-cua-vod-admin-secret-987654321";

function buildMp4Box(type, payload) {
  const buf = Buffer.alloc(8 + payload.length);
  buf.writeUInt32BE(8 + payload.length, 0);
  buf.write(type, 4, 4, "ascii");
  payload.copy(buf, 8);
  return buf;
}

function buildSyntheticFmp4() {
  const ftyp = buildMp4Box("ftyp", Buffer.from("isom\x00\x00\x02\x00isomiso2mp41", "binary"));
  const moov = buildMp4Box("moov", Buffer.from("mvhd-stub-payload-for-cua-vod"));
  const moof = buildMp4Box("moof", Buffer.from("mfhd-fragment-payload-00001"));
  const mdat = buildMp4Box("mdat", Buffer.alloc(64, 0x42));
  return Buffer.concat([ftyp, moov, moof, mdat]);
}

function createMockCuaVodR2Bucket() {
  const store = new Map();
  let mpuCalls = 0;
  let lastMpuPartSizes = [];
  return {
    get mpuCalls() {
      return mpuCalls;
    },
    get lastMpuPartSizes() {
      return lastMpuPartSizes;
    },
    async get(key, options = {}) {
      const entry = store.get(key);
      if (!entry) return null;
      let view = entry.bytes;
      if (options.range) {
        const start = options.range.offset ?? 0;
        const len = options.range.length ?? entry.bytes.byteLength - start;
        view = entry.bytes.subarray(start, Math.min(entry.bytes.byteLength, start + len));
      }
      return {
        key,
        size: view.byteLength,
        uploaded: entry.uploaded,
        customMetadata: entry.customMetadata,
        httpMetadata: entry.httpMetadata,
        async arrayBuffer() {
          return view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength);
        },
      };
    },
    async put(key, value, options = {}) {
      const bytes =
        value instanceof Uint8Array
          ? new Uint8Array(value)
          : new Uint8Array(typeof value === "string" ? Buffer.from(value) : value);
      store.set(key, {
        bytes,
        uploaded: new Date().toISOString(),
        customMetadata: options.customMetadata ?? {},
        httpMetadata: options.httpMetadata ?? {},
      });
    },
    async list(options = {}) {
      const prefix = options.prefix ?? "";
      const limit = options.limit ?? 100;
      const objects = [];
      for (const [key, entry] of store.entries()) {
        if (key.startsWith(prefix)) {
          objects.push({
            key,
            size: entry.bytes.byteLength,
            uploaded: entry.uploaded,
            customMetadata: entry.customMetadata,
          });
        }
      }
      return { objects: objects.slice(0, limit), truncated: objects.length > limit };
    },
    async delete(key) {
      store.delete(key);
    },
    async createMultipartUpload(key, options = {}) {
      mpuCalls += 1;
      const parts = new Map();
      lastMpuPartSizes = [];
      return {
        uploadId: `mpu-${mpuCalls}`,
        async uploadPart(partNumber, value) {
          const copy = new Uint8Array(value);
          parts.set(partNumber, copy);
          lastMpuPartSizes.push(copy.byteLength);
          return { partNumber, etag: `etag-${partNumber}` };
        },
        async complete(uploadedParts) {
          const ordered = [...uploadedParts]
            .sort((a, b) => a.partNumber - b.partNumber)
            .map((p) => parts.get(p.partNumber));
          const total = ordered.reduce((acc, b) => acc + b.byteLength, 0);
          const merged = new Uint8Array(total);
          let off = 0;
          for (const b of ordered) {
            merged.set(b, off);
            off += b.byteLength;
          }
          store.set(key, {
            bytes: merged,
            uploaded: new Date().toISOString(),
            customMetadata: options.customMetadata ?? {},
            httpMetadata: options.httpMetadata ?? {},
          });
        },
        async abort() {
          parts.clear();
        },
      };
    },
  };
}

test("wrangler.toml binds private CUA_VOD_BUCKET and frontend has zero references", () => {
  const toml = fs.readFileSync(path.resolve("cloudflare/wrangler.toml"), "utf8");
  assert.match(toml, /binding\s*=\s*"CUA_VOD_BUCKET"/);
  assert.match(toml, /bucket_name\s*=\s*"meowacc-cua-vods"/);

  const walk = (dir) => {
    if (!fs.existsSync(dir)) return;
    for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) walk(full);
      else if (/\.(ts|tsx|js|jsx|mjs|json)$/.test(ent.name)) {
        const content = fs.readFileSync(full, "utf8");
        assert.doesNotMatch(
          content,
          /cua-vod|CUA_VOD_BUCKET|meowacc-cua-vods/,
          `Frontend file ${full} must NEVER reference private CUA VOD bucket`
        );
      }
    }
  };
  walk(path.resolve("frontend/src"));
  walk(path.resolve("frontend/app"));
});

test("CUA VOD edge worker enforces admin isolation, chunked MPU, fMP4 check, timeline secret guard, and 206 Range streaming", async () => {
  const bucket = createMockCuaVodR2Bucket();
  const env = {
    ASSETS: { fetch: async () => new Response("not found", { status: 404 }) },
    CUA_VOD_BUCKET: bucket,
    MEOWACC_INTERNAL_SECRET: ADMIN_SECRET,
    MEOWACC_CORS_ORIGINS: "https://meowacc.com",
  };

  // 1. Browser Origin / OPTIONS blocked with 403 and zero CORS headers
  const browserBlocked = await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions", {
      method: "GET",
      headers: { origin: "https://meowacc.com", "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(browserBlocked.status, 403);
  assert.equal(browserBlocked.headers.get("access-control-allow-origin"), null);

  // 2. Unauthenticated rejected (401)
  const unauth = await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions"),
    env
  );
  assert.equal(unauth.status, 401);

  // 3. Create session
  const sessionId = "cua_vod_zenith_001";
  const createResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions", {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-meowacc-internal-secret": ADMIN_SECRET,
      },
      body: JSON.stringify({
        sessionId,
        scopeKey: "direct:cua-test",
        containerFormat: "video/mp4",
        fps: 2,
        width: 1280,
        height: 800,
      }),
    }),
    env
  );
  assert.equal(createResp.status, 201);

  // 4. Chunked 2-part upload with per-part SHA-256 verification
  const mp4 = buildSyntheticFmp4();
  const fullSha = crypto.createHash("sha256").update(mp4).digest("hex");
  const mid = Math.floor(mp4.length / 2);
  const p1 = mp4.subarray(0, mid);
  const p2 = mp4.subarray(mid);

  const p1Resp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/parts/1`, {
      method: "PUT",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-part-sha256": crypto.createHash("sha256").update(p1).digest("hex"),
      },
      body: p1,
    }),
    env
  );
  assert.equal(p1Resp.status, 200);

  const p2Resp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/parts/2`, {
      method: "PUT",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-part-sha256": crypto.createHash("sha256").update(p2).digest("hex"),
      },
      body: p2,
    }),
    env
  );
  assert.equal(p2Resp.status, 200);

  // 5. Complete session triggers native R2 MPU + fMP4 validation
  const completeResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/complete`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-meowacc-internal-secret": ADMIN_SECRET,
      },
      body: JSON.stringify({
        expectedSizeBytes: mp4.length,
        expectedSha256: fullSha,
        durationMs: 4200,
      }),
    }),
    env
  );
  assert.equal(completeResp.status, 201);
  assert.equal(bucket.mpuCalls, 1, "Multi-part session must use native R2 createMultipartUpload");

  // 6. RFC 7233 HTTP Range streaming (206 Partial Content) + 416 on invalid range
  const rangeResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/stream`, {
      method: "GET",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        range: "bytes=0-15",
      },
    }),
    env
  );
  assert.equal(rangeResp.status, 206);
  assert.equal(rangeResp.headers.get("content-range"), `bytes 0-15/${mp4.length}`);
  const slice = Buffer.from(await rangeResp.arrayBuffer());
  assert.deepEqual(slice, mp4.subarray(0, 16));

  const badRange = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/stream`, {
      method: "GET",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        range: "bytes=999999-1000000",
      },
    }),
    env
  );
  assert.equal(badRange.status, 416);

  // 7. Timeline secret guard rejects unredacted keys fail-closed (422)
  const leakyTimeline = Buffer.from(
    JSON.stringify({ offsetMs: 100, action: "type", detail: "sk-proj-leaksecret1234567890" }) + "\n"
  );
  const leakyResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/timeline`, {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-payload-sha256": crypto.createHash("sha256").update(leakyTimeline).digest("hex"),
      },
      body: leakyTimeline,
    }),
    env
  );
  assert.equal(leakyResp.status, 422);

  // 8. Clean timeline + diagnostics summary succeeds and updates manifest
  const cleanTimeline = Buffer.from(
    [
      JSON.stringify({ offsetMs: 120, action: "click", targetKey: "el:submit", finality: "delta_observed" }),
      JSON.stringify({ kind: "diagnostics_summary", summary: { totalActions: 1, failureCount: 0 } }),
    ].join("\n") + "\n"
  );
  const cleanResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/timeline`, {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-payload-sha256": crypto.createHash("sha256").update(cleanTimeline).digest("hex"),
      },
      body: cleanTimeline,
    }),
    env
  );
  assert.equal(cleanResp.status, 201);

  // 9. Corrupt / fake MP4 is rejected fail-closed and cleans up staging
  const badId = "cua_vod_bad_mp4";
  await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions", {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": ADMIN_SECRET },
      body: JSON.stringify({ sessionId: badId }),
    }),
    env
  );
  const garbage = Buffer.alloc(64, 0xde);
  await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${badId}/parts/1`, {
      method: "PUT",
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
      body: garbage,
    }),
    env
  );
  const badComplete = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${badId}/complete`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": ADMIN_SECRET },
      body: JSON.stringify({
        expectedSizeBytes: garbage.length,
        expectedSha256: crypto.createHash("sha256").update(garbage).digest("hex"),
      }),
    }),
    env
  );
  assert.equal(badComplete.status, 400);

  // 10. Pass 3: Gzipped timeline upload decompresses cleanly AND still blocks gzipped secrets fail-closed (422)!
  const leakyGz = zlib.gzipSync(
    Buffer.from(JSON.stringify({ offsetMs: 5, detail: "sk-proj-gzippedsecret999999" }) + "\n")
  );
  const leakyGzResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/timeline`, {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "content-encoding": "gzip",
        "x-heav3ns-payload-sha256": crypto.createHash("sha256").update(leakyGz).digest("hex"),
      },
      body: leakyGz,
    }),
    env
  );
  assert.equal(leakyGzResp.status, 422);

  const cleanGzRaw = Buffer.from(
    Array.from({ length: 20 }, (_, i) =>
      JSON.stringify({ seq: i + 1, offsetMs: i * 100, action: "click", targetKey: `el:b${i}` })
    ).join("\n") + "\n"
  );
  const cleanGz = zlib.gzipSync(cleanGzRaw);
  assert.ok(cleanGz.length < cleanGzRaw.length);
  const cleanGzResp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/timeline`, {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "content-encoding": "gzip",
        "x-heav3ns-payload-sha256": crypto.createHash("sha256").update(cleanGz).digest("hex"),
      },
      body: cleanGz,
    }),
    env
  );
  assert.equal(cleanGzResp.status, 201);
  const cleanGzJson = await cleanGzResp.json();
  assert.equal(cleanGzJson.compressed, true);
  assert.equal(cleanGzJson.eventCount, 20);

  // 11. Pass 4: Expired manifest immediately returns 410 Gone on stream & timeline BEFORE cron runs!
  const metaObj = await bucket.get(`cua-vods/meta/${sessionId}.json`);
  const metaJson = JSON.parse(Buffer.from(await metaObj.arrayBuffer()).toString("utf8"));
  metaJson.expiresAtMs = Date.now() - 1000;
  await bucket.put(`cua-vods/meta/${sessionId}.json`, JSON.stringify(metaJson));

  const expiredStream = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/stream`, {
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(expiredStream.status, 410);

  const expiredTl = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sessionId}/timeline`, {
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(expiredTl.status, 410);
});

test("CUA VOD Pass 5 coalesces tiny 1 MiB chunks into exact 5 MiB R2 MPU parts and persists negotiated partSizeBytes on resume", async () => {
  const bucket = createMockCuaVodR2Bucket();
  const env = {
    ASSETS: { fetch: async () => new Response("not found", { status: 404 }) },
    CUA_VOD_BUCKET: bucket,
    MEOWACC_INTERNAL_SECRET: ADMIN_SECRET,
  };

  // 1. Constrained host requests 512 KiB chunks; resume request from a 1 MiB host receives persisted 512 KiB!
  const sid = "cua_vod_p5_r2_mpu";
  const c1 = await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions", {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": ADMIN_SECRET },
      body: JSON.stringify({ sessionId: sid, partSizeBytes: 512 * 1024 }),
    }),
    env
  );
  assert.equal(c1.status, 201);
  assert.equal((await c1.json()).partSizeBytes, 512 * 1024);

  const c2 = await worker.fetch(
    new Request("https://meowacc.com/api/admin/cua-vod/sessions", {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": ADMIN_SECRET },
      body: JSON.stringify({ sessionId: sid, partSizeBytes: 1024 * 1024 }),
    }),
    env
  );
  assert.equal(c2.status, 200);
  assert.equal(
    (await c2.json()).partSizeBytes,
    512 * 1024,
    "Resume must preserve originally negotiated partSizeBytes to prevent chunk-offset mismatch"
  );

  // 2. Build a 5.5 MiB valid MP4 uploaded as 6 x 1 MiB (last 0.5 MiB) staged chunks -> R2 MPU receives
  //    exact 5 MiB non-final part + 0.5 MiB final tail part (100% live Cloudflare R2 MPU compliant)!
  const ftyp = buildMp4Box("ftyp", Buffer.from("isom\x00\x00\x02\0isomiso2mp41", "binary"));
  const moov = buildMp4Box("moov", Buffer.from("mvhd-stub-payload-for-p5-r2-mpu"));
  const targetTotal = 5 * 1024 * 1024 + 512 * 1024;
  const mdatPayloadLen = targetTotal - ftyp.length - moov.length - 8;
  const mdat = buildMp4Box("mdat", Buffer.alloc(mdatPayloadLen, 0x33));
  const bigMp4 = Buffer.concat([ftyp, moov, mdat]);
  assert.equal(bigMp4.length, targetTotal);
  const bigSha = crypto.createHash("sha256").update(bigMp4).digest("hex");

  const chunkSz = 1024 * 1024;
  let partNum = 1;
  for (let off = 0; off < bigMp4.length; off += chunkSz) {
    const slice = bigMp4.subarray(off, Math.min(bigMp4.length, off + chunkSz));
    const pr = await worker.fetch(
      new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sid}/parts/${partNum}`, {
        method: "PUT",
        headers: {
          "x-meowacc-internal-secret": ADMIN_SECRET,
          "x-heav3ns-part-sha256": crypto.createHash("sha256").update(slice).digest("hex"),
        },
        body: slice,
      }),
      env
    );
    assert.equal(pr.status, 200);
    partNum += 1;
  }

  const comp = await worker.fetch(
    new Request(`https://meowacc.com/api/admin/cua-vod/sessions/${sid}/complete`, {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": ADMIN_SECRET },
      body: JSON.stringify({
        expectedSizeBytes: bigMp4.length,
        expectedSha256: bigSha,
        durationMs: 12000,
      }),
    }),
    env
  );
  assert.equal(comp.status, 201);
  assert.deepEqual(
    bucket.lastMpuPartSizes,
    [5 * 1024 * 1024, 512 * 1024],
    "Worker must coalesce 1 MiB staged chunks into exact 5 MiB non-final R2 MPU parts"
  );
});
