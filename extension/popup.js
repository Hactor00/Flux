import { getBrowserApi, isGecko, nativeAllowed } from "./browser-api.js";
const api = getBrowserApi();
import { localize, t } from "./i18n.js";
import { isProviderUrl, isCollectionUrl, mediaKind } from "./shared.js";
import { compareVersions } from "./release-update.js";
import { initializeTheme } from "./ui-theme.js";

let links = [];

let currentTab;
let desktopVersion;
let releaseVersion;
let legacyDesktop = false;
function empty(title, description) {
  const node = document.createElement("div");
  node.className = "empty";
  const heading = document.createElement("strong"),
    body = document.createElement("p");
  heading.textContent = t(title);
  body.textContent = t(description);
  node.append(heading, body);
  return node;
}
function selectTab(tab) {
  for (const button of document.querySelectorAll('[role="tab"]')) {
    const selected = button === tab;
    button.setAttribute("aria-selected", String(selected));
    button.tabIndex = selected ? 0 : -1;
    document.getElementById(button.getAttribute("aria-controls")).hidden =
      !selected;
  }
}
function updateSelection() {
  document.getElementById("download-links").disabled = !document.querySelector(
    "#links input:checked",
  );
}
function renderUpdate() {
  const extensionLink = document.querySelector("#update-notice a");
  const id = api.runtime.id;
  extensionLink.href = id === "okimieponfbegjhmfdnnefnddofooipk"
    ? "https://chromewebstore.google.com/detail/flux-download-manager/okimieponfbegjhmfdnnefnddofooipk"
    : id === "firefox@fluxdownload.org"
      ? "https://addons.mozilla.org/firefox/addon/flux-download-manager/"
      : "https://github.com/Hactor00/Flux/releases/latest";
  const extensionOld =
    compareVersions(releaseVersion, api.runtime.getManifest().version) === 1;
  const desktopOld =
    compareVersions(releaseVersion, desktopVersion) === 1 ||
    (legacyDesktop &&
      compareVersions(releaseVersion, "2.4.2") !== null &&
      compareVersions(releaseVersion, "2.4.2") >= 0);
  document.getElementById("update-notice").hidden =
    !extensionOld && !desktopOld;
  document.getElementById("update-title").textContent =
    `${t("updateAvailable")} ${releaseVersion || ""}`;
  document.getElementById("update-help").textContent = [
    extensionOld ? t("extensionUpdateHelp") : "",
    desktopOld ? t("desktopUpdateHelp") : "",
  ]
    .filter(Boolean)
    .join(" ");
}

async function send(message) {
  const response = await api.runtime.sendMessage(message);
  if (!response?.ok) throw new Error(response?.error || t("action_failed"));
  return response.result;
}

function item(name, detail, action) {
  const row = document.createElement("div");
  row.className = "item";

  const body = document.createElement("div");
  const label = document.createElement("strong");
  label.textContent = name;
  label.title = name;

  const small = document.createElement("small");
  small.textContent = detail;
  body.append(label, small);
  row.append(body);

  if (action) {
    const button = document.createElement("button");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-width", "1.7");
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS(svg.namespaceURI, "path");
    path.setAttribute("d", "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5");
    svg.append(path);
    button.append(svg);
    button.setAttribute("aria-label", t("start"));
    button.addEventListener("click", async () => {
      button.disabled = true;
      try {
        await action();
        document.getElementById("message").textContent = t("sentToDesktop");
      } catch (error) {
        document.getElementById("message").textContent = error.message;
      } finally {
        button.disabled = false;
      }
    });
    row.append(button);
  }

  return row;
}

function renderResolved(resolved, tab, parent) {
  const card = document.createElement("section");
  card.className = "media-choice";
  const title = document.createElement("strong"); title.textContent = resolved.title || tab.title;
  const quality = document.createElement("select"); quality.setAttribute("aria-label",t("quality"));
  for (const [index,format] of resolved.formats.entries())
    quality.add(new Option([format.audio_only ? t("audioTrack") : format.height ? `${format.height}p` : t("automatic"),format.container?.toUpperCase(),format.size ? `${(format.size/1048576).toFixed(1)} MB` : ""].filter(Boolean).join(" · "),String(index)));
  const output = document.createElement("select"); output.setAttribute("aria-label",t("container"));
  for (const format of ["mp4","mkv","mp3","m4a","opus","mka"]) output.add(new Option(format.toUpperCase(),format));
  const audio = document.createElement("select"); audio.setAttribute("aria-label",t("audioTrack"));
  audio.add(new Option(t("originalAudio"),""));
  for (const [index,track] of (resolved.audio_tracks || []).entries()) audio.add(new Option([track.language,track.codec,track.bitrate ? `${Math.round(track.bitrate)} kb/s` : track.id].filter(Boolean).join(" · "),String(index)));
  function update() {
    const format = resolved.formats[Number(quality.value)];
    for (const option of output.options) option.disabled = format.audio_only && ["mp4","mkv"].includes(option.value);
    if (format.audio_only && ["mp4","mkv"].includes(output.value)) output.value = "mp3";
    audio.hidden = format.audio_only || !resolved.audio_tracks?.length;
  }
  quality.addEventListener("change",update); update();
  const start = document.createElement("button"); start.className = "primary"; start.textContent = t("start");
  start.addEventListener("click",async () => {
    start.disabled = true;
    try {
      const format = resolved.formats[Number(quality.value)];
      const track = audio.value === "" ? null : resolved.audio_tracks?.[Number(audio.value)];
      const container = output.value;
      const audioOnly = ["mp3","m4a","opus","mka"].includes(container);
      await send({type:"enqueue",url:audioOnly ? track?.url || format.audio_url || format.url : format.url,
        options:{tabId:tab.id,referer:tab.url,filename:`${resolved.title || tab.title}.${container}`,nativeManifest:!!resolved.native_manifest,
          media:{kind:format.kind || "file",container,video_stream:audioOnly ? null : format.video_stream ?? null,audio_stream:track?.index ?? format.audio_stream ?? null,audio_url:audioOnly ? null : track?.url || format.audio_url || null,
            provider:resolved.captured ? null : {url:tab.url,format_id:format.id,audio_format_id:track?.id || null,height:format.height},
            manifest_video_id:audioOnly ? null : format.manifest_video_id || null, manifest_audio_id:track?.manifest_id || format.manifest_audio_id || null}}});
      document.getElementById("message").textContent = t("sentToDesktop");
    } catch (error) { document.getElementById("message").textContent = error.message; }
    finally { start.disabled = false; }
  });
  card.append(title,quality,output,audio,start); parent.append(card);
}

async function refresh() {
  const state = await send({ type: "status" });
  desktopVersion = state.desktop_version;
  legacyDesktop = state.connected && state.legacy_desktop;
  document.getElementById("desktop-version").textContent =
    state.connected && desktopVersion ? `Flux ${desktopVersion}` : "";
  document.getElementById("desktop-install-help").hidden = state.connected;
  renderUpdate();

  document.getElementById("dot").classList.toggle("online", state.connected);

  document.getElementById("connection").textContent = t(
    state.connected ? "engine_ready" : "desktopOffline",
  );

  const tasks = document.getElementById("tasks");
  tasks.replaceChildren();

  for (const task of state.tasks || [])
    tasks.append(
      item(
        task.destination.split(/[\\/]/).pop() || task.request.filename,
        t(task.status),
      ),
    );

  for (const entry of state.outbox || [])
    tasks.append(item(entry.input.filename, t("waitingForDesktop")));

  document.getElementById("tasks-count").textContent =
    (state.tasks?.length || 0) + (state.outbox?.length || 0);
  if (!tasks.childElementCount)
    tasks.append(empty("empty_title", "empty_body"));

  if (state.lastTransfer?.error)
    document.getElementById("message").textContent = state.lastTransfer.error;
}
async function renderMedia(candidates, tab, parent) {
  const sources = candidates.filter(
    (candidate) =>
      candidate.kind === "hls" ||
      candidate.kind === "dash" ||
      (candidate.source === "dom" &&
        /^audio\//i.test(candidate.contentType || "")) ||
      (/^video\//i.test(candidate.contentType || "") &&
        !/\.(ts|m4s)(?:\?|$)/i.test(candidate.url) &&
        !/video\/mp2t/i.test(candidate.contentType || "")),
  );
  sources.sort(
    (a, b) =>
      Number(b.kind !== "file") - Number(a.kind !== "file") ||
      b.seenAt - a.seenAt,
  );
  const results = await Promise.allSettled(
    sources.slice(0, 4).map(async (source) => {
      const info = await send({
        type: "inspect",
        url: source.url,
        tabId: tab.id,
        referer: tab.url,
      });
      const tracks = info.streams.filter(stream => stream.codec_type === "audio");
      return {title:tab.title,captured:true,formats:info.streams.filter(stream => ["video","audio"].includes(stream.codec_type)).map(stream => ({
        id:String(stream.index),url:source.url,kind:source.kind,container:stream.codec_type === "audio" ? "mka" : "mp4",
        height:stream.height,fps:stream.fps,codec:stream.codec_name,audio_only:stream.codec_type === "audio",
        video_stream:stream.codec_type === "video" ? stream.index : null,
        audio_stream:stream.codec_type === "audio" ? stream.index : tracks[0]?.index ?? null,
      })),audio_tracks:tracks.map(track => ({id:String(track.index),url:source.url,index:track.index,language:track.language,codec:track.codec_name}))};
    }),
  );
  const variants = results.filter(result => result.status === "fulfilled" && result.value.formats.length);
  for (const result of variants) renderResolved(result.value,tab,parent);
  const failure = results.find((result) => result.status === "rejected");
  if (!variants.length && failure)
    document.getElementById("message").textContent = failure.reason.message;
}

function renderLinks() {
  const pattern = document.getElementById("filter").value.trim();

  const escaped = pattern
    .replace(/[.+^${}()|[\]\\]/g, "\\$&")
    .replace(/\*/g, ".*")
    .replace(/\?/g, ".");

  const matcher = new RegExp(escaped, "i");

  const parent = document.getElementById("links");
  parent.replaceChildren();

  for (const url of links.filter((url) => matcher.test(url))) {
    const row = item(url, new URL(url).hostname);
    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.checked =
      !!mediaKind(url) ||
      isProviderUrl(url) ||
      /\.(zip|7z|rar|exe|msi|apk|iso|pdf|epub|dmg|deb|rpm)(?:[?#]|$)/i.test(
        url,
      );
    checkbox.value = url;
    checkbox.setAttribute("aria-label", url);
    checkbox.addEventListener("change", updateSelection);
    row.prepend(checkbox);
    parent.append(row);
  }
  if (!parent.childElementCount)
    parent.append(empty("no_results", "search_hint"));
  document.getElementById("links-count").textContent = links.length;
  updateSelection();
}

await localize();
await initializeTheme();
document.getElementById("extension-version").textContent =
  api.runtime.getManifest().version;
document.getElementById("extension-version").title = t("extension_version");
for (const tab of document.querySelectorAll('[role="tab"]')) {
  tab.addEventListener("click", () => selectTab(tab));
  tab.addEventListener("keydown", (event) => {
    const tabs = [...document.querySelectorAll('[role="tab"]')];
    const direction = document.documentElement.dir === "rtl" ? -1 : 1;
    const step =
      event.key === "ArrowRight"
        ? direction
        : event.key === "ArrowLeft"
          ? -direction
          : 0;
    const target =
      event.key === "Home"
        ? tabs[0]
        : event.key === "End"
          ? tabs.at(-1)
          : step
            ? tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length]
            : null;
    if (target) {
      event.preventDefault();
      selectTab(target);
      target.focus();
    }
  });
}
const hudToggle = document.getElementById("show-media-buttons");
const integrationToggle = document.getElementById("integration-enabled");
integrationToggle.checked = await nativeAllowed(api);
integrationToggle.addEventListener("change", async () => {
  try {
    if (integrationToggle.checked && isGecko(api)) {
      const granted = await api.permissions.request({origins:["http://*/*","https://*/*"]});
      if (!granted) { integrationToggle.checked = false; return; }
      await api.storage.local.set({nativeConsent:true});
    }
    await api.storage.local.set({integrationEnabled:integrationToggle.checked});
    await refresh();
  } catch (error) { integrationToggle.checked = !integrationToggle.checked; document.getElementById("message").textContent = error.message; }
});
const preferences = await api.storage.local.get("showMediaButtons");
hudToggle.checked = preferences.showMediaButtons ?? true;
hudToggle.addEventListener("change", async () => {
  try {
    await api.storage.local.set({ showMediaButtons: hudToggle.checked });
  } catch (error) {
    hudToggle.checked = !hudToggle.checked;
    document.getElementById("message").textContent = error.message;
  }
});

document
  .getElementById("options")
  .addEventListener("click", () => api.runtime.openOptionsPage());

document.getElementById("retry").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  button.disabled = true;
  try {
    await send({ type: "retry" });
    await refresh();
  } catch (error) {
    document.getElementById("message").textContent = error.message;
  } finally {
    button.disabled = false;
  }
});

document.getElementById("add").addEventListener("submit", async (event) => {
  event.preventDefault();
  const button = event.currentTarget.querySelector("button");
  button.disabled = true;

  try {
    await send({
      type: "enqueue",
      url: document.getElementById("url").value,
      options: { tabId: currentTab?.id, referer: currentTab?.url },
    });
    document.getElementById("url").value = "";
    document.getElementById("message").textContent = t("sentToDesktop");
    await refresh();
  } catch (error) {
    document.getElementById("message").textContent = error.message;
  } finally {
    button.disabled = false;
  }
});

document.getElementById("filter").addEventListener("input", renderLinks);

document
  .getElementById("download-links")
  .addEventListener("click", async (event) => {
    event.target.disabled = true;

    try {
      await send({
        type: "enqueue-batch",
        urls: [...document.querySelectorAll("#links input:checked")].map(
          (checkbox) => checkbox.value,
        ),
        tabId: currentTab?.id,
        referer: currentTab?.url,
      });
      document.getElementById("message").textContent = t("sentToDesktop");
    } catch (error) {
      document.getElementById("message").textContent = error.message;
    } finally {
      updateSelection();
    }
  });
document
  .getElementById("download-collection")
  .addEventListener("click", async (event) => {
    event.target.disabled = true;
    document.getElementById("message").textContent = t("inspecting");
    try {
      await send({
        type: "enqueue-collection",
        url: currentTab.url,
        tabId: currentTab.id,
      });
      document.getElementById("message").textContent = t("sentToDesktop");
      await refresh();
    } catch (error) {
      document.getElementById("message").textContent = error.message;
    } finally {
      event.target.disabled = false;
    }
  });

try {
  // Start independently of media inspection, which may need an offline desktop.
  void send({ type: "release-update" })
    .then((version) => {
      releaseVersion = version;
      renderUpdate();
    })
    .catch(() => {});
  await refresh();
  const [tab] = await api.tabs.query({ active: true, currentWindow: true });

  currentTab = tab;
  if (tab?.url) {
    try {
      document.getElementById("current-site").textContent = new URL(
        tab.url,
      ).hostname.replace(/^www\./, "");
    } catch {}
  }

  if (tab) {
    document.getElementById("collection-section").hidden = !isCollectionUrl(
      tab.url,
    );
    try {
      await api.tabs.sendMessage(
        tab.id,
        { type: "capture-links" },
        { frameId: 0 },
      );
    } catch {}
    const stored = await api.storage.session.get(`links:${tab.id}`);
    links = stored[`links:${tab.id}`] || [];
    renderLinks();
    const candidates = await send({ type: "candidates", tabId: tab.id });
    const parent = document.getElementById("media");

    const tabUrl = new URL(tab.url);
    const xFeed = /(^|\.)(x\.com|twitter\.com)$/.test(tabUrl.hostname) && !/\/status\/\d+/.test(tabUrl.pathname);
    if (isProviderUrl(tab.url) && !isCollectionUrl(tab.url) && !xFeed) {
      parent.append(item(tab.title || t("downloadMedia"), t("inspecting")));

      const resolved = await send({
        type: "resolve",
        url: tab.url,
        title:tab.title,
        tabId: tab.id,
      });
      parent.replaceChildren();

      renderResolved(resolved,tab,parent);
    } else {
      await renderMedia(candidates, tab, parent);
      if (!parent.childElementCount)
        parent.append(item(t("noMedia"), t("mediaHint")));
    }

    renderLinks();
  }

  await refresh();
} catch (error) {
  document.getElementById("message").textContent = error.message;
} finally {
  const media = document.getElementById("media");
  document.getElementById("media-count").textContent =
    media.querySelectorAll(".item button,.media-choice button").length;
  if (!media.querySelector("button"))
    media.replaceChildren(empty("noMedia", "mediaHint"));
  if (!document.getElementById("links").childElementCount) renderLinks();
}
