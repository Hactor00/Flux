import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { JSDOM } from "jsdom";

test("captured browser audio exports send only the audio URL and retain store update routing", async () => {
  const dom = new JSDOM(await readFile(new URL("../popup.html",import.meta.url),"utf8"));
  globalThis.document = dom.window.document;
  globalThis.Option = dom.window.Option;
  const words = JSON.parse(await readFile(new URL("../locales/en-US.json",import.meta.url),"utf8"));
  const sent = [];
  const resolved = {title:"Selected video",captured:true,formats:[{id:"137",url:"https://media.example/video",audio_url:"https://media.example/audio",height:1080,container:"mp4",audio_only:false}],audio_tracks:[{id:"251",url:"https://media.example/audio",codec:"opus"}]};
  globalThis.chrome = {
    runtime:{id:"okimieponfbegjhmfdnnefnddofooipk",getManifest:()=>({version:"3.0.0"}),async sendMessage(message) {
      sent.push(message);
      return {ok:true,result:message.type === "dictionary" ? words : message.type === "status" ? {connected:true,desktop_version:"3.0.0",tasks:[]} : message.type === "candidates" ? [] : message.type === "resolve" ? resolved : message.type === "release-update" ? "3.0.1" : {}};
    }},
    i18n:{getMessage:()=>"",getUILanguage:()=>"en-US"},
    storage:{local:{async get(){return{}},async set(){}},session:{async get(){return{}}}},
    tabs:{async query(){return[{id:1,url:"https://www.youtube.com/watch?v=test",title:"Selected video"}]},async sendMessage(){}},
  };
  try {
    await import("../popup.js");
    const output = document.querySelectorAll(".media-choice select")[1];
    assert.deepEqual([...output.options].map(option=>option.value),["mp4","mkv","mp3","m4a","opus","mka"]);
    output.value="opus";
    document.querySelector(".media-choice button").click();
    await new Promise(resolve=>setTimeout(resolve,0));
    const input = sent.find(message=>message.type === "enqueue");
    assert.equal(input.url,"https://media.example/audio");
    assert.equal(input.options.media.container,"opus");
    assert.equal(input.options.media.audio_url,null);
    assert.equal(input.options.media.provider,null);
    resolved.captured=false;
    document.querySelectorAll(".media-choice select")[2].value="0";
    document.querySelector(".media-choice button").click();
    await new Promise(resolve=>setTimeout(resolve,0));
    const provider = sent.filter(message=>message.type === "enqueue").at(-1).options.media.provider;
    assert.equal(provider.format_id,"137");
    assert.equal(provider.audio_format_id,"251");
    assert.match(document.querySelector("#update-notice a").href,/chromewebstore\.google\.com/);
  } finally {
    dom.window.close();
    delete globalThis.document; delete globalThis.Option; delete globalThis.chrome;
  }
});
