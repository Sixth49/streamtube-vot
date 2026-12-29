import { randomUUID } from "node:crypto";
import { config } from "@vot.js/shared";

const maxAudio = 256 * 1024 * 1024;
const maxPlaylist = 8 * 1024 * 1024;

// Each URL must be a media handle from the same private Stream Tube proxy.
function handle(value, root, kind) {
  const url = new URL(value);
  const match = /^\/([0-9a-f]{48})\/(s\/\d+|h\/\d+\.m3u8|p\/\d+\.[a-z0-9]{1,8})$/.exec(url.pathname);
  if (!match || url.protocol !== "http:" || url.hostname !== "127.0.0.1" || !url.port ||
      url.username || url.password || url.hash || !kind.includes(match[2][0]) ||
      (root && root !== url.origin + "/" + match[1])) throw new Error("invalid-source");
  return { url, root: url.origin + "/" + match[1], hls: match[2][0] === "h" };
}

async function* read(url, signal, limit) {
  const res = await fetch(url, { signal, redirect: "error", credentials: "omit" });
  if (!res.ok || !res.body || Number(res.headers.get("content-length")) > limit) throw new Error("media");
  let bytes = 0;
  for await (const part of res.body) {
    bytes += part.byteLength;
    if (bytes > limit) throw new Error("size");
    if (part.byteLength) yield part;
  }
  if (!bytes) throw new Error("empty");
}

async function playlist(url, signal) {
  const buffers = [];
  for await (const part of read(url, signal, maxPlaylist)) buffers.push(part);
  const text = Buffer.concat(buffers).toString("utf8");
  if (!text.startsWith("#EXTM3U")) throw new Error("playlist");
  return text.split(/\r?\n/).map(line => line.trim());
}

async function* original(source, signal) {
  const { url, root, hls } = handle(source, null, "sh");
  if (!hls) {
    yield* read(url, signal, maxAudio);
    return;
  }
  const master = await playlist(url, signal);
  const rendition = master.find(line => line.startsWith("#EXT-X-MEDIA:") &&
    /[:,]TYPE=AUDIO(?:,|$)/.test(line) && line.includes('URI="'));
  const uri = line => line?.match(/[:,]URI="([^"]+)"/)?.[1];
  const media = await playlist(handle(uri(rendition), root, "h").url, signal);
  if (!media.includes("#EXT-X-ENDLIST") ||
      media.some(l => /^#EXT-X-(?:KEY|BYTERANGE|STREAM-INF):/.test(l) || l.includes("BYTERANGE="))) {
    throw new Error("unsupported-playlist");
  }
  const segments = media.filter(l => l && (!l.startsWith("#") || l.startsWith("#EXT-X-MAP:")))
    .map(l => handle(l.startsWith("#") ? uri(l) : l, root, "p").url);
  if (!segments.length || segments.length > 12000) throw new Error("segment-count");
  // Bounded readahead, preserving order and the fMP4 initialization segment.
  const pending = [];
  const get = async url => {
    const buffers = [];
    for await (const part of read(url, signal, 8 << 20)) buffers.push(part);
    return Buffer.concat(buffers);
  };
  for (const segment of segments) {
    pending.push(get(segment).catch(() => null));
    if (pending.length >= 4) yield await pending.shift();
  }
  for (const item of pending) yield await item;
}

async function* chunks(source, signal) {
  let total = 0, size = 0;
  const buffers = [];
  try {
    for await (const part of original(source, signal)) {
      if (!part || (total += part.length) > maxAudio) throw new Error("media");
      if (size >= config.minChunkSize) {
        yield { audioFile: Buffer.concat(buffers), last: false };
        buffers.length = 0;
        size = 0;
      }
      buffers.push(part);
      size += part.length;
    }
    if (!size) throw new Error("empty");
    yield { audioFile: Buffer.concat(buffers), last: true };
  } catch {
    throw new Error("audio-source");
  }
}

export async function uploadOriginal(provider, videoUrl, translationId, source, signal) {
  if (!translationId) throw new Error("audio-upload");
  const fileId = "streamtube-" + randomUUID();
  let index = 0;
  for await (const { audioFile, last } of chunks(source, signal)) {
    signal.throwIfAborted();
    try {
      const ack = await provider.requestVtransAudio(videoUrl, translationId,
        { audioFile, chunkId: index },
        { audioPartsLength: last ? index + 1 : 0, fileId, version: 1 });
      if (process.env.VOT_TEST_PUBLIC_VIDEO) console.error("Part", index, audioFile.length, "status", ack.status);
      if (ack.status !== 1 && ack.status !== 2) throw new Error("upload-rejected");
    } catch {
      throw new Error("audio-upload");
    }
    index++;
  }
  return index;
}
