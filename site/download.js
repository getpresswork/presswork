"use strict";

const RELEASES = "https://api.github.com/repos/getpresswork/presswork/releases?per_page=10";

function assetUrl(assets, suffix) {
  const pattern = /^presswork-v[^-]+-/;
  const asset = assets.find((a) => pattern.test(a.name) && a.name.endsWith(`-${suffix}`));
  return asset ? asset.browser_download_url : null;
}

function published(releases) {
  return releases.filter((release) => /^v\d/.test(release.tag_name) && release.assets.length > 0);
}

function newest(releases) {
  return published(releases)[0] ?? null;
}

// The packages for macOS come later than the others. Until then, the link goes to the release before.
function newestUrl(releases, suffix) {
  for (const release of published(releases)) {
    const url = assetUrl(release.assets, suffix);
    if (url) {
      return url;
    }
  }
  return null;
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
  const response = await fetch(RELEASES, { headers: { Accept: "application/vnd.github+json" } });
  if (!response.ok) {
    return;
  }
  const releases = await response.json();
  const release = newest(releases);
  if (!release) {
    return;
  }
  for (const link of document.querySelectorAll("a[data-asset]")) {
    const url = newestUrl(releases, link.dataset.asset);
    if (url) {
      link.href = url;
    }
  }
  const version = document.getElementById("download-version");
  if (version) {
    version.textContent = `The newest version is ${release.tag_name.replace(/^v/, "")}.`;
    version.hidden = false;
  }
  const choice = suggestion(navigator.userAgent);
  const button = document.getElementById("download-for-you");
  const url = choice && newestUrl(releases, choice.suffix);
  if (button && url) {
    button.href = url;
    button.textContent = choice.label;
    button.hidden = false;
  }
}

if (typeof module !== "undefined") {
  module.exports = { assetUrl, newest, newestUrl, suggestion };
} else {
  showDownloads().catch(() => {});
}
