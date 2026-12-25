<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import { itemHref, type MusicItem, type ShelfLayout } from '$lib/ipc';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { downloads } from '$lib/state/downloads.svelte';
	import Artwork from '../Artwork.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';
	import ExplicitBadge from './ExplicitBadge.svelte';
	import MoreButton from './MoreButton.svelte';

	let {
		item,
		layout = 'square',
		width,
		onplay
	}: {
		item: MusicItem;
		layout?: ShelfLayout;
		/** Rendered width, for the artwork's CDN size. */
		width?: number;
		onplay: () => void;
	} = $props();

	const href = $derived(itemHref(item));
	const playable = $derived(item.kind === 'song' || item.kind === 'video');
	const hasMenu = $derived(
		item.kind === 'song' ||
			item.kind === 'video' ||
			item.kind === 'album' ||
			item.kind === 'playlist' ||
			item.kind === 'artist'
	);
	const menuKey = $derived(`lockup:${item.kind}:${item.id}`);
	const menuOpen = $derived(contextMenu.isOpen(menuKey));
	const openMenu = (e: MouseEvent) => {
		if (!hasMenu) return;
		if (menuOpen && e.type !== 'contextmenu') {
			contextMenu.close();
			return;
		}
		contextMenu.openItem(item, e, menuKey);
	};
	const kind = $derived(item.kind === 'artist' ? 'circle' : layout === 'video' || item.wide ? 'video' : layout);
	const linked = $derived(item.artists.some((a) => a.id) && item.kind !== 'album' && item.kind !== 'playlist');
	const dlSummary = $derived(
		item.kind === 'album' || item.kind === 'playlist' ? downloads.listSummaryById(item.id) : null
	);

	const caption = 'mt-2 flex min-w-0 flex-col gap-px';
	const title = 'flex min-w-0 items-center type-callout [&>:first-child]:truncate';
	const subtitle = 'truncate type-callout text-secondary';
	const overlayLink = 'absolute inset-0 z-1 rounded-[inherit]';
</script>

<!-- Artist names as links where YouTube links them, else the given subtitle. -->
{#snippet byline()}
	{#if linked}
		{#each item.artists as artist, i (`${artist.name}-${i}`)}
			{#if i > 0}, {/if}
			{#if artist.id}
				<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>
			{:else}
				{artist.name}
			{/if}
		{/each}
	{:else}
		{item.subtitle}
	{/if}
{/snippet}

<!-- The artwork, linking to the item or playing it; on hover it lifts and the play disc rises (.ot-lockup-art). -->
{#snippet art(aspect: number, px: number)}
	<div class="ot-lockup-art group/art relative rounded-artwork-md">
		<Artwork src={item.thumbnail} width={px} {aspect} radius="var(--radius-artwork-medium)" />
		{#if href}
			<a {href} class={overlayLink} aria-label={item.title}></a>
		{:else}
			<button class={overlayLink} aria-label="Play {item.title}" onclick={onplay}></button>
		{/if}
		<div class="ot-lockup-shade pointer-events-none absolute inset-0 z-2 rounded-[inherit]">
			{#if hasMenu}
				<MoreButton
					label="More options for {item.title}"
					open={menuOpen}
					class="pointer-events-auto absolute top-2 right-2 bg-media-chip text-white hover:bg-media-chip-hover hover:text-white group-hover/card:opacity-100 group-has-focus-visible/card:opacity-100"
					onclick={openMenu}
				/>
			{/if}
			{#if dlSummary?.allDone}
				<span
					class="pointer-events-none absolute right-2 bottom-2 grid size-6 place-items-center rounded-full bg-key-bg text-white shadow-sm"
					aria-label="Downloaded"
					title="Downloaded"
				>
					<Check size={13} strokeWidth={2.8} />
				</span>
			{:else if dlSummary?.anyActive}
				<span
					class="pointer-events-none absolute right-2 bottom-2 inline-flex h-6 items-center gap-1 rounded-full bg-black/65 px-2 type-caption-1 font-semibold text-white tabular-nums backdrop-blur-md"
					aria-label="Downloading {dlSummary.done} of {dlSummary.total}"
					title="Downloading {dlSummary.done}/{dlSummary.total}"
				>
					<LoaderCircle size={12} class="animate-spin text-key" />
					<span>{dlSummary.done}/{dlSummary.total}</span>
				</span>
			{/if}
			{#if playable}
				<button
					class="ot-platter pointer-events-auto absolute right-2.5 bottom-2.5 grid size-10 place-items-center rounded-full bg-key-bg text-white shadow-[0_6px_18px_rgb(0_0_0/0.35)]"
					aria-label="Play {item.title}"
					onclick={(e) => {
						e.preventDefault();
						e.stopPropagation();
						onplay();
					}}
				>
					<PlayIcon size={18} />
				</button>
			{/if}
		</div>
	</div>
{/snippet}

{#if kind === 'tracks'}
	<!-- A song row inside a shelf: 40px art, title, byline; 55px tall. -->
	<div
		class="ot-track-lockup group/track grid min-h-[55px] grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-x-3 py-[7.5px] pr-1 pl-0"
		role="group"
		oncontextmenu={(e) => {
			if (!hasMenu) return;
			e.preventDefault();
			openMenu(e);
		}}
	>
		{#if href && !playable}
			<a {href} class="relative w-10 rounded-artwork-sm" aria-label={item.title}>
				<Artwork src={item.thumbnail} width={40} radius="var(--radius-artwork-small)" />
			</a>
		{:else}
			<button class="group/art relative w-10 rounded-artwork-sm" aria-label="Play {item.title}" onclick={onplay}>
				<Artwork src={item.thumbnail} width={40} radius="var(--radius-artwork-small)" />
				<span
					class="absolute inset-0 grid place-items-center rounded-[inherit] bg-lockup-hover text-white opacity-0 transition-opacity duration-200 ease-out group-hover/track:opacity-100 group-focus-visible/art:opacity-100"
					aria-hidden="true"
				>
					<PlayIcon size={16} />
				</span>
			</button>
		{/if}
		<div class="flex min-w-0 flex-col gap-px px-1">
			<div class="flex min-w-0 items-center type-body">
				{#if href && !playable}
					<a {href} class="min-w-0 truncate">{item.title}</a>
				{:else}
					<button class="min-w-0 truncate text-left" onclick={onplay}>{item.title}</button>
				{/if}
				{#if item.explicit}<ExplicitBadge />{/if}
			</div>
			<div class="truncate type-callout text-secondary">{@render byline()}</div>
		</div>
		{#if hasMenu}
			<MoreButton
				label="More options for {item.title}"
				open={menuOpen}
				class="group-hover/track:opacity-100 group-has-focus-visible/track:opacity-100"
				onclick={openMenu}
			/>
		{/if}
	</div>
{:else if kind === 'circle'}
	<div
		class="group/circle relative flex min-w-0 flex-col items-center"
		role="group"
		oncontextmenu={(e) => {
			if (!hasMenu) return;
			e.preventDefault();
			openMenu(e);
		}}
	>
		<a href={href ?? '#'} class="ot-circle-lockup flex w-full min-w-0 flex-col items-center gap-2.5">
			<Artwork src={item.thumbnail} width={width ?? 118} radius="50%" />
			<span class="ot-circle-name max-w-full truncate text-center type-body">{item.title}</span>
		</a>
		{#if hasMenu}
			<MoreButton
				label="More options for {item.title}"
				open={menuOpen}
				class="absolute top-1.5 right-1.5 z-2 bg-media-chip text-white hover:bg-media-chip-hover hover:text-white group-hover/circle:opacity-100 group-has-focus-visible/circle:opacity-100"
				onclick={openMenu}
			/>
		{/if}
	</div>
{:else}
	<div
		class="group/card flex min-w-0 flex-col"
		role="group"
		oncontextmenu={(e) => {
			if (!hasMenu) return;
			e.preventDefault();
			openMenu(e);
		}}
	>
		{@render art(kind === 'video' ? 16 / 9 : 1, width ?? (kind === 'video' ? 200 : 144))}
		<div class={caption}>
			<div class={title}>
				{#if href}
					<a {href} class="ot-link">{item.title}</a>
				{:else}
					<span>{item.title}</span>
				{/if}
				{#if item.explicit}<ExplicitBadge />{/if}
			</div>
			<div class={subtitle}>{@render byline()}</div>
		</div>
	</div>
{/if}
