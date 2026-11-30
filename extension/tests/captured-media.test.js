import test from "node:test";
import assert from "node:assert/strict";
import { capturedYoutube, completeMediaUrl } from "../captured-media.js";

const now = Date.now();
const stream = (itag,mime,cpn="player-one") => ({url:`https://rr1.googlevideo.com/videoplayback?itag=${itag}&mime=${encodeURIComponent(mime)}&cpn=${cpn}&clen=1000&range=0-999&expire=${Math.ceil(now/1000)+600}&sparams=itag,mime,expire`,kind:"file",contentType:mime,seenAt:now});
test("live YouTube pairs actual playback audio and video, strips only unsigned ranges and deduplicates segments", () => {
  const video=stream(137,"video/mp4"),audio=stream(140,"audio/mp4");
  const result=capturedYoutube([video,audio,video],now);
  assert.equal(result.formats.length,2);
  assert.equal(result.formats[0].height,1080);
  assert.equal(result.formats[0].size,2000);
  assert.equal(new URL(result.formats[0].url).searchParams.has("range"),false);
  assert.equal(new URL(result.formats[0].audio_url).searchParams.get("itag"),"140");
  assert.equal(result.formats[1].audio_only,true);
});
test("different players, expired links, spoof hosts and signed partial responses cannot become a merged download", () => {
  assert.equal(capturedYoutube([stream(137,"video/mp4"),stream(140,"audio/mp4","other-player")],now).formats.filter(x=>!x.audio_only).length,0);
  assert.equal(capturedYoutube([{...stream(140,"audio/mp4"),seenAt:now-700000}],now).formats.length,0);
  assert.equal(capturedYoutube([{...stream(140,"audio/mp4"),url:stream(140,"audio/mp4").url.replace("rr1.googlevideo.com","googlevideo.com.evil.test")}],now).formats.length,0);
  assert.equal(completeMediaUrl(stream(137,"video/mp4").url.replace("sparams=itag","sparams=range,itag")),null);
});
