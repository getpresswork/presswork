"use strict";

const LATEST = "https://api.github.com/repos/getpresswork/presswork/releases/latest";

function assetUrl(assets, suffix) {
  const pattern = /^presswork-v[^-]+-/;
  const asset = assets.find((a) => pattern.test(a.name) && a.name.endsWith(`-${suffix}`));
  return asset ? asset.browser_download_url : null;
}

function suggestion(userAgent) {
  if (/Android|iPhone|iPad|iPod/.test(userAgent)) {
    return null;
  }
  if (/Windows/.test(userAgent)) {
    return { label: "Download for Windows", suffix: "x86_64-pc-windows-msvc.msi" };
  }
  if (/Macintosh|Mac OS X/.test(userAgent)) {
    return { label: "Download for macOS (Apple silicon)", suffix: "aarch64-apple-darwin.dmg" };
  }
  if (/Linux/.test(userAgent)) {
    return /aarch64|arm64/i.test(userAgent)
      ? { label: "Download for Linux (Arm)", suffix: "aarch64-unknown-linux-gnu.AppImage" }
      : { label: "Download for Linux", suffix: "x86_64-unknown-linux-gnu.AppImage" };
  }
  return null;
}

async function showDownloads() {
  const response = await fetch(LATEST, { headers: { Accept: "application/vnd.github+json" } });
  if (!response.ok) {
    return;
  }
  const release = await response.json();
  for (const link of document.querySelectorAll("a[data-asset]")) {
    const url = assetUrl(release.assets, link.dataset.asset);
    if (url) {
      link.href = url;
    }
  }
  const version = document.getElementById("download-version");
  if (version) {
    version.textContent = `Newest version: ${release.tag_name.replace(/^v/, "")}`;
    version.hidden = false;
  }
  const choice = suggestion(navigator.userAgent);
  const button = document.getElementById("download-for-you");
  const url = choice && assetUrl(release.assets, choice.suffix);
  if (button && url) {
    button.href = url;
    button.textContent = choice.label;
    button.hidden = false;
  }
}

if (typeof module !== "undefined") {
  module.exports = { assetUrl, suggestion };
} else {
  showDownloads().catch(() => {});
}
