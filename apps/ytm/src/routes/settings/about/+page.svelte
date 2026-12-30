<script lang="ts">
	import LogoMark from '$lib/components/icons/LogoMark.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';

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
			name: 'OpenTune web',
			license: 'GNU GPL v3.0',
			detail: 'The interface: glass dock and mini player, Liquid Glass lens, mesh backdrop, shelves, detail pages and design tokens.'
		},
		{
			name: 'DM Sans typeface',
			license: 'SIL Open Font License 1.1',
			detail: 'DM Sans variable font by Colophon Foundry, via Fontsource.'
		},
		{
			name: 'Lucide icons',
			license: 'ISC License',
			detail: 'Interface icons.'
		},
		{
			name: 'AndroidX Media3',
			license: 'Apache License 2.0',
			detail: 'Native Android background audio and MediaSession playback.'
		},
		{
			name: 'Tauri, SvelteKit & Rust crates',
			license: 'MIT / Apache-2.0',
			detail: 'Application shell, reactive UI runtime, SQLite storage (rusqlite), and HTTP client (reqwest).'
		}
	];
</script>

<PageTitle title="About" back={{ href: '/settings', label: 'Settings' }} />

<div class={settingsUi.body}>
	<section class="ot-set-hero" aria-label="Spotibai">
		<LogoMark size={26} class="ot-set-mark" />
		<div class="ot-set-hero-text">
			<p class="type-title-3-emphasized">Spotibai {__APP_VERSION__}</p>
			<p class="type-body-tall text-secondary">
				Free software under the GNU GPL v3.0 or later. The source, the licence (LICENSE) and third-party notices
				(THIRD_PARTY_NOTICES.md) come with every release.
			</p>
		</div>
	</section>

	<h3 class={settingsUi.sectionHeader}>Licences & notices</h3>
	<section class={settingsUi.group} aria-label="Licences and notices">
		{#each notices as item (item.name)}
			<div class="relative px-4 py-[13px] hairline-[16px]">
				<div class="flex items-baseline justify-between gap-3">
					<span class="type-title-3">{item.name}</span>
					<span class="flex-none type-callout text-secondary">{item.license}</span>
				</div>
				<p class="mt-0.5 type-callout text-secondary">{item.detail}</p>
			</div>
		{/each}
	</section>
</div>
