const assert = require("node:assert/strict");
const path = require("node:path");
const { assetUrl, newest, newestUrl, suggestion } = require(path.join(__dirname, "../../site/download.js"));

const names = [
  "presswork-server-v0.4.0-x86_64-unknown-linux-gnu.tar.gz",
  "presswork-v0.4.0-x86_64-unknown-linux-gnu.tar.gz",
  "presswork-v0.4.0-x86_64-pc-windows-msvc.msi",
  "presswork-v0.4.0-aarch64-apple-darwin.dmg",
  "SHA256SUMS",
];
const assets = names.map((name) => ({ name, browser_download_url: `https://example.test/${name}` }));

assert.equal(
  assetUrl(assets, "x86_64-pc-windows-msvc.msi"),
  "https://example.test/presswork-v0.4.0-x86_64-pc-windows-msvc.msi",
);
assert.equal(
  assetUrl(assets, "x86_64-unknown-linux-gnu.tar.gz"),
  "https://example.test/presswork-v0.4.0-x86_64-unknown-linux-gnu.tar.gz",
  "the server archive is not the desktop archive",
);
assert.equal(assetUrl(assets, "aarch64-pc-windows-msvc.msi"), null);

assert.equal(
  newest([
    { tag_name: "v0.5.0", prerelease: true, assets: [] },
    { tag_name: "v0.4.5", prerelease: true, assets },
    { tag_name: "v0.4.4", prerelease: true, assets },
  ]).tag_name,
  "v0.4.5",
  "a release with files counts, also when it is a pre-release",
);
assert.equal(newest([]), null);

const withoutMac = assets.filter(({ name }) => !name.includes("apple")).map(({ name }) => ({
  name: name.replace("v0.4.0", "v0.4.1"),
  browser_download_url: name.replace("v0.4.0", "v0.4.1"),
}));
const releases = [{ tag_name: "v0.4.1", assets: withoutMac }, { tag_name: "v0.4.0", assets }];
assert.equal(
  newestUrl(releases, "x86_64-pc-windows-msvc.msi"),
  "presswork-v0.4.1-x86_64-pc-windows-msvc.msi",
);
assert.equal(
  newestUrl(releases, "aarch64-apple-darwin.dmg"),
  "https://example.test/presswork-v0.4.0-aarch64-apple-darwin.dmg",
  "until the new release has the files for macOS, the link goes to the release before",
);
assert.equal(newestUrl(releases, "aarch64-pc-windows-msvc.msi"), null);

const windows = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
const linux = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
const linuxArm = "Mozilla/5.0 (X11; Linux aarch64; rv:140.0) Gecko/20100101 Firefox/140.0";
const android = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36";
const iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

assert.deepEqual(suggestion(windows), { label: "Download for Windows", suffix: "x86_64-pc-windows-msvc.msi" });
assert.deepEqual(suggestion(mac), { label: "Download for macOS (Apple silicon)", suffix: "aarch64-apple-darwin.dmg" });
assert.deepEqual(suggestion(linux), { label: "Download for Linux", suffix: "x86_64-unknown-linux-gnu.AppImage" });
assert.deepEqual(suggestion(linuxArm), { label: "Download for Linux (Arm)", suffix: "aarch64-unknown-linux-gnu.AppImage" });
assert.equal(suggestion(android), null, "a phone gets no suggestion");
assert.equal(suggestion(iphone), null, "a phone gets no suggestion");

const fs = require("node:fs");
const release = [
  "presswork-v0.4.0-aarch64-apple-darwin.dmg",
  "presswork-v0.4.0-aarch64-apple-darwin.tar.gz",
  "presswork-v0.4.0-aarch64-pc-windows-msvc.msi",
  "presswork-v0.4.0-aarch64-pc-windows-msvc.zip",
  "presswork-v0.4.0-aarch64-unknown-linux-gnu.AppImage",
  "presswork-v0.4.0-aarch64-unknown-linux-gnu.deb",
  "presswork-v0.4.0-aarch64-unknown-linux-gnu.rpm",
  "presswork-v0.4.0-aarch64-unknown-linux-gnu.tar.gz",
  "presswork-v0.4.0-x86_64-apple-darwin.dmg",
  "presswork-v0.4.0-x86_64-apple-darwin.tar.gz",
  "presswork-v0.4.0-x86_64-pc-windows-msvc.msi",
  "presswork-v0.4.0-x86_64-pc-windows-msvc.zip",
  "presswork-v0.4.0-x86_64-unknown-linux-gnu.AppImage",
  "presswork-v0.4.0-x86_64-unknown-linux-gnu.deb",
  "presswork-v0.4.0-x86_64-unknown-linux-gnu.rpm",
  "presswork-v0.4.0-x86_64-unknown-linux-gnu.tar.gz",
].map((name) => ({ name, browser_download_url: name }));
const page = fs.readFileSync(path.join(__dirname, "../../site/index.html"), "utf8");
const wanted = [...page.matchAll(/data-asset="([^"]+)"/g)].map((m) => m[1]);
assert.equal(wanted.length, release.length, "each desktop file has a link");
for (const suffix of wanted) {
  assert.notEqual(assetUrl(release, suffix), null, `the release has a file for ${suffix}`);
}
for (const agent of [windows, mac, linux, linuxArm]) {
  assert.notEqual(assetUrl(release, suggestion(agent).suffix), null);
}

console.log("All download tests passed.");
