<script lang="ts">
	import AudioLines from '@lucide/svelte/icons/audio-lines';
	import Cast from '@lucide/svelte/icons/cast';
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import Heart from '@lucide/svelte/icons/heart';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import Users from '@lucide/svelte/icons/users';
	import { beforeNavigate, pushState } from '$app/navigation';
	import { page } from '$app/state';
	import {
		forgetArtworkLoaded,
		isArtworkLoaded,
		markArtworkLoaded,
		sizedArtwork
	} from '$lib/visual/artwork';
	import {
		coverFlipKeyframes,
		motionAllowed,
		morphPlayer,
		PANEL_MORPH_EASE,
		PANEL_MORPH_MS
	} from '$lib/visual/playerMorph';
	import { cast } from '$lib/state/cast.svelte';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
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
	import ArtworkRing from './ArtworkRing.svelte';
	import LyricsPane from './LyricsPane.svelte';
	import MeshBackdrop from './MeshBackdrop.svelte';
	import MorphPlayButton from './MorphPlayButton.svelte';
	import Scrubber from './Scrubber.svelte';
	import SpectrumBackdrop from './SpectrumBackdrop.svelte';
	import UpNext from './UpNext.svelte';

	/*
	 * The full-screen player: the mesh of the artwork's colours, the artwork, the names, the wave
	 * seek line and the transport; lyrics or Up Next take the screen in its place. It grows out of
	 * the mini player and folds back into it (playerMorph.ts); a downward drag pulls it away.
	 */
	let { panel = $bindable<'lyrics' | 'queue' | null>(null) }: { panel?: 'lyrics' | 'queue' | null } = $props();

	interface PanelFlipSnapshot {
		col: DOMRect | null;
		cover: DOMRect | null;
		meta: DOMRect | null;
		controls: DOMRect | null;
		wasColumn: boolean;
	}

	let root: HTMLDivElement | undefined = $state();
	let cover: HTMLDivElement | undefined = $state();
	let playerCol: HTMLElement | undefined = $state();
	let metaEl: HTMLDivElement | undefined = $state();
	let controlsEl: HTMLDivElement | undefined = $state();
	let panelEl: HTMLElement | undefined = $state();
	// Up while open, and while folding back after a close.
	let up = $state(false);
	let shownPanel = $state<'lyrics' | 'queue' | null>(null);
	let swapped = $state(false);
	let leavingRect = $state<{ top: number; left: number; width: number; height: number } | null>(null);
	let pulled = 0;
	let drag: { id: number; x: number; y: number; dx: number; dy: number; axis: 'x' | 'y' | null; onCover: boolean } | null =
		null;
	// Which way the next cover slides in: 1 from the right (next), -1 from the left (previous).
	let slideDir = $state<1 | -1>(1);
	let slideReset: ReturnType<typeof setTimeout> | undefined;
	function skipTo(dir: 1 | -1) {
		slideDir = dir;
		player.skip(dir);
		// shortcut: auto-advance after a "previous" within 800ms still slides from the left; track skip origin in the store if that shows.
		clearTimeout(slideReset);
		slideReset = setTimeout(() => (slideDir = 1), 800);
	}
	let prevColumn: boolean | undefined;
	let pendingFlip: PanelFlipSnapshot | null = null;
	let panelAnims: Animation[] = [];

	const track = $derived(player.track);
	const menuKey = 'now-playing';
	const menuOpen = $derived(contextMenu.isOpen(menuKey));
	const liked = $derived(track ? library.isLiked(track.videoId) : false);
	const playing = $derived(player.playing || player.buffering);
	const column = $derived(panel !== null);
	const dualPanel = $derived(panel === 'lyrics' && settings.upNextBesideLyrics);
	const autoHideControls = $derived(panel === 'lyrics' && settings.hideBarInLyrics);
	let barRevealed = $state(false);
	const leavingPanel = $derived(panel === null && shownPanel !== null);

	const transportButton =
		'grid place-items-center rounded-full transition-[background-color,scale] duration-100 ease-out enabled:active:bg-quinary enabled:active:scale-90 disabled:opacity-40';
	// Shuffle and repeat, when on: full white on a soft fill with a dot under it (.ot-toggle).
	const toggle = `${transportButton} ot-toggle size-9 text-tertiary aria-pressed:text-primary`;
	const skip = `${transportButton} size-12 text-primary`;
	const corner = 'absolute z-1 grid size-9 place-items-center rounded-full text-secondary transition-[background-color,color] duration-100 ease-out active:bg-quinary active:text-primary';
	const artworkLayer = 'pointer-events-none absolute inset-0 size-full rounded-[inherit] object-cover opacity-0 transition-opacity duration-300 ease-out';

	function cancelPanelFlip() {
		for (const anim of panelAnims) anim.cancel();
		panelAnims = [];
	}

	function trackLoaded(img: HTMLImageElement, url: string) {
		const show = () => {
			markArtworkLoaded(url);
			img.setAttribute('data-loaded', '');
		};
		if (isArtworkLoaded(url) || (img.complete && img.naturalWidth > 0)) show();
		const onLoad = () => show();
		const onError = () => {
			forgetArtworkLoaded(url);
			if (track?.thumbnail && img.src !== track.thumbnail) {
				img.src = track.thumbnail;
			}
		};
		img.addEventListener('load', onLoad);
		img.addEventListener('error', onError);
		return {
			destroy() {
				img.removeEventListener('load', onLoad);
				img.removeEventListener('error', onError);
			}
		};
	}

	$effect(() => {
		if (player.expanded && track) up = true;
	});

	$effect(() => {
		if (panel !== null) {
			swapped = shownPanel !== null && shownPanel !== panel;
			shownPanel = panel;
			leavingRect = null;
		} else if (shownPanel !== null && (!player.expanded || !motionAllowed())) {
			shownPanel = null;
			swapped = false;
			leavingRect = null;
		}
	});

	$effect.pre(() => {
		const nextCol = column;
		if (!up || !player.expanded) {
			prevColumn = undefined;
			pendingFlip = null;
			return;
		}
		if (prevColumn !== undefined && prevColumn !== nextCol && motionAllowed()) {
			const coverRect = cover?.getBoundingClientRect() ?? null;
			const colRect = playerCol?.getBoundingClientRect() ?? null;
			const metaRect = metaEl?.getBoundingClientRect() ?? null;
			const controlsRect = controlsEl?.getBoundingClientRect() ?? null;
			pendingFlip = {
				col: colRect && colRect.width > 0 ? colRect : null,
				cover: coverRect && coverRect.width > 0 ? coverRect : null,
				meta: metaRect && metaRect.width > 0 ? metaRect : null,
				controls: controlsRect && controlsRect.width > 0 ? controlsRect : null,
				wasColumn: prevColumn
			};
			if (!nextCol && panelEl && root) {
				const r = panelEl.getBoundingClientRect();
				const rr = root.getBoundingClientRect();
				if (r.width > 0 && r.height > 0) {
					leavingRect = {
						top: r.top - rr.top,
						left: r.left - rr.left,
						width: r.width,
						height: r.height
					};
				}
			}
		}
		prevColumn = nextCol;
	});

	$effect(() => {
		const snap = pendingFlip;
		const nextCol = column;
		pendingFlip = null;
		if (!snap) return;
		cancelPanelFlip();

		const isMobile = window.matchMedia('(max-width: 767.98px)').matches;
		const timing: KeyframeAnimationOptions = { duration: PANEL_MORPH_MS, easing: PANEL_MORPH_EASE };

		if (isMobile) {
			if (snap.cover && cover) {
				const coverEl = cover;
				// Avoid a competing CSS scale transition (paused state) while WAAPI flies the cover.
				coverEl.style.transition = 'none';
				const to = coverEl.getBoundingClientRect();
				if (to.width > 0) {
					const toScale = Number.parseFloat(getComputedStyle(coverEl).scale) || 1;
					const startRadius = snap.wasColumn ? 12 : 28;
					const endRadius = nextCol ? 12 : 28;
					const anim = coverEl.animate(
						coverFlipKeyframes(snap.cover, to, startRadius, endRadius, toScale),
						timing
					);
					const restore = () => {
						coverEl.style.transition = '';
					};
					anim.addEventListener('finish', restore, { once: true });
					anim.addEventListener('cancel', restore, { once: true });
					panelAnims.push(anim);
				} else {
					coverEl.style.transition = '';
				}
			}
			if (snap.meta && metaEl) {
				const to = metaEl.getBoundingClientRect();
				const dx = snap.meta.left - to.left;
				const dy = snap.meta.top - to.top;
				if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) {
					panelAnims.push(
						metaEl.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], timing)
					);
				}
			}
			if (snap.controls && controlsEl) {
				const to = controlsEl.getBoundingClientRect();
				const dy = snap.controls.top - to.top;
				if (Math.abs(dy) >= 1) {
					panelAnims.push(
						controlsEl.animate([{ transform: `translateY(${dy}px)` }, { transform: 'none' }], timing)
					);
				}
			}
			return;
		}

		if (snap.col && playerCol) {
			const to = playerCol.getBoundingClientRect();
			const dx = snap.col.left - to.left;
			const dy = snap.col.top - to.top;
			if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) {
				panelAnims.push(
					playerCol.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], {
						duration: 380,
						easing: PANEL_MORPH_EASE
					})
				);
			}
		}
	});

	// Grow out of the mini player on open; fold back into it on close.
	$effect(() => {
		const el = root;
		const opening = player.expanded;
		if (!el || !up) return;
		cancelPanelFlip();
		const done = morphPlayer(el, cover ?? null, opening, pulled);
		el.style.translate = '';
		pulled = 0;
		// A close cut short by opening again rejects, and leaves the player up.
		done.then(
			() => {
				if (!opening) {
					up = false;
					panel = null;
					shownPanel = null;
					swapped = false;
					leavingRect = null;
				}
			},
			() => undefined
		);
	});

	let pushedHistory = false;

	beforeNavigate(({ type }) => {
		// Real route change: do not call history.back() when closing the sheet.
		if (type !== 'popstate') pushedHistory = false;
	});

	// Keep the full player tied to a shallow history entry so Back closes it in place.
	$effect(() => {
		if (player.expanded && track) {
			if (!pushedHistory && !page.state.spotibaiPlayer) {
				pushState('', { spotibaiPlayer: true });
				pushedHistory = true;
			}
		} else if (pushedHistory) {
			pushedHistory = false;
			history.back();
		}
	});

	function onpopstate() {
		if (!history.state?.spotibaiPlayer) {
			pushedHistory = false;
			if (player.expanded) player.expanded = false;
		}
	}

	// Navigating closes it; so does the queue running out.
	$effect(() => {
		void page.url.pathname;
		player.expanded = false;
	});
	$effect(() => {
		if (!track) player.expanded = false;
	});

	$effect(() => {
		const target = contextMenu.target;
		if (target?.kind === 'track' && target.triggerKey === menuKey && (!player.expanded || target.track.videoId !== track?.videoId)) {
			contextMenu.close();
		}
	});

	const isControl = (target: EventTarget | null) =>
		!!(target as HTMLElement | null)?.closest('button, a, input, [data-no-swipe], [data-scrollable]');

	function dragStart(e: PointerEvent) {
		if (e.pointerType !== 'touch' || !player.expanded || isControl(e.target)) return;
		const onCover = !player.isPodcast && !!cover?.contains(e.target as Node);
		drag = { id: e.pointerId, x: e.clientX, y: e.clientY, dx: 0, dy: 0, axis: null, onCover };
	}
	function dragMove(e: PointerEvent) {
		const d = drag;
		if (!d || d.id !== e.pointerId || !root) return;
		const rawX = e.clientX - d.x;
		const rawY = e.clientY - d.y;
		if (!d.axis) {
			if (Math.max(Math.abs(rawX), Math.abs(rawY)) < 8) return;
			// Sideways on the cover skips tracks; anything else pulls the sheet down.
			d.axis = d.onCover && Math.abs(rawX) > Math.abs(rawY) ? 'x' : 'y';
		}
		if (d.axis === 'x') {
			if (!root.hasPointerCapture(e.pointerId)) root.setPointerCapture(e.pointerId);
			d.dx = rawX;
			if (cover) {
				cover.style.transition = 'none';
				cover.style.translate = `${rawX}px 0`;
			}
			return;
		}
		d.dy = Math.max(0, rawY);
		if (d.dy > 8 && !root.hasPointerCapture(e.pointerId)) root.setPointerCapture(e.pointerId);
		root.dataset.dragging = '';
		root.style.translate = `0 ${d.dy}px`;
	}
	function dragEnd(e: PointerEvent) {
		const d = drag;
		if (!d || d.id !== e.pointerId || !root) return;
		drag = null;
		if (d.axis === 'x') {
			const el = cover;
			if (el) {
				const swiped = Math.abs(d.dx) > Math.min(80, el.offsetWidth * 0.25);
				// A committed swipe snaps back instantly; the new cover slides in from that side.
				el.style.transition = swiped ? 'none' : 'translate 0.25s var(--ot-ease-settle)';
				el.style.translate = '';
				setTimeout(() => (el.style.transition = ''), 260);
				if (swiped) skipTo(d.dx < 0 ? 1 : -1);
			}
			return;
		}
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
	}
</script>

<svelte:window {onpopstate} />

{#if up && track}
	<div
		bind:this={root}
		class="fixed inset-0 z-[10000] isolate overflow-hidden text-primary [--art:min(84vw,calc(100dvh-380px),420px)] {player.expanded ? '' : 'pointer-events-none'}"
		role="presentation"
		data-full-screen
		data-paused={!playing || undefined}
		onpointerdown={dragStart}
		onpointermove={(e) => {
			if (autoHideControls) barRevealed = e.clientY >= window.innerHeight - 160;
			dragMove(e);
		}}
		onpointerup={dragEnd}
		onpointercancel={dragEnd}
	>
		<MeshBackdrop artworkUrl={track.thumbnail ?? null} playing={playing && !settings.reducedMotion} />
		<SpectrumBackdrop />

		<div
			class="absolute inset-x-0 top-0 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] transition-opacity duration-250 ease-out md:pt-12 {column
				? 'max-md:pointer-events-none max-md:opacity-0'
				: 'opacity-100'}"
			data-morph-fade
		>
			<button class="{corner} top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] left-5 md:hidden" aria-label="Close" onclick={() => (player.expanded = false)}>
				<ChevronDown size={24} strokeWidth={2.4} />
			</button>
			<div class="ot-playing-from">
				Playing from<br />
				{#if player.sourceHref}
					<a href={player.sourceHref} class="ot-link inline-block max-w-[min(60vw,calc(100vw-216px))] truncate font-bold">
						{player.sourceTitle || track.album?.name || 'Spotibai'}
					</a>
				{:else}
					<strong class="max-w-[min(60vw,calc(100vw-216px))] truncate">{player.sourceTitle || track.album?.name || 'Spotibai'}</strong>
				{/if}
			</div>
			<button
				class="{corner} ot-toggle top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] right-16 aria-pressed:text-primary md:top-12"
				aria-label="Spectrum"
				aria-pressed={settings.seekbarVisualizer}
				onclick={() => settings.setSeekbarVisualizer(!settings.seekbarVisualizer)}
			>
				<AudioLines size={18} />
			</button>
			<a
				href="/together"
				class="{corner} top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] right-5 md:top-12 {together.active ? '!w-auto gap-1.5 px-3 text-key' : ''}"
				aria-label={together.active ? 'Open Listen Together room' : 'Listen Together'}
			>
				<Users size={18} />
				{#if together.active && together.view}
					<span class="type-caption-emphasized">{together.view.members.length}</span>
				{/if}
			</a>
		</div>

		<div
			class="grid h-full px-6 pb-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+72px)] {column
				? dualPanel
					? 'grid-cols-[minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)_auto] items-stretch gap-y-3 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] md:grid-cols-[minmax(320px,420px)_minmax(320px,520px)] md:grid-rows-[minmax(0,1fr)] md:items-center md:justify-center md:gap-x-10 md:pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+72px)] xl:grid-cols-[minmax(300px,380px)_minmax(320px,480px)_minmax(280px,340px)]'
					: 'grid-cols-[minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)_auto] items-stretch gap-y-3 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+14px)] md:grid-cols-[minmax(320px,420px)_minmax(320px,520px)] md:grid-rows-[minmax(0,1fr)] md:items-center md:justify-center md:gap-x-12 md:pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+72px)]'
				: 'grid-cols-[var(--art)] items-center justify-center pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+72px)]'}"
			data-lyrics={column || undefined}
		>
			<section
				bind:this={playerCol}
				class="min-w-0 {column ? 'contents md:flex md:w-(--art) md:flex-col' : 'flex w-(--art) flex-col'}"
				aria-label="Player"
			>
				<div class="{column ? 'row-start-1 flex min-w-0 items-center gap-3.5 md:contents' : 'contents'}">
					<!-- Shrinks a touch while paused, as Apple's does; morphs to upper-left when Queue/Lyrics open on mobile. -->
					<div
						bind:this={cover}
						role="group"
						oncontextmenu={(e) => {
							e.preventDefault();
							contextMenu.openTrack(track, e, { key: menuKey, nowPlaying: true });
						}}
						class="ot-player-cover relative z-20 aspect-square transition-[scale] duration-450 ease-(--ot-ease-settle) motion-reduce:transition-none {column
							? 'size-15 flex-none rounded-[12px] md:size-auto md:w-(--art) md:rounded-[28px]'
							: 'w-(--art) rounded-[28px]'} {playing ? '' : column ? 'md:scale-92' : 'scale-92'}"
					>
						{#if track.thumbnail}
							{#key track.thumbnail}
								{@const glowSrc = sizedArtwork(track.thumbnail, 60)}
								{@const coverSrc = sizedArtwork(track.thumbnail, 600)}
								<div class="absolute inset-0 rounded-[inherit] {slideDir < 0 ? 'ot-slide-prev' : 'ot-slide-next'}">
								<!-- The radiosity glow: a small copy, blurred and saturated, behind the artwork. -->
								<img
									class="{artworkLayer} -z-1 translate-y-2 scale-96 blur-[20px] saturate-200 data-loaded:opacity-40 {column ? 'max-md:!opacity-0' : ''}"
									src={glowSrc}
									alt=""
									referrerpolicy="no-referrer"
									decoding="async"
									use:trackLoaded={glowSrc}
								/>
								<img
									class="{artworkLayer} bg-[#ffffff12] shadow-[0_4px_10px_#0000001a] data-loaded:opacity-100"
									src={coverSrc}
									alt=""
									referrerpolicy="no-referrer"
									decoding="async"
									use:trackLoaded={coverSrc}
								/>
								</div>
							{/key}
						{/if}
						{#if !column && !player.isPodcast}<ArtworkRing />{/if}
						{#if column}
							<button
								type="button"
								class="absolute inset-0 z-1 rounded-[inherit] md:hidden"
								aria-label="Show full artwork"
								onclick={() => (panel = null)}
							></button>
						{/if}
					</div>

					<div
						bind:this={metaEl}
						data-morph-fade
						role="group"
						oncontextmenu={(e) => {
							e.preventDefault();
							contextMenu.openTrack(track, e, { key: menuKey, nowPlaying: true });
						}}
						class="flex min-w-0 flex-1 items-center {column
							? 'md:mt-[clamp(20px,3.2vh,32px)] md:flex-none'
							: 'mt-[clamp(20px,3.2vh,32px)] flex-none'}"
					>
						{#key track.videoId}
							<div class="ot-swap-in flex min-w-0 flex-1 items-center {column ? 'gap-2 md:gap-3' : 'gap-3'}">
								<!-- The title opens the album, each credited name its artist. -->
								<div class="flex min-w-0 flex-1 flex-col gap-0.5">
									<div class="flex min-w-0 items-center gap-2">
										{#if track.album?.id}
											<a
												href="/album/{encodeURIComponent(track.album.id)}"
												class="ot-link min-w-0 truncate {column
													? 'type-[600_16px/20px] md:type-[600_19px/24px]'
													: 'type-[600_19px/24px]'}"
											>{track.title}</a>
										{:else}
											<span
												class="min-w-0 truncate {column
													? 'type-[600_16px/20px] md:type-[600_19px/24px]'
													: 'type-[600_19px/24px]'}"
											>{track.title}</span>
										{/if}
										{#if player.audioBadge && settings.qualityBesideTitle}
											<span
												class="flex-none inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold tracking-wide {player.audioBadge.lossless
													? 'bg-key/20 text-key ring-1 ring-key/40'
													: 'bg-quinary text-secondary'}"
											>
												{player.audioBadge.lossless ? 'Lossless · ' : ''}{player.audioBadge.label}
											</span>
										{/if}
									</div>
									<span class="truncate text-secondary {column ? 'type-callout md:type-title-3' : 'type-title-3'}">
										{#each track.artists as artist, i (`${artist.id}-${i}`)}
											{#if i > 0}{', '}{/if}
											{#if artist.id}<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>{:else}{artist.name}{/if}
										{:else}
											{player.artistText}
										{/each}
									</span>
								</div>
								<button
									type="button"
									class="grid flex-none place-items-center rounded-full bg-quinary text-secondary hover:text-primary active:bg-quaternary aria-expanded:text-primary {column
										? 'size-8 md:size-9'
										: 'size-9'}"
									aria-label="More options for current track"
									aria-haspopup="menu"
									aria-expanded={menuOpen}
									onclick={(event) => {
										if (menuOpen) contextMenu.close();
										else contextMenu.openTrack(track, event, { key: menuKey, nowPlaying: true });
									}}
								>
									<Ellipsis size={18} />
								</button>
								<button
									class="ot-fav grid flex-none place-items-center rounded-full bg-quinary text-primary active:bg-quaternary {column
										? 'size-8 md:size-9'
										: 'size-9'}"
									aria-label={liked ? 'Remove from Liked Songs' : 'Add to Liked Songs'}
									aria-pressed={liked}
									data-liked={liked || undefined}
									onclick={() => void library.toggleLike(track)}
								>
									<Heart size={18} fill={liked ? 'currentColor' : 'none'} class={liked ? 'text-key' : ''} />
								</button>
							</div>
						{/key}
					</div>
				</div>

				<div
					bind:this={controlsEl}
					class="flex min-w-0 flex-col transition-[opacity,transform] duration-250 ease-out {column ? 'row-start-3 md:row-start-auto' : ''} {autoHideControls && !barRevealed ? 'pointer-events-none translate-y-4 opacity-0' : 'translate-y-0 opacity-100'}"
				>
					{#if player.error}
						<p role="status" aria-live="polite" class="mt-2 truncate type-callout text-red">{player.error}</p>
					{/if}
					{#if player.audioBadge && !settings.qualityBesideTitle}
						<div class="mt-2 flex justify-center" data-morph-fade>
							<span
								class="inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-semibold tracking-wide {player.audioBadge.lossless
									? 'bg-key/20 text-key ring-1 ring-key/40'
									: 'bg-quinary text-secondary'}"
							>
								{player.audioBadge.lossless ? 'Lossless · ' : ''}{player.audioBadge.label}
							</span>
						</div>
					{/if}

					<Scrubber />

					<!-- Shuffle, previous (or -15s for podcasts), play/pause, next (or +30s for podcasts), repeat. -->
					<div class="mx-auto mt-[clamp(8px,1.6vh,16px)] flex h-17 w-[min(100%,315px)] items-center justify-between" data-morph-fade>
						<button
							class="{toggle} {player.smartShuffle ? '!text-key' : ''}"
							aria-label={player.smartShuffle ? 'Smart shuffle on' : player.shuffle ? 'Shuffle on' : 'Shuffle off'}
							title={player.smartShuffle ? 'Smart shuffle' : player.shuffle ? 'Shuffle' : 'Shuffle off'}
							aria-pressed={player.shuffle}
							onclick={() => player.toggleShuffle()}
						>
							{#if player.smartShuffle}
								<Sparkles size={22} />
							{:else}
								<ShuffleIcon size={30} />
							{/if}
						</button>
						{#if player.isPodcast}
							<button class="{skip} flex-col gap-0.5" aria-label="Skip back 15 seconds" onclick={() => player.seekBy(-15)}>
								<RotateCcw size={26} />
								<span class="type-[600_10px/10px] text-secondary">15</span>
							</button>
						{:else}
							<button class={skip} aria-label="Previous" onclick={() => skipTo(-1)}>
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
							<button class={skip} aria-label="Next" onclick={() => skipTo(1)}>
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
				</div>
			</section>

			{#if shownPanel}
				{#key shownPanel}
					<section
						bind:this={panelEl}
						class="flex min-h-0 flex-col {leavingPanel
							? 'pointer-events-none absolute z-10 ot-panel-out'
							: 'row-start-2 self-stretch md:row-start-auto md:h-[min(70dvh,560px)] md:self-center'} {!leavingPanel
							? swapped
								? 'ot-panel-swap'
								: 'ot-panel-enter'
							: ''} {shownPanel === 'queue'
							? '[mask-image:linear-gradient(180deg,#000_calc(100%-60px),transparent)]'
							: ''}"
						style:top={leavingPanel && leavingRect ? `${leavingRect.top}px` : undefined}
						style:left={leavingPanel && leavingRect ? `${leavingRect.left}px` : undefined}
						style:width={leavingPanel && leavingRect ? `${leavingRect.width}px` : undefined}
						style:height={leavingPanel && leavingRect ? `${leavingRect.height}px` : undefined}
						aria-label={shownPanel === 'lyrics' ? 'Lyrics' : 'Up Next'}
						aria-hidden={leavingPanel || undefined}
						data-morph-fade
						data-scrollable={shownPanel === 'lyrics' || undefined}
						onanimationend={(e) => {
							if (leavingPanel && e.target === e.currentTarget) {
								shownPanel = null;
								swapped = false;
								leavingRect = null;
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
			{#if dualPanel && !leavingPanel}
				<aside
					class="hidden min-h-0 flex-col xl:flex xl:h-[min(70dvh,560px)] xl:self-center [mask-image:linear-gradient(180deg,#000_calc(100%-60px),transparent)]"
					aria-label="Up Next beside lyrics"
					data-morph-fade
				>
					<UpNext />
				</aside>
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
			class="{corner} ot-toggle bottom-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+20px)] left-1/2 -translate-x-1/2 aria-pressed:text-key"
			aria-label={cast.active ? `Casting to ${cast.active.name}` : 'Cast to device'}
			aria-pressed={cast.connected}
			onclick={() => cast.openSheet()}
		>
			<Cast size={19} />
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
