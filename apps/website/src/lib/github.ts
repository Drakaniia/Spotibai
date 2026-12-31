export interface ReleaseAsset {
  name: string;
  browser_download_url: string;
  size: number;
  download_count?: number;
}

export interface GitHubRelease {
  tag_name: string;
  name: string | null;
  body: string | null;
  published_at: string;
  html_url: string;
  draft: boolean;
  prerelease: boolean;
  assets: ReleaseAsset[];
}

export interface DesktopAssets {
  windows?: ReleaseAsset;
  mac?: ReleaseAsset;
  linux?: ReleaseAsset;
}

export function formatMb(bytes: number): string {
  return `${(bytes / 1048576).toFixed(1)} MB`;
}

export function timeAgo(iso: string): string {
  const days = (Date.now() - new Date(iso).getTime()) / 864e5;
  if (Number.isNaN(days)) return "";
  if (days < 1) return "today";
  if (days < 2) return "yesterday";
  if (days < 30) return `${Math.floor(days)} days ago`;
  if (days < 60) return "a month ago";
  return `${Math.floor(days / 30)} months ago`;
}

export function cleanReleaseLine(line: string): string {
  return line
    .replace(/^[-*•]\s+/, "")
    .replace(/\*\*/g, "")
    .replace(/\(?https?:\/\/\S+\)?/g, "")
    .replace(/\s+by\s+@[\w-]+(\s+in)?\s*$/i, "")
    .replace(/\s+in\s*$/i, "")
    .trim();
}

export function extractNotes(release: GitHubRelease): string[] {
  return (release.body ?? "")
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => /^[-*•]\s+/.test(line))
    .map(cleanReleaseLine)
    .filter(Boolean)
    .slice(0, 4);
}

export function findApkAsset(release: GitHubRelease): ReleaseAsset | undefined {
  const assets = release.assets ?? [];
  return (
    assets.find((a) => /universal\.apk$/i.test(a.name)) ??
    assets.find((a) => /\.apk$/i.test(a.name))
  );
}

export function findDesktopAssets(release: GitHubRelease): DesktopAssets {
  const assets = release.assets ?? [];
  const find = (re: RegExp) => assets.find((a) => re.test(a.name));
  return {
    windows: find(/setup\.exe$/i) ?? find(/\.msi$/i),
    mac: find(/\.dmg$/i),
    linux: find(/\.AppImage$/i) ?? find(/\.deb$/i),
  };
}

export async function fetchLatestReleases(): Promise<GitHubRelease[]> {
  const res = await fetch(
    "https://api.github.com/repos/Drakaniia/Spotibai/releases?per_page=10",
  );
  if (!res.ok) throw new Error(`GitHub releases ${res.status}`);
  const data = (await res.json()) as GitHubRelease[];
  if (!Array.isArray(data)) return [];
  return data.filter(
    (r) => !r.draft && !r.prerelease && !/^spotify-v/i.test(r.tag_name),
  );
}

export async function fetchRepoStars(): Promise<number | null> {
  const res = await fetch("https://api.github.com/repos/Drakaniia/Spotibai");
  if (!res.ok) return null;
  const data = (await res.json()) as { stargazers_count?: number };
  return typeof data.stargazers_count === "number" && data.stargazers_count > 0
    ? data.stargazers_count
    : null;
}
