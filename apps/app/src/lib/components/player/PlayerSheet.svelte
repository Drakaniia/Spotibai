<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/FullScreenPlayer.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Heart from '@lucide/svelte/icons/heart';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import Radio from '@lucide/svelte/icons/radio';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import Users from '@lucide/svelte/icons/users';
	import { page } from '$app/state';
	import { sizedArtwork } from '$lib/visual/artwork';
	import { motionAllowed, morphPlayer } from '$lib/visual/playerMorph';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { together } from '$lib/state/together.svelte';
	import BackwardIcon from '../icons/BackwardIcon.svelte';
	import ForwardIcon from '../icons/ForwardIcon.svelte';
	import LyricsActiveIcon from '../icons/LyricsActiveIcon.svelte';
	import LyricsIcon from '../icons/LyricsIcon.svelte';
	import RepeatIcon from '../icons/RepeatIcon.svelte';
	import RepeatOneIcon from '../icons/RepeatOneIcon.svelte';
	import ShuffleIcon from '../icons/ShuffleIcon.svelte';
	import UpNextIcon from '../icons/UpNextIcon.svelte';
	import LyricsPane from './LyricsPane.svelte';
	import MeshBackdrop from './MeshBackdrop.svelte';
	import MorphPlayButton from './MorphPlayButton.svelte';
	import Scrubber from './Scrubber.svelte';
	import UpNext from './UpNext.svelte';

	/*
	 * The full-screen player: the mesh of the artwork's colours, the artwork, the names, the wave
	 * seek line and the transport; lyrics or Up Next take the screen in its place. It grows out of
	 * the mini player and folds back into it (playerMorph.ts); a downward drag pulls it away.
	 */
	let { panel = $bindable<'lyrics' | 'queue' | null>(null) }: { panel?: 'lyrics' | 'queue' | null } = $props();

	let root: HTMLDivElement | undefined = $state();
	let cover: HTMLDivElement | undefined = $state();
	let playerCol: HTMLElement | undefined = $state();
	// Up while open, and while folding back after a close.
	let up = $state(false);
	let pickerOpen = $state(false);
	let shownPanel = $state<'lyrics' | 'queue' | null>(null);
	let swapped = $state(false);
	let pulled = 0;
	let drag: { id: number; y: number; dy: number } | null = null;
	let prevColumn: boolean | undefined;
	let pendingFlip: DOMRect | null = null;
	let colAnim: Animation | undefined;

	const track = $derived(player.track);
	const liked = $derived(track ? library.isLiked(track.videoId) : false);
	const playing = $derived(player.playing || player.buffering);
	const column = $derived(shownPanel !== null);
	const leavingPanel = $derived(panel === null && shownPanel !== null);

	const transportButton =
		'grid place-items-center rounded-full transition-[background-color,scale] duration-100 ease-in enabled:active:bg-quinary enabled:active:scale-90 disabled:opacity-40';
	// Shuffle and repeat, when on: full white on a soft fill with a dot under it (.ot-toggle).
	const toggle = `${transportButton} ot-toggle size-9 text-tertiary aria-pressed:text-primary`;
	const skip = `${transportButton} size-12 text-primary`;
	const corner = 'absolute z-1 grid size-9 place-items-center rounded-full text-secondary transition-[background-color,color] duration-100 ease-in active:bg-quinary active:text-primary';
	const artworkLayer = 'absolute inset-0 size-full rounded-[inherit] object-cover opacity-0 transition-opacity duration-300 ease-out';

	$effect(() => {
		if (player.expanded && track) up = true;
	});

	$effect(() => {
		if (panel !== null) {
			swapped = shownPanel !== null && shownPanel !== panel;
			shownPanel = panel;
		} else if (shownPanel !== null && (!player.expanded || !motionAllowed())) {
			shownPanel = null;
			swapped = false;
		}
	});

	$effect.pre(() => {
		const nextCol = column;
		const el = playerCol;
		if (!el || !up) {
			prevColumn = undefined;
			pendingFlip = null;
			return;
		}
		if (prevColumn !== undefined && prevColumn !== nextCol && motionAllowed()) {
			pendingFlip = el.getBoundingClientRect();
		}
		prevColumn = nextCol;
	});

	$effect(() => {
		const from = pendingFlip;
		const el = playerCol;
		void column;
		pendingFlip = null;
		if (!from || !el) return;
		const to = el.getBoundingClientRect();
		const dx = from.left - to.left;
		const dy = from.top - to.top;
		if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
		colAnim?.cancel();
		colAnim = el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], {
			duration: 380,
			easing: 'cubic-bezier(0.2, 0, 0, 1)'
		});
	});

	// Grow out of the mini player on open; fold back into it on close.
	$effect(() => {
		const el = root;
		const opening = player.expanded;
		if (!el || !up) return;
		const done = morphPlayer(el, cover ?? null, opening, pulled);
		el.style.translate = '';
		pulled = 0;
		// A close cut short by opening again rejects, and leaves the player up.
		done.then(
			() => {
				if (!opening) up = false;
			},
			() => undefined
		);
	});

	// Navigating closes it; so does the queue running out.
	$effect(() => {
		void page.url.pathname;
		player.expanded = false;
	});
	$effect(() => {
		if (!track) player.expanded = false;
	});

	const isControl = (target: EventTarget | null) =>
		!!(target as HTMLElement | null)?.closest('button, a, input, [data-no-swipe], [data-scrollable]');

	function dragStart(e: PointerEvent) {
		if (e.pointerType !== 'touch' || !player.expanded || isControl(e.target)) return;
		drag = { id: e.pointerId, y: e.clientY, dy: 0 };
	}
	function dragMove(e: PointerEvent) {
		const d = drag;
		if (!d || d.id !== e.pointerId || !root) return;
		d.dy = Math.max(0, e.clientY - d.y);
		if (d.dy > 8 && !root.hasPointerCapture(e.pointerId)) root.setPointerCapture(e.pointerId);
		root.dataset.dragging = '';
		root.style.translate = `0 ${d.dy}px`;
	}
	function dragEnd(e: PointerEvent) {
		const d = drag;
		if (!d || d.id !== e.pointerId || !root) return;
		drag = null;
		delete root.dataset.dragging;
		if (d.dy > Math.min(140, innerHeight * 0.18)) {
			pulled = d.dy;
			player.expanded = false;
			return;
		}
		// Not far enough: it springs back up.
		const el = root;
		el.dataset.settling = '';
		el.style.translate = '';
		setTimeout(() => delete el.dataset.settling, 340);
	}

	function togglePanel(p: 'lyrics' | 'queue') {
		panel = panel === p ? null : p;
		pickerOpen = false;
	}

	const targetPlaylists = $derived(
		library.snapshot.isRemote
			? library.snapshot.savedPlaylists.map((p) => ({ id: p.id, title: p.title, meta: p.subtitle }))
			: library.snapshot.localPlaylists.map((p) => ({ id: p.id, title: p.title, meta: `${p.trackCount}` }))
	);
</script>

{#if up && track}
	<div
		bind:this={root}
		class="fixed inset-0 z-[10000] isolate overflow-hidden text-primary [--art:min(84vw,calc(100dvh-380px),420px)] {player.expanded ? '' : 'pointer-events-none'}"
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-label="Now Playing"
		data-full-screen
		data-paused={!playing || undefined}
		onpointerdown={dragStart}
		onpointermove={dragMove}
		onpointerup={dragEnd}
		onpointercancel={dragEnd}
	>
		<MeshBackdrop artworkUrl={track.thumbnail ?? null} playing={playing && !settings.reducedMotion} />

		<div class="absolute inset-x-0 top-0 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)]" data-morph-fade>
			<button class="{corner} top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] left-5 md:hidden" aria-label="Close" onclick={() => (player.expanded = false)}>
				<ChevronDown size={24} strokeWidth={2.4} />
			</button>
			<div class="ot-playing-from">Playing from<br /><strong class="max-w-[60vw] truncate">{player.sourceTitle || track.album?.name || 'Spotibai'}</strong></div>
			<a
				href="/together"
				class="{corner} top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] right-5 {together.active ? '!w-auto gap-1.5 px-3 text-key' : ''}"
				aria-label={together.active ? 'Open Listen Together room' : 'Listen Together'}
			>
				<Users size={18} />
				{#if together.active && together.view}
					<span class="type-caption-emphasized">{together.view.members.length}</span>
				{/if}
			</a>
		</div>

		<div
			class="grid h-full items-center justify-center px-6 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+72px)] pb-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+72px)] {column
				? 'grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)_auto] items-stretch gap-y-4 md:grid-cols-[minmax(320px,420px)_minmax(320px,520px)] md:grid-rows-[minmax(0,1fr)] md:items-center md:gap-x-12'
				: 'grid-cols-[var(--art)]'}"
			data-lyrics={column || undefined}
		>
			<section bind:this={playerCol} class="flex min-w-0 flex-col {column ? 'order-2 w-full md:order-1 md:w-(--art)' : 'w-(--art)'}" aria-label="Player">
				<!-- Shrinks a touch while paused, as Apple's does. -->
				<div
					bind:this={cover}
					class="ot-player-cover relative aspect-square w-(--art) rounded-[28px] transition-[scale] duration-450 ease-(--ot-ease-settle) motion-reduce:transition-none {playing ? '' : 'scale-92'} {column ? 'hidden md:block' : ''}"
				>
					{#if track.thumbnail}
						{#key track.thumbnail}
							<!-- The radiosity glow: a small copy, blurred and saturated, behind the artwork. -->
							<img
								class="{artworkLayer} -z-1 translate-y-2 scale-96 blur-[20px] saturate-200 data-loaded:opacity-40"
								src={sizedArtwork(track.thumbnail, 60)}
								alt=""
								referrerpolicy="no-referrer"
								decoding="async"
								onload={(e) => e.currentTarget.setAttribute('data-loaded', '')}
							/>
							<img
								class="{artworkLayer} bg-[#ffffff12] shadow-[0_4px_10px_#0000001a] data-loaded:opacity-100"
								src={sizedArtwork(track.thumbnail, 600)}
								alt=""
								referrerpolicy="no-referrer"
								decoding="async"
								onload={(e) => e.currentTarget.setAttribute('data-loaded', '')}
							/>
						{/key}
					{/if}
				</div>

				{#key track.videoId}
					<div data-morph-fade class="ot-swap-in flex items-center gap-3 {column ? '' : 'mt-[clamp(20px,3.2vh,32px)]'}">
						<!-- The title opens the album, each credited name its artist. -->
						<div class="flex min-w-0 flex-1 flex-col gap-0.5">
							{#if track.album?.id}
								<a href="/album/{encodeURIComponent(track.album.id)}" class="ot-link min-w-0 max-w-full self-start truncate type-[600_19px/24px]">{track.title}</a>
							{:else}
								<span class="min-w-0 truncate type-[600_19px/24px]">{track.title}</span>
							{/if}
							<span class="truncate type-title-3 text-secondary">
								{#each track.artists as artist, i (`${artist.id}-${i}`)}
									{#if i > 0}{', '}{/if}
									{#if artist.id}<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>{:else}{artist.name}{/if}
								{:else}
									{player.artistText}
								{/each}
							</span>
						</div>
						{#if !player.live && !player.isPodcast}
							<button
								class="grid size-9 flex-none place-items-center rounded-full bg-quinary text-secondary active:bg-quaternary hover:text-primary"
								aria-label="Start song radio"
								title="Start song radio"
								onclick={() => void player.startSongRadio(track)}
							>
								<Radio size={18} />
							</button>
						{/if}
						<button
							class="grid size-9 flex-none place-items-center rounded-full bg-quinary active:bg-quaternary {pickerOpen ? 'text-primary' : 'text-secondary'}"
							aria-label="Add to playlist"
							aria-expanded={pickerOpen}
							onclick={() => (pickerOpen = !pickerOpen)}
						>
							<ListPlus size={18} />
						</button>
						<button
							class="ot-fav grid size-9 flex-none place-items-center rounded-full bg-quinary text-primary active:bg-quaternary"
							aria-label={liked ? 'Remove from Liked Songs' : 'Add to Liked Songs'}
							aria-pressed={liked}
							data-liked={liked || undefined}
							onclick={() => void library.toggleLike(track)}
						>
							<Heart size={18} fill={liked ? 'currentColor' : 'none'} class={liked ? 'text-key' : ''} />
						</button>
					</div>
				{/key}

				{#if pickerOpen}
					<div class="mt-3 animate-fade-in rounded-[18px] bg-quinary p-2 [backdrop-filter:blur(20px)]" data-no-swipe>
						<div class="flex items-center justify-between px-2 pt-1 pb-1.5 type-callout-emphasized text-secondary">
							<span>{library.snapshot.isRemote ? 'Add to Playlist' : 'Add to Playlist on This Device'}</span>
							<button class="type-body-emphasized text-primary" onclick={() => (pickerOpen = false)}>Done</button>
						</div>
						{#if targetPlaylists.length === 0}
							<p class="px-2 pb-2 type-callout text-secondary">Make a playlist in Library first.</p>
						{:else}
							<div data-scrollable class="flex max-h-36 flex-col overflow-y-auto overscroll-contain">
								{#each targetPlaylists as pl (pl.id)}
									<button
										class="flex min-h-11 items-center justify-between gap-3 rounded-[10px] px-2.5 text-left type-body active:bg-quaternary"
										onclick={() => {
											void library.addToPlaylist(pl.id, track);
											pickerOpen = false;
										}}
									>
										<span class="truncate">{pl.title}</span>
										{#if pl.meta}<span class="flex-none type-callout text-tertiary">{pl.meta}</span>{/if}
									</button>
								{/each}
							</div>
						{/if}
					</div>
				{/if}

				{#if player.error}
					<p role="status" aria-live="polite" class="mt-2 truncate type-callout text-red">{player.error}</p>
				{/if}

				<Scrubber />

				<!-- Shuffle, previous (or -15s for podcasts), play/pause, next (or +30s for podcasts), repeat. -->
				<div class="mx-auto mt-[clamp(8px,1.6vh,16px)] flex h-17 w-[min(100%,315px)] items-center justify-between" data-morph-fade>
					<button class={toggle} aria-label="Shuffle" aria-pressed={player.shuffle} onclick={() => player.toggleShuffle()}>
						<ShuffleIcon size={30} />
					</button>
					{#if player.isPodcast}
						<button class="{skip} flex-col gap-0.5" aria-label="Skip back 15 seconds" onclick={() => player.seekBy(-15)}>
							<RotateCcw size={26} />
							<span class="type-[600_10px/10px] text-secondary">15</span>
						</button>
					{:else}
						<button class={skip} aria-label="Previous" onclick={() => player.skip(-1)}>
							<BackwardIcon size={40} />
						</button>
					{/if}
					<MorphPlayButton playing={player.playing} buffering={player.buffering} disabled={false} onclick={() => player.toggle()} />
					{#if player.isPodcast}
						<button class="{skip} flex-col gap-0.5" aria-label="Skip forward 30 seconds" onclick={() => player.seekBy(30)}>
							<RotateCw size={26} />
							<span class="type-[600_10px/10px] text-secondary">30</span>
						</button>
					{:else}
						<button class={skip} aria-label="Next" onclick={() => player.skip(1)}>
							<ForwardIcon size={40} />
						</button>
					{/if}
					<button
						class={toggle}
						aria-label={player.repeat === 'one' ? 'Repeat one' : player.repeat === 'all' ? 'Repeat all' : 'Repeat'}
						aria-pressed={player.repeat !== 'off'}
						onclick={() => player.cycleRepeat()}
					>
						{#if player.repeat === 'one'}<RepeatOneIcon size={30} />{:else}<RepeatIcon size={30} />{/if}
					</button>
				</div>
			</section>

			{#if shownPanel}
				{#key shownPanel}
					<section
						class="flex min-h-0 flex-col self-stretch md:h-[min(70dvh,560px)] md:self-center {leavingPanel
							? 'pointer-events-none ot-panel-out'
							: swapped
								? 'ot-panel-swap'
								: 'animate-fade-in'} {shownPanel === 'queue'
							? '[mask-image:linear-gradient(180deg,#000_calc(100%-60px),transparent)]'
							: ''}"
						aria-label={shownPanel === 'lyrics' ? 'Lyrics' : 'Up Next'}
						aria-hidden={leavingPanel || undefined}
						data-morph-fade
						data-scrollable={shownPanel === 'lyrics' || undefined}
						onanimationend={(e) => {
							if (leavingPanel && e.target === e.currentTarget) {
								shownPanel = null;
								swapped = false;
							}
						}}
					>
						{#if shownPanel === 'lyrics'}
							<LyricsPane {track} visible={player.expanded} />
						{:else}
							<UpNext />
						{/if}
					</section>
				{/key}
			{/if}
		</div>

		<button
			data-morph-fade
			class="{corner} ot-toggle bottom-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+20px)] left-5 aria-pressed:text-primary"
			aria-label="Lyrics"
			aria-pressed={panel === 'lyrics'}
			onclick={() => togglePanel('lyrics')}
		>
			{#if panel === 'lyrics'}<LyricsActiveIcon size={20} />{:else}<LyricsIcon size={20} />{/if}
		</button>
		<button
			data-morph-fade
			class="{corner} ot-toggle right-5 bottom-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+20px)] aria-pressed:text-primary"
			aria-label="Up Next"
			aria-pressed={panel === 'queue'}
			onclick={() => togglePanel('queue')}
		>
			<UpNextIcon size={20} />
		</button>
	</div>
{/if}
