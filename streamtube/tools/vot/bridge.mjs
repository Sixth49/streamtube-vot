import { createWriteStream, readFileSync } from "node:fs";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { setTimeout as delay } from "node:timers/promises";
import VOTClient from "@vot.js/node/client";
import { availableLangs, availableTTS } from "@vot.js/shared/consts";
import { uploadOriginal } from "./upload.mjs";

const [id, seconds, output, mode = "standard", requestLang = "auto", responseLang = "ru"] = process.argv.slice(2);
const allowUpload = process.argv[8] === "upload";
const deadline = AbortSignal.timeout(allowUpload ? 900_000 : 180_000);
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
  const [credential, source] = lively || allowUpload ? readFileSync(0, "utf8").split("\n", 2) : [];
  const apiToken = lively ? credential?.trim() : undefined;
  if (lively && !apiToken) throw new Error("sign-in-required");
  const client = new VOTClient({
    apiToken,
    fetchFn: async (url, opts) => {
      const authenticated = new Headers(opts?.headers).has("Authorization");
      if (new URL(url).origin !== "https://api.browser.yandex.ru") throw new Error("bad-provider");
      const response = await fetch(url, { ...opts, signal: deadline, redirect: "error" });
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
  let sent = false;
  // As in the extension, poll with a normal translate request. The provider
  // rejects firstRequest=false (HTTP 400) after accepting an audio upload.
  for (;;) {
    const result = await client.translateVideo({
      videoData,
      requestLang,
      responseLang,
      extraOpts: { firstRequest: true, useLivelyVoice: lively, forceSourceLang: requestLang !== "auto" },
      shouldSendFailedAudio: false,
    });
    if (process.env.VOT_TEST_PUBLIC_VIDEO) console.error("Translation status", result.status);
    if (result.status === 6) {
      if (!allowUpload) throw new Error("audio-required");
      if (!sent) {
        const parts = await uploadOriginal(client.provider, videoData.url, result.translationId, source, deadline);
        sent = true;
        if (process.env.VOT_TEST_PUBLIC_VIDEO) console.error("Uploaded parts", parts);
      }
    }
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
    error.message === "audio-source" ? 5 : error.message === "audio-upload" ? 6 :
    authRejected || error.message === "sign-in-required" || /Yandex auth required/i.test(error.message) ? 4 : 1;
  process.stderr.write(`VOT request failed (code ${code})\n`);
  process.exitCode = code;
}
