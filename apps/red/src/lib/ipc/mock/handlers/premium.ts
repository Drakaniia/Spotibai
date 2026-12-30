import type {
  BlendResult,
  DjSessionSet,
  DjVibe,
  OfflineBackup,
  Track,
} from "../../index";

let localTracks: Track[] = [];

const MOCK_TRACKS: Track[] = [
  {
    videoId: "dQw4w9WgXcQ",
    title: "One More Time",
    artists: [{ name: "Daft Punk", id: null }],
    album: { name: "Discovery", id: null },
    durationSec: 320,
    explicit: false,
    thumbnail: null,
    index: null,
    plays: null,
  },
  {
    videoId: "abc12345678",
    title: "Feather",
    artists: [{ name: "Nujabes", id: null }],
    album: { name: "Modal Soul", id: null },
    durationSec: 175,
    explicit: false,
    thumbnail: null,
    index: null,
    plays: null,
  },
];

export const handlers = {
  get_offline_backup: (): OfflineBackup => ({
    tracks: MOCK_TRACKS.map((track, i) => ({
      track,
      origin: i === 0 ? "download" : "cache",
      bytes: 3_400_000,
      addedAt: Date.now() - i * 1000,
    })),
    totalBytes: 6_800_000,
    downloadedCount: 1,
    cachedCount: 1,
    localCount: localTracks.length,
    artists: ["Daft Punk", "Nujabes"],
  }),
  local_audio_list: (): Track[] => [...localTracks],
  local_audio_import: ({ paths }: { paths: string[] }): Track[] => {
    for (const p of paths) {
      const clean = p.trim();
      if (!clean) continue;
      const name =
        clean
          .split(/[/\\]/)
          .pop()
          ?.replace(/\.[^.]+$/, "") || "Local track";
      const videoId = `local_${localTracks.length + 1}`;
      localTracks = [
        {
          videoId,
          title: name,
          artists: [{ name: "Local file", id: null }],
          album: null,
          durationSec: 210,
          explicit: false,
          thumbnail: null,
          index: null,
          plays: null,
          source: { kind: "file", path: clean },
        },
        ...localTracks,
      ];
    }
    return [...localTracks];
  },
  local_audio_remove: ({ videoId }: { videoId: string }) => {
    localTracks = localTracks.filter((t) => t.videoId !== videoId);
  },
  blend_export_code: ({ name }: { name: string }) => {
    const payload = btoa(
      JSON.stringify({
        v: 1,
        name: name || "Listener",
        artists: [{ name: "Daft Punk", weight: 1000 }],
        tracks: [
          {
            id: "dQw4w9WgXcQ",
            title: "One More Time",
            artist: "Daft Punk",
            dur: 320,
          },
        ],
      }),
    )
      .replace(/\+/g, "-")
      .replace(/\//g, "_")
      .replace(/=+$/, "");
    return `SPOTIBAI-BLEND-1:${payload}`;
  },
  blend_compute: ({
    myName,
  }: {
    myName: string;
    friendCode: string;
  }): BlendResult => ({
    myName: myName || "You",
    theirName: "Friend",
    matchPercent: 84,
    summary: "Strong overlap · Bonded over Daft Punk",
    sharedArtists: ["Daft Punk"],
    sharedTracks: [MOCK_TRACKS[0]!],
    tracks: MOCK_TRACKS,
  }),
  dj_build_set: ({ vibe }: { vibe: DjVibe }): DjSessionSet => ({
    vibe,
    title:
      vibe === "favorites"
        ? "Heavy Rotation"
        : vibe === "discovery"
          ? "Fresh Finds"
          : vibe === "throwback"
            ? "Throwbacks & Deep Cuts"
            : vibe === "chill"
              ? "Late Night Chill"
              : "For You Mix",
    commentary:
      "Spinning up a personalized set around Daft Punk and Nujabes — 2 tracks ready.",
    seedArtists: ["Daft Punk", "Nujabes"],
    tracks: MOCK_TRACKS,
  }),
};
