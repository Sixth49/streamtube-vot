import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { YandexSessionResponse, VideoTranslationRequest, VideoTranslationResponse,
  VideoTranslationAudioRequest, VideoTranslationAudioResponse } from "@vot.js/shared/protos";

const root = "http://127.0.0.1:8888/" + "a".repeat(48);
const scenario = process.argv[2];
if (!scenario) {
  for (const name of ["off", "ready", "foreign", "mixed", "failed", "chunks", "repeat"]) {
    const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url), name], {
      input: "\n" + root + (name === "chunks" ? "/s/1" : "/h/1.m3u8?max=0"),
      encoding: "utf8", timeout: 25000,
    });
    assert.equal(r.status, 0, name + " " + r.stderr);
  }
  console.log("Upload consent, cached response, playlist isolation, upload failure, chunks and repeated requests passed.");
} else {
  const dir = mkdtempSync(join(tmpdir(), "streamtube-check-"));
  const dest = join(dir, "en.audio");
  let polls = 0, reads = 0;
  const puts = [];
  const response = (type, data) => new Response(type.encode(type.fromPartial(data)).finish());
  const large = Buffer.alloc(6 << 20, 42);
  globalThis.fetch = async (value, opts) => {
    const url = new URL(value);
    assert.equal(opts.redirect, "error");
    if (url.href === "https://example.org/result") return new Response("translated");
    if (url.href.startsWith(root + "/")) {
      assert.ok(polls);
      assert.ok(!opts.headers);
      reads++;
      const path = url.href.slice(root.length);
      if (path === "/s/1") return new Response(new ReadableStream({ start(c) {
        c.enqueue(large); c.enqueue(Buffer.from("end")); c.close();
      }}));
      if (path === "/h/1.m3u8?max=0") {
        const host = scenario === "foreign" ? root.replace(":8888", ":9999") : root;
        const audio = scenario === "mixed" ? "" : '#EXT-X-MEDIA:TYPE=AUDIO,URI="' + host + '/h/2.m3u8"';
        return new Response('#EXTM3U\n' + audio + '\n#EXT-X-STREAM-INF:BANDWIDTH=32\n' + root + '/h/3.m3u8');
      }
      if (path === "/h/2.m3u8") return new Response('#EXTM3U\n#EXT-X-MAP:URI="' +
        root + '/p/1.mp4"\n' + root + '/p/2.m4s\n#EXT-X-ENDLIST');
      if (path === "/p/1.mp4") return new Response("init");
      if (path === "/p/2.m4s") return new Response("audio");
      throw new Error("unexpected media");
    }
    assert.equal(url.origin, "https://api.browser.yandex.ru");
    if (url.pathname === "/session/create") return response(YandexSessionResponse, {secretKey:"test", expires:60});
    const body = new Uint8Array(await opts.body.arrayBuffer());
    if (url.pathname === "/video-translation/audio") {
      assert.equal(opts.method, "PUT");
      const data = VideoTranslationAudioRequest.decode(body);
      assert.equal(data.translationId, "job");
      assert.equal(data.url, "https://youtu.be/testVideo01");
      puts.push(data.partialAudioInfo);
      return response(VideoTranslationAudioResponse, {status: scenario === "failed" ? 0 : data.partialAudioInfo.audioPartsLength ? 2 : 1});
    }
    assert.equal(url.pathname, "/video-translation/translate");
    const request = VideoTranslationRequest.decode(body);
    assert.equal(request.firstRequest, true);
    assert.equal(request.responseLanguage, "en");
    polls++;
    const done = scenario === "ready" || polls > (scenario === "repeat" ? 2 : 1);
    return response(VideoTranslationResponse, {status:done ? 1 : 6, translationId:"job",
      url:done ? "https://example.org/result" : ""});
  };
  try {
    process.argv.splice(2, 1, "testVideo01", "30", dest, "standard", "auto", "en");
    if (scenario !== "off") process.argv.push("upload");
    await import("./dist/streamtube-vot.mjs");
    const expected = {off:2, foreign:5, mixed:5, failed:6}[scenario] ?? 0;
    assert.equal(process.exitCode ?? 0, expected);
    process.exitCode = 0;
    assert.equal(reads, {off:0, ready:0, mixed:1, foreign:1, chunks:1}[scenario] ?? 4);
    assert.equal(puts.length, {chunks:2, repeat:1, failed:1}[scenario] ?? 0);
    if (!expected) assert.equal(readFileSync(dest,"utf8"), "translated");
    if (scenario === "repeat") {
      assert.equal(polls, 3);
      assert.equal(Buffer.from(puts[0].audioBuffer.audioFile).toString(), "initaudio");
    }
    if (scenario === "chunks") {
      assert.equal(puts[0].fileId, puts[1].fileId);
      assert.deepEqual(puts.map(p => [p.audioBuffer.chunkId, p.audioPartsLength]), [[0,0],[1,2]]);
      assert.deepEqual(Buffer.concat(puts.map(p => p.audioBuffer.audioFile)), Buffer.concat([large, Buffer.from("end")]));
    }
  } finally {
    rmSync(dir, {recursive:true, force:true});
  }
}
