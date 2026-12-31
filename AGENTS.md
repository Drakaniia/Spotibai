# Release Tagging

Release workflows trigger on app-prefixed tags (do not use bare `v*` tags):

- **spoti-web (Spotify):** `spotify-v<semver>` (triggers `.github/workflows/release-spotify.yml`)
  - Check latest: `git tag --list "spotify-v*" --sort=-v:refname`
- **red (YTM):** `ytm-v<semver>` (triggers `.github/workflows/release-ytm.yml`)
  - Check latest: `git tag --list "ytm-v*" --sort=-v:refname`
