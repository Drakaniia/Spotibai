import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const checkMock = vi.fn();
const relaunchMock = vi.fn();
const invokeMock = vi.fn();
const listenMock = vi.fn();

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: checkMock,
}));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: relaunchMock,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: listenMock,
}));

vi.mock("$lib/state/player.svelte", () => ({
  player: { playing: false },
}));

describe("updater", () => {
  beforeEach(() => {
    vi.resetModules();
    checkMock.mockReset();
    relaunchMock.mockReset();
    invokeMock.mockReset();
    listenMock.mockReset();
    listenMock.mockResolvedValue(() => {});
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    vi.stubGlobal("navigator", {
      userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("reports up-to-date when no update is available", async () => {
    checkMock.mockResolvedValueOnce(null);
    const { updater } = await import("./updater.svelte");

    expect(updater.supported).toBe(true);
    expect(await updater.check()).toBe(false);
    expect(updater.status).toBe("up-to-date");
    expect(updater.availableVersion).toBeNull();
  });

  it("tracks available update and installs with progress and relaunch", async () => {
    const download = vi.fn(async (onEvent?: (ev: unknown) => void) => {
      onEvent?.({ event: "Started", data: { contentLength: 100 } });
      onEvent?.({ event: "Progress", data: { chunkLength: 50 } });
      onEvent?.({ event: "Finished" });
    });
    const install = vi.fn().mockResolvedValue(undefined);
    checkMock.mockResolvedValueOnce({ version: "0.5.0", download, install });

    const { updater } = await import("./updater.svelte");
    expect(await updater.check()).toBe(true);
    expect(updater.status).toBe("available");
    expect(updater.availableVersion).toBe("0.5.0");

    await updater.install();
    expect(download).toHaveBeenCalledTimes(1);
    expect(install).toHaveBeenCalledTimes(1);
    expect(relaunchMock).toHaveBeenCalledTimes(1);
    expect(updater.progress).toBe(100);
  });

  it("captures check errors without throwing", async () => {
    checkMock.mockRejectedValueOnce(new Error("network down"));
    const { updater } = await import("./updater.svelte");

    expect(await updater.check()).toBe(false);
    expect(updater.status).toBe("error");
    expect(updater.error).toBe("network down");
  });

  it("parses bold markdown and allowlisted GitHub links in release notes", async () => {
    const { parseReleaseNoteLines, isSpotibaiGithubUrl } =
      await import("./updater.svelte");
    const lines = parseReleaseNoteLines(
      "**Full Changelog**: https://github.com/Drakaniia/Spotibai/compare/v0.20.0...v0.20.1.\nOther: https://evil.example/x",
    );

    expect(lines[0]).toEqual([
      { text: "Full Changelog", bold: true },
      { text: ": " },
      {
        text: "https://github.com/Drakaniia/Spotibai/compare/v0.20.0...v0.20.1",
        href: "https://github.com/Drakaniia/Spotibai/compare/v0.20.0...v0.20.1",
      },
      { text: "." },
    ]);
    expect(lines[1]).toEqual([
      { text: "Other: " },
      { text: "https://evil.example/x" },
    ]);
    expect(
      isSpotibaiGithubUrl(
        "https://github.com/Drakaniia/Spotibai.evil/releases",
      ),
    ).toBe(false);
    expect(
      isSpotibaiGithubUrl("http://github.com/Drakaniia/Spotibai/releases"),
    ).toBe(false);
  });

  it("invokes app command apk_download_and_install and opens release page on Android", async () => {
    const sampleDigest = "a".repeat(64);
    vi.stubGlobal("navigator", {
      userAgent: "Mozilla/5.0 (Linux; Android 14)",
    });
    vi.stubGlobal("__APP_VERSION__", "0.20.0");
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValueOnce({
        ok: true,
        json: async () => [
          {
            tag_name: "spotify-v9.0.0",
            html_url:
              "https://github.com/Drakaniia/Spotibai/releases/tag/spotify-v9.0.0",
            assets: [
              {
                name: "Spotibai.Spotify_9.0.0_universal.apk",
                browser_download_url:
                  "https://github.com/Drakaniia/Spotibai/releases/download/spotify-v9.0.0/Spotibai.Spotify_9.0.0_universal.apk",
              },
            ],
          },
          {
            tag_name: "ytm-v0.20.1",
            body: "**Full Changelog**: https://github.com/Drakaniia/Spotibai/compare/v0.20.0...ytm-v0.20.1",
            html_url:
              "https://github.com/Drakaniia/Spotibai/releases/tag/ytm-v0.20.1",
            assets: [
              {
                name: "Spotibai.YTM_0.20.1_universal.apk",
                browser_download_url:
                  "https://github.com/Drakaniia/Spotibai/releases/download/ytm-v0.20.1/Spotibai.YTM_0.20.1_universal.apk",
                digest: `sha256:${sampleDigest}`,
              },
            ],
          },
        ],
      }),
    );
    invokeMock.mockResolvedValue(undefined);

    const { updater, parseSha256Digest } = await import("./updater.svelte");
    expect(parseSha256Digest(`sha256:${sampleDigest.toUpperCase()}`)).toBe(
      sampleDigest,
    );
    expect(parseSha256Digest("not-a-digest")).toBeNull();
    expect(await updater.check()).toBe(true);
    expect(updater.availableVersion).toBe("0.20.1");
    expect(updater.releaseUrl).toBe(
      "https://github.com/Drakaniia/Spotibai/releases/tag/ytm-v0.20.1",
    );

    await updater.install();
    expect(invokeMock).toHaveBeenCalledWith("apk_download_and_install", {
      url: "https://github.com/Drakaniia/Spotibai/releases/download/ytm-v0.20.1/Spotibai.YTM_0.20.1_universal.apk",
      expectedSha256: sampleDigest,
    });

    await updater.openReleasePage();
    expect(invokeMock).toHaveBeenCalledWith("open_release_url", {
      url: "https://github.com/Drakaniia/Spotibai/releases/tag/ytm-v0.20.1",
    });
  });
});
