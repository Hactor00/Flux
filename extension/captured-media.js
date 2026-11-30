// Only URLs observed in this tab/frame enter this path. Never invent signed URLs.
export function completeMediaUrl(value) {
  const url = new URL(value);
  if (!/^https?:$/.test(url.protocol) || url.username || url.password) return null;
  if (/(^|\.)googlevideo\.com$/.test(url.hostname)) {
    const signed = new Set((url.searchParams.get("sparams") || "").split(","));
    for (const name of ["range", "rn", "rbuf"]) {
      if (signed.has(name) && url.searchParams.has(name)) return null;
      url.searchParams.delete(name);
    }
    // SABR requires the player's transport protocol, not a plain file request.
    if (url.searchParams.get("sabr") === "1" || url.pathname.includes("/sabr")) return null;
  }
  return url.href;
}

export function capturedYoutube(candidates, now = Date.now()) {
  const heights = { 18:360,22:720,133:240,134:360,135:480,136:720,137:1080,160:144,242:240,243:360,244:480,247:720,248:1080,264:1440,266:2160,271:1440,272:2160,278:144,298:720,299:1080,302:720,303:1080,308:1440,313:2160,315:2160,394:144,395:240,396:360,397:480,398:720,399:1080,400:1440,401:2160 };
  const streams = new Map();
  for (const candidate of [...candidates].sort((a,b) => b.seenAt - a.seenAt)) {
    try {
      const url = new URL(candidate.url);
      if (!/(^|\.)googlevideo\.com$/.test(url.hostname) || !url.pathname.endsWith("/videoplayback") || now-candidate.seenAt > 600000) continue;
      const expiry = Number(url.searchParams.get("expire"));
      if (expiry && expiry*1000 < now+30000) continue;
      const full = completeMediaUrl(candidate.url);
      const mime = url.searchParams.get("mime") || candidate.contentType || "";
      const id = url.searchParams.get("itag");
      const group = url.searchParams.get("cpn") || url.searchParams.get("id");
      if (!full || !id || !group || !/^(audio|video)\//.test(mime)) continue;
      const key = `${group}:${id}`;
      if (streams.has(key)) continue;
      const audio = /^audio\//.test(mime);
      const progressive = ["18","22"].includes(id);
      streams.set(key, { id, group, url:full, height:audio ? null : heights[id] || null,
        audio_only:audio, audio_codec:audio || progressive ? "unknown" : "none",
        codec:mime.includes("webm") ? "webm" : "mp4", container:audio ? "mka" : "mp4",
        size:Number(url.searchParams.get("clen")) || null, audio_url:null,
        progressive, seenAt:candidate.seenAt });
    } catch { /* Malformed or unsupported observations are ignored. */ }
  }
  const values = [...streams.values()];
  const audio = values.filter(x => x.audio_only);
  const video = values.filter(x => !x.audio_only).flatMap(x => {
    const pair = audio.find(a => a.group === x.group && a.codec === x.codec) || audio.find(a => a.group === x.group);
    if (!pair && !x.progressive) return [];
    return [{ ...x, audio_url:pair && !x.progressive ? pair.url : null,
      size:x.size && (pair?.size || x.progressive) ? x.size+(x.progressive ? 0 : pair.size) : null }];
  }).sort((a,b) => (b.height || 0)-(a.height || 0));
  return { formats:[...video,...audio], audio_tracks:audio.map(x => ({ ...x, bitrate:null,language:null })) };
}
