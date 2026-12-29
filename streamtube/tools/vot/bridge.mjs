import { createWriteStream, readFileSync } from "node:fs";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { setTimeout as delay } from "node:timers/promises";
import VOTClient from "@vot.js/node/client";
import { availableLangs, availableTTS } from "@vot.js/shared/consts";

const [id, seconds, output, mode = "standard", requestLang = "auto", responseLang = "ru"] = process.argv.slice(2);
const deadline = AbortSignal.timeout(180_000);
const maxBytes = 256 * 1024 * 1024;
const duration = Number(seconds);
let authRejected = false;

try {
  if (!/^[\w-]{11}$/.test(id ?? "") || !output || !Number.isFinite(duration) || duration < 0 || duration > 14400) {
    throw new Error("invalid-video");
  }
  const lively = mode === "live";
  if ((!lively && mode !== "standard") || !availableLangs.includes(requestLang) ||
      !availableTTS.includes(responseLang) || requestLang === responseLang ||
      (lively && responseLang !== "ru")) {
    throw new Error("invalid-language");
  }
  const apiToken = lively ? readFileSync(0, "utf8").trim() : undefined;
  if (lively && !apiToken) throw new Error("sign-in-required");
  const client = new VOTClient({
    apiToken,
    fetchFn: async (url, opts) => {
      const authenticated = new Headers(opts?.headers).has("Authorization");
      const response = await fetch(url, { ...opts, signal: deadline, ...(authenticated && { redirect: "error" }) });
      if (authenticated && (response.status === 401 || response.status === 403)) authRejected = true;
      return response;
    },
  });
  const videoData = {
    host: "youtube",
    videoId: id,
    url: `https://youtu.be/${id}`,
    ...(duration > 0 && { duration }),
  };
  for (let firstRequest = true; ; firstRequest = false) {
    const result = await client.translateVideo({
      videoData,
      requestLang,
      responseLang,
      extraOpts: { firstRequest, useLivelyVoice: lively, forceSourceLang: requestLang !== "auto" },
      shouldSendFailedAudio: false,
    });
    if (result.status === 6) throw new Error("audio-required");
    if (result.translated && result.status === 1) {
      const url = new URL(result.url);
      if (url.protocol !== "https:" || url.username || url.password) throw new Error("bad-url");
      const response = await fetch(url, { signal: deadline, redirect: "error" });
      if (!response.ok || !response.body || Number(response.headers.get("content-length")) > maxBytes) {
        throw new Error("audio-download");
      }
      let total = 0;
      const limit = new Transform({
        transform(chunk, _, done) {
          total += chunk.length;
          if (total > maxBytes) done(new Error("audio-size"));
          else done(null, chunk);
        },
      });
      await pipeline(Readable.fromWeb(response.body), limit, createWriteStream(output, { flags: "wx" }), { signal: deadline });
      if (total === 0) throw new Error("audio-empty");
      break;
    }
    await delay(Math.min(20, Math.max(5, result.remainingTime || 5)) * 1000, undefined, { signal: deadline });
  }
} catch (error) {
  const code = error.message === "audio-required" ? 2 : deadline.aborted ? 3 :
    authRejected || error.message === "sign-in-required" || /Yandex auth required/i.test(error.message) ? 4 : 1;
  process.stderr.write(`VOT request failed (code ${code})\n`);
  process.exitCode = code;
}
