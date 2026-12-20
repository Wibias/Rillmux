import { pathToFileURL } from "node:url";
import { bundledTag } from "./streamlink-version.mjs";

const marker = "<!-- rillmux:streamlink-update -->";
const upstream = "streamlink/windows-builds";

function parts(tag) {
  if (!/^\d+\.\d+\.\d+-\d+$/.test(tag)) throw new Error("Unexpected Windows release tag");
  return tag.split(/[.-]/).map(Number);
}

export async function checkUpdate(api, repo, current = bundledTag) {
  const release = await api(`repos/${upstream}/releases/latest`);
  const tag = release.tag_name;
  const pinned = parts(current);
  const latest = parts(tag);
  const difference = latest.findIndex((value, i) => value !== pinned[i]);
  console.log(`Streamlink Windows: bundled ${current}, upstream ${tag}`);
  if (difference < 0 || latest[difference] < pinned[difference]) return;

  const name = release.assets.find(({ name }) =>
    name.startsWith(`streamlink-${tag}-`) && /^streamlink-[\d.-]+-py\d+-x86_64\.zip$/.test(name)
  )?.name;
  if (!name) throw new Error("Missing portable Windows x64 archive");

  const issues = `repos/${repo}/issues`;
  const title = `Update bundled Streamlink to ${tag}`;
  const body = [
    marker,
    `Rillmux currently bundles ${current}. [Windows build ${tag}](https://github.com/${upstream}/releases/tag/${tag}) is available.`,
    `Portable archive: \`${name}\``,
    "Verify the archive SHA-256 and Python version, update the bundle pin, then run npm run streamlink:fetch and npm run streamlink:verify.",
  ].join("\n\n");

  for (let page = 1; ; page++) {
    const batch = await api(`${issues}?state=open&per_page=100&page=${page}`);
    const issue = batch.find((item) => !item.pull_request &&
      item.user?.login === "github-actions[bot]" && item.body?.startsWith(marker));
    if (issue) {
      if (issue.title === title && issue.body === body) return;
      return api(`${issues}/${issue.number}`, "PATCH", { title, body });
    }
    if (batch.length < 100) return api(issues, "POST", { title, body });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { GITHUB_TOKEN, GITHUB_REPOSITORY } = process.env;
  if (!GITHUB_REPOSITORY || !GITHUB_TOKEN) throw new Error("Missing GitHub Actions environment");
  await checkUpdate(async (path, method = "GET", data) => {
    const response = await fetch(`https://api.github.com/${path}`, {
      method,
      headers: { Authorization: `Bearer ${GITHUB_TOKEN}`, "Content-Type": "application/json" },
      body: JSON.stringify(data),
      signal: AbortSignal.timeout(30000),
    });
    if (!response.ok) throw new Error(`GitHub ${method} ${path} returned ${response.status}`);
    return response.json();
  }, GITHUB_REPOSITORY);
}
