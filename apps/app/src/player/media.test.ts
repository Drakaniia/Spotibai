import { describe, expect, it } from "vitest";
import { items, parseLink, togglePin, uri } from "./media";

const id = "7makk4oTQel546B0PZlDM5";
const track = {
  type: "track",
  id,
  name: "Example",
  artists: [{ name: "Artist" }],
};

describe("Spotify media", () => {
  it("accepts Spotify links and URIs, including localized links", () => {
    for (const value of [
      "spotify:track:" + id,
      "https://open.spotify.com/intl-en/track/" + id + "?si=abc",
    ]) {
      expect(uri(parseLink(value)!)).toBe("spotify:track:" + id);
    }
  });
  it("rejects arbitrary hosts, paths, and unsupported media", () => {
    for (const value of [
      "https://other.com/track/" + id,
      "spotify:user:" + id,
      "spotify:track:../x",
      "https://open.spotify.com/track/" + id + "/other",
    ]) {
      expect(parseLink(value)).toBeUndefined();
    }
  });
  it("keeps the Spotify queue order and duplicates", () => {
    expect(
      items({ queue: [track, { ...track, name: "Second" }, track] }).map(
        (i) => i.name,
      ),
    ).toEqual(["Example", "Second", "Example"]);
  });
  it("supports playlist wrappers and skips unavailable items", () => {
    expect(
      items({ items: [{ track }, { item: track }, {}] }).map((i) => i.detail),
    ).toEqual(["Artist", "Artist"]);
  });
  it("toggles local bookmarks by URI", () => {
    const item = items({ items: [track] })[0];
    expect(
      togglePin(togglePin([], item), { ...item, name: "Changed" }),
    ).toEqual([]);
  });
});
