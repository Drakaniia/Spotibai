import assert from "node:assert/strict";
import test from "node:test";
import { shouldRunLockdown } from "../src/lockdown/lockdownPolicy.ts";

test("shouldRunLockdown only enables lockdown in the top-level open.spotify.com frame", () => {
  assert.equal(shouldRunLockdown("open.spotify.com", true), true);
  assert.equal(shouldRunLockdown("OPEN.SPOTIFY.COM", true), true);

  // Never run inside iframes (including reCAPTCHA or nested frames).
  assert.equal(shouldRunLockdown("open.spotify.com", false), false);
  assert.equal(shouldRunLockdown("www.google.com", false), false);

  // Never run on Spotify login/challenge or third-party OAuth hosts.
  assert.equal(shouldRunLockdown("accounts.spotify.com", true), false);
  assert.equal(shouldRunLockdown("challenge.spotify.com", true), false);
  assert.equal(shouldRunLockdown("accounts.google.com", true), false);
  assert.equal(shouldRunLockdown("www.google.com", true), false);
});
