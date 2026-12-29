import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { availableLangs, availableTTS } from "@vot.js/shared/consts";
import { YandexSessionResponse, VideoTranslationRequest, VideoTranslationResponse } from "@vot.js/shared/protos";

// Each run uses the bundled bridge and a fake transport. No account or network is needed.
if (process.argv.length === 2) {
  const check = (mode, source, target, status) => {
    const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url), mode, source, target], {
      input: "test-only", encoding: "utf8", timeout: 10000,
    });
    assert.equal(r.status, status, [mode, source, target, r.stderr].join(" "));
  };
  for (const target of availableTTS) {
    for (const source of availableLangs) {
      check("standard", source, target, source === target ? 1 : 2);
      check("live", source, target, source === target || target !== "ru" ? 1 : 2);
    }
  }
  check("standard", "auto", "invalid", 1);
  check("standard", "kk", "ru", 1);
  console.log("Language pairs, live voices, authentication and invalid selections passed.");
} else {
  const [mode, source, target] = process.argv.slice(2);
  let observed;
  globalThis.fetch = async (url, opts) => {
    const path = new URL(url).pathname;
    if (path === "/session/create") {
      return new Response(YandexSessionResponse.encode({secretKey: "test", expires: 60}).finish());
    }
    assert.equal(path, "/video-translation/translate");
    const data = VideoTranslationRequest.decode(new Uint8Array(await opts.body.arrayBuffer()));
    observed = [data.language, data.responseLanguage, data.forceSourceLang,
      data.useLivelyVoice, new Headers(opts.headers).has("Authorization")];
    return new Response(VideoTranslationResponse.encode(VideoTranslationResponse.fromPartial({status: 6})).finish());
  };
  process.argv.splice(2, 3, "testVideo01", "30", "unused.audio", mode, source, target);
  await import("./dist/streamtube-vot.mjs");
  if (process.exitCode === 2) {
    assert.deepEqual(observed, [source, target, source !== "auto", mode === "live", mode === "live"]);
  } else {
    assert.equal(observed, undefined);
  }
}
