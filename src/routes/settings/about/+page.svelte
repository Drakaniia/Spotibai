<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';

	const notices = [
		{
			name: 'Spotibai',
			license: 'GNU GPL v3.0 or later',
			detail:
				'Free and open-source mobile YouTube Music catalogue player built with Tauri 2, Rust, and Svelte 5.'
		},
		{
			name: 'Upstream GPL-3.0 derivation',
			license: 'GNU GPL v3.0',
			detail:
				'Catalog, queue, lyrics parsers, InnerTube request logic, and visual tokens are adapted from GPL-3.0 upstream sources including BitChord, InnerTubeX (MetrolistGroup), and NewPipeExtractor PoToken design.'
		},
		{
			name: 'Outfit typeface',
			license: 'SIL Open Font License 1.1',
			detail: 'Outfit variable font by Outfit.io. Full licence text bundled in static/fonts/OFL.txt.'
		},
		{
			name: 'Material Symbols & AndroidX Media3',
			license: 'Apache License 2.0',
			detail: 'UI icon paths and native Android background audio / MediaSession playback.'
		},
		{
			name: 'Tauri, SvelteKit & Rust crates',
			license: 'MIT / Apache-2.0',
			detail: 'Application shell, reactive UI runtime, SQLite storage (rusqlite), and HTTP client (reqwest).'
		}
	];
</script>

<header class="sticky top-0 z-10 flex items-center bg-background px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+10px)] pb-2">
	<a
		href="/settings"
		aria-label="Back to settings"
		class="grid size-12 place-items-center rounded-full bg-surface-container-high active:opacity-80"
	>
		<Icon name="back" />
	</a>
</header>

<PageTitle title="About" />

<div class="space-y-5 px-4 pb-8">
	<section class="rounded-lg bg-surface-container p-5">
		<div class="text-headline-sm">Spotibai</div>
		<div class="mt-1 text-body-md text-on-surface-variant">Version 0.1.0 · GPL-3.0-or-later</div>
		<p class="mt-3 text-body-md text-on-surface-variant">
			Spotibai is distributed under the GNU General Public License v3.0. Matching source code,
			licence text (LICENSE), and third-party notices (THIRD_PARTY_NOTICES.md) accompany every
			release.
		</p>
	</section>

	<section aria-labelledby="notices-heading">
		<h2
			id="notices-heading"
			class="px-2 pb-2 text-label-md tracking-wider text-on-surface-variant uppercase"
		>
			Open-source licences & notices
		</h2>
		<div class="overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
			{#each notices as item (item.name)}
				<div class="px-4 py-3.5">
					<div class="flex items-baseline justify-between gap-2">
						<span class="text-title-md">{item.name}</span>
						<span class="shrink-0 text-label-sm text-on-surface-variant">{item.license}</span>
					</div>
					<p class="mt-1 text-body-sm text-on-surface-variant">{item.detail}</p>
				</div>
			{/each}
		</div>
	</section>
</div>
