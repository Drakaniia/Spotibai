<script lang="ts">
	import { REPO_URL } from '#lib/data/site';
</script>

<svelte:head>
	<title>Spotibai Privacy Policy — App and Website</title>
	<meta
		name="description"
		content="How Spotibai handles local music data, zero telemetry, optional Google sign-in, and website requests."
	/>
</svelte:head>

<main id="main" class="wrap">
	<div class="page-head">
		<h1>Privacy, in plain language.</h1>
		<p class="lede">
			Spotibai is open-source software licensed under GPL-3.0-or-later. It displays no ads and collects no
			telemetry.
		</p>
	</div>

	<div class="prose">
		<h2>Zero telemetry</h2>
		<p>
			Spotibai does not include analytics SDKs, crash reporters, advertising trackers, or Spotibai user accounts.
			The app never phones home to a Spotibai server.
		</p>

		<h2>Your local library and cache</h2>
		<p>
			Recent search history, local playlists, playback preferences, cached lyrics, and your 100 MB audio stream
			cache live exclusively on your device in SQLite and app storage. You can clear cached lyrics, recent
			searches, or local play history anytime under <strong>Settings → Playback &amp; Storage</strong>.
		</p>

		<h2>Optional Google / YouTube Music sign-in</h2>
		<p>
			Spotibai works anonymously out of the box. If you choose to sign in with your Google account via the
			in-app WebView to access your remote YouTube Music library, your session cookie is stored in OS secure
			storage (<strong>Android Keystore</strong> or <strong>iOS Keychain</strong>) and wiped immediately when
			you sign out.
		</p>

		<h2>Network requests to music and lyrics providers</h2>
		<p>
			Browsing the catalogue, streaming audio, and fetching synced lyrics require direct requests from your
			device to YouTube Music (InnerTube) and configured lyrics sources. Those providers receive standard
			network connection metadata such as your IP address according to their own privacy policies.
		</p>

		<h2>This website</h2>
		<p>
			This static showcase site uses no cookies and no tracking scripts. To show the latest version, download
			links, and star count, your browser requests public release metadata from the GitHub API
			(<code>api.github.com</code>), and APK/installer downloads are served directly by GitHub Releases.
		</p>

		<h2>Questions and source code</h2>
		<p>
			You can inspect every line of code or open an issue on
			<a href={REPO_URL}>the Spotibai GitHub repository</a>.
		</p>
	</div>
</main>
