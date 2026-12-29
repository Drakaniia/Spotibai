<script lang="ts">
	import { page } from '$app/state';
	import Check from '@lucide/svelte/icons/check';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Plus from '@lucide/svelte/icons/plus';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Artwork from '$lib/components/Artwork.svelte';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import DetailBar from '$lib/components/music/DetailBar.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { shelfHeader } from '$lib/components/music/shelf';
	import { usePageTint } from '$lib/visual/usePageTint.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, type ArtistPage } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let artist = $state<ArtistPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let attempt = $state(0);
	let heading: HTMLHeadingElement | undefined = $state();

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('artist', id) : false);

	$effect(() => {
		if (!id) return;
		const force = attempt > 0;
		const key = `artist:${id}`;
		const hit = force ? null : cacheGet<ArtistPage>(key);
		let cancelled = false;
		error = null;
		if (hit) {
			artist = hit.data;
			loading = false;
			if (!hit.stale) return;
		} else {
			loading = true;
			artist = null;
		}
		void api
			.getArtist(id)
			.then((data) => {
				cacheSet(key, data);
				if (!cancelled) artist = data;
			})
			.catch((e) => {
				if (!cancelled && !hit) error = String(e);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

	function toggleSave() {
		if (!artist) return;
		void library.toggleSave({
			kind: 'artist',
			id: artist.id,
			title: artist.name,
			subtitle: artist.audience ?? 'Artist',
			thumbnail: artist.heroImage
		});
	}
	usePageTint(() => artist?.heroImage);

	let wide = $state(false);
	$effect(() => {
		const query = matchMedia('(min-width: 768px)');
		const onChange = () => (wide = query.matches);
		onChange();
		query.addEventListener('change', onChange);
		return () => query.removeEventListener('change', onChange);
	});

	const seeAll = $derived.by(() => {
		const link = artist?.topSongsSeeAll;
		if (!link) return null;
		const q = new URLSearchParams({ id: link.browseId, title: 'Top Songs' });
		if (link.params) q.set('params', link.params);
		return `/browse?${q.toString()}`;
	});

	/** The smaller round buttons either side of Play, glass over the photograph. */
	const heroSide =
		'ot-press grid size-10 place-items-center rounded-[999px] bg-[#0000004d] text-white [backdrop-filter:blur(20px)_saturate(1.6)] transition-[scale,background-color] disabled:opacity-40 enabled:hover:bg-[#00000066]';
</script>

{#if loading && !artist}
	<ListSkeleton variant="artist" label="Loading artist" />
{:else if error}
	<PageState title="Couldn’t load this artist" detail={error} onretry={() => attempt++} />
{:else if artist}
	{@const a = artist}
	<DetailBar
		title={a.name}
		thumbnail={a.heroImage}
		watch={heading}
		round
		overPhoto
		canPlay={a.topSongs.length > 0}
		onplay={() => player.play(a.topSongs[0]!, a.topSongs, a.name, `/artist/${encodeURIComponent(a.id)}`)}
	/>
	<!-- The hero: full-bleed, the name and actions centred near the bottom. -->
	<header class="relative max-h-[70vh] overflow-hidden">
		<div class="ot-parallax relative w-full">
			<!-- Square on phones (Apple Music on iOS); wide 1165:604 from tablet width up. -->
			<Artwork src={a.heroImage} width={1200} aspect={wide ? 1165 / 604 : 1} eager radius="0" />
		</div>
		<!-- The image melts into the page at the bottom. -->
		<div
			class="pointer-events-none absolute inset-0 bg-[linear-gradient(180deg,transparent_45%,color-mix(in_srgb,var(--page-tint,var(--pageBG))_70%,transparent)_80%,var(--page-tint,var(--pageBG))_100%)]"
			aria-hidden="true"
		></div>
		<div class="ot-detail-text absolute inset-x-0 bottom-6 flex flex-col items-center gap-1.5 px-(--body-gutter) text-center">
			<h1 bind:this={heading} class="type-header-emphasized text-[clamp(34px,9vw,64px)] leading-[1.05] [text-shadow:0_2px_20px_#00000059]">{a.name}</h1>
			{#if a.audience}<p class="type-callout-emphasized text-secondary">{a.audience}</p>{/if}
			<!-- Shuffle · Play · Save. -->
			<div class="mt-2.5 flex items-center gap-4">
				<button class={heroSide} aria-label="Shuffle {a.name}" disabled={!a.topSongs.length} onclick={() => player.shufflePlay(a.topSongs, a.name, `/artist/${encodeURIComponent(a.id)}`)}>
					<Shuffle size={18} strokeWidth={2.2} />
				</button>
				<button
					class="ot-press grid size-14 place-items-center rounded-full bg-key-bg text-white shadow-[0_10px_28px_-10px_#000a,inset_0_0_2px_#ffffff1a] disabled:opacity-40 enabled:hover:brightness-110"
					aria-label="Play {a.name}"
					disabled={!a.topSongs.length}
					onclick={() => player.play(a.topSongs[0]!, a.topSongs, a.name, `/artist/${encodeURIComponent(a.id)}`)}
				>
					<PlayIcon size={26} />
				</button>
				<button class={heroSide} aria-label={saved ? `Remove ${a.name} from Library` : `Add ${a.name} to Library`} aria-pressed={saved} onclick={toggleSave}>
					{#if saved}<Check size={18} strokeWidth={2.4} />{:else}<Plus size={18} strokeWidth={2.4} />{/if}
				</button>
			</div>
		</div>
	</header>

	{#if a.topSongs.length > 0}
		<section class="pt-9" aria-label="Top Songs">
			<div class={shelfHeader}>
				<h2 class="type-title-2-emphasized tracking-[-0.01em]">
					{#if seeAll}
						<a href={seeAll} class="group/title inline-flex items-center gap-0.5">
							Top Songs
							<ChevronRight size={18} strokeWidth={2.6} class="text-secondary transition-[translate,color] duration-200 group-hover/title:translate-x-0.5 group-hover/title:text-primary" />
						</a>
					{:else}
						Top Songs
					{/if}
				</h2>
			</div>
			<div class="px-(--body-gutter)" role="list">
				{#each a.topSongs.slice(0, 5) as track (track.videoId)}
					<TrackRow {track} onplay={() => player.play(track, a.topSongs, a.name, `/artist/${encodeURIComponent(a.id)}`)} />
				{/each}
			</div>
		</section>
	{/if}

	{#each a.shelves as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}

	{#if a.description}
		<section class="mx-(--body-gutter) mt-9 mb-10" aria-label="About {a.name}">
			<h2 class="type-title-2-emphasized">About {a.name}</h2>
			<p class="mt-2 max-w-[720px] type-body-tall whitespace-pre-line text-secondary">{a.description}</p>
		</section>
	{/if}
{/if}
