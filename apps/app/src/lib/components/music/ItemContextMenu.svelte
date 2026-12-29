<script lang="ts">
	import { goto } from '$app/navigation';
	import { onNavigate } from '$app/navigation';
	import AlertCircle from '@lucide/svelte/icons/alert-circle';
	import BookmarkMinus from '@lucide/svelte/icons/bookmark-minus';
	import CheckCircle2 from '@lucide/svelte/icons/check-circle-2';
	import CheckSquare from '@lucide/svelte/icons/check-square';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import Download from '@lucide/svelte/icons/download';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import Heart from '@lucide/svelte/icons/heart';
	import Info from '@lucide/svelte/icons/info';
	import ListEnd from '@lucide/svelte/icons/list-end';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import ListStart from '@lucide/svelte/icons/list-start';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Pin from '@lucide/svelte/icons/pin';
	import Play from '@lucide/svelte/icons/play';
	import Plus from '@lucide/svelte/icons/plus';
	import Radio from '@lucide/svelte/icons/radio';
	import Share2 from '@lucide/svelte/icons/share-2';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import UserRound from '@lucide/svelte/icons/user-round';
	import X from '@lucide/svelte/icons/x';
	import { api, isDailyMix, type Track } from '$lib/ipc';
	import { contextMenu, resolveTrackShortcut } from '$lib/state/contextMenu.svelte';
	import { downloads } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { pins } from '$lib/state/pins.svelte';
	import { formatTime, player } from '$lib/state/player.svelte';
	import { selection } from '$lib/state/selection.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import Artwork from '../Artwork.svelte';
	import ExplicitBadge from './ExplicitBadge.svelte';

	let menuEl = $state<HTMLDivElement | null>(null);
	let submenuEl = $state<HTMLDivElement | null>(null);
	let playlistBtnEl = $state<HTMLButtonElement | null>(null);
	let playlistSubOpen = $state(false);
	let creatingPlaylist = $state(false);
	let newPlaylistTitle = $state('');
	let narrowScreen = $state(false);
	let creditsTrack = $state<Track | null>(null);
	let shareNotice = $state('');

	let pos = $state({ left: 0, top: 0 });
	let subPos = $state({ left: 0, top: 0 });

	const target = $derived(contextMenu.target);
	const anchor = $derived(contextMenu.anchor);
	const canStartRadio = $derived(
		target?.kind === 'track' &&
			(!target.nowPlaying || (!target.track.source && !player.live && !player.isPodcast))
	);

	const editablePlaylists = $derived(
		library.snapshot.isRemote
			? library.snapshot.savedPlaylists.map((p) => ({ id: p.id, title: p.title, meta: p.subtitle }))
			: library.snapshot.localPlaylists.map((p) => ({ id: p.id, title: p.title, meta: `${p.trackCount}` }))
	);

	onNavigate(() => {
		contextMenu.close();
		creditsTrack = null;
		shareNotice = '';
	});

	$effect(() => {
		if (!shareNotice) return;
		const timeout = setTimeout(() => (shareNotice = ''), 3000);
		return () => clearTimeout(timeout);
	});

	$effect(() => {
		if (!target || !anchor) {
			playlistSubOpen = false;
			creatingPlaylist = false;
			newPlaylistTitle = '';
			return;
		}
		narrowScreen = typeof window !== 'undefined' && window.innerWidth < 640;

		const reposition = () => {
			if (!menuEl || !anchor) return;
			const rect = menuEl.getBoundingClientRect();
			const pad = 8;
			const vw = window.innerWidth;
			const vh = window.innerHeight;
			let left = anchor.rect ? anchor.rect.right - rect.width : anchor.x;
			let top = anchor.rect ? anchor.rect.bottom + 6 : anchor.y;
			if (anchor.rect && top + rect.height > vh - pad) {
				top = Math.max(pad, anchor.rect.top - rect.height - 6);
			}
			left = Math.max(pad, Math.min(left, vw - rect.width - pad));
			top = Math.max(pad, Math.min(top, vh - rect.height - pad));
			pos = { left, top };
		};

		queueMicrotask(() => {
			reposition();
			const first = menuEl?.querySelector<HTMLElement>('[role="menuitem"]');
			first?.focus();
		});

		const onPointerDown = (e: PointerEvent) => {
			const node = e.target as Node | null;
			if (menuEl?.contains(node) || submenuEl?.contains(node) || anchor.trigger?.contains(node)) return;
			contextMenu.close();
		};
		const onKeyDown = (e: KeyboardEvent) => {
			if (e.key === 'Escape') {
				e.preventDefault();
				closeAndRestoreFocus();
				return;
			}
			const eventTarget = e.target as HTMLElement | null;
			if (
				eventTarget &&
				(eventTarget.tagName === 'INPUT' || eventTarget.tagName === 'TEXTAREA' || eventTarget.isContentEditable)
			) {
				return;
			}
			if (target?.kind !== 'track') return;
			const track = target.track;
			const action = resolveTrackShortcut(e, track);
			if (!action) return;
			e.preventDefault();
			e.stopPropagation();
			if (action === 'playlist') {
				openPlaylistPicker();
			} else if (action === 'like') {
				closeAndRestoreFocus();
				void library.toggleLike(track);
			} else if (action === 'queue') {
				closeAndRestoreFocus();
				player.enqueue(track, false);
			} else if (action === 'radio') {
				if (!canStartRadio) return;
				contextMenu.close();
				void player.startSongRadio(track);
			} else if (action === 'artist') {
				const artistId = track.artists.find((a) => a.id)?.id;
				if (!artistId) return;
				contextMenu.close();
				void goto(`/artist/${encodeURIComponent(artistId)}`);
			} else if (action === 'album') {
				const albumId = track.album?.id;
				if (!albumId) return;
				contextMenu.close();
				void goto(`/album/${encodeURIComponent(albumId)}`);
			}
		};
		const onScroll = () => contextMenu.close();
		const onResize = () => {
			narrowScreen = window.innerWidth < 640;
			reposition();
		};

		document.addEventListener('pointerdown', onPointerDown, true);
		document.addEventListener('keydown', onKeyDown, true);
		window.addEventListener('resize', onResize);
		const scroller = document.getElementById('scrollable-page');
		scroller?.addEventListener('scroll', onScroll, { passive: true });
		return () => {
			document.removeEventListener('pointerdown', onPointerDown, true);
			document.removeEventListener('keydown', onKeyDown, true);
			window.removeEventListener('resize', onResize);
			scroller?.removeEventListener('scroll', onScroll);
		};
	});

	$effect(() => {
		if (!playlistSubOpen || narrowScreen || !playlistBtnEl || !submenuEl) return;
		const btnRect = playlistBtnEl.getBoundingClientRect();
		const subRect = submenuEl.getBoundingClientRect();
		const pad = 8;
		let left = btnRect.right + 4;
		if (left + subRect.width > window.innerWidth - pad) {
			left = Math.max(pad, btnRect.left - subRect.width - 4);
		}
		let top = btnRect.top - 6;
		top = Math.max(pad, Math.min(top, window.innerHeight - subRect.height - pad));
		subPos = { left, top };
	});

	function moveFocus(container: HTMLElement | null, dir: 1 | -1 | 'home' | 'end') {
		if (!container) return;
		const items = Array.from(container.querySelectorAll<HTMLElement>('[role="menuitem"]:not([disabled])'));
		if (!items.length) return;
		if (dir === 'home') {
			items[0]!.focus();
			return;
		}
		if (dir === 'end') {
			items[items.length - 1]!.focus();
			return;
		}
		const idx = items.indexOf(document.activeElement as HTMLElement);
		const next = idx < 0 ? 0 : (idx + dir + items.length) % items.length;
		items[next]!.focus();
	}

	function openPlaylistPicker() {
		playlistSubOpen = true;
		queueMicrotask(() => moveFocus(narrowScreen ? menuEl : submenuEl, 'home'));
	}

	function closeAndRestoreFocus() {
		const trigger = anchor?.trigger;
		contextMenu.close();
		trigger?.focus({ preventScroll: true });
	}

	function onMenuKeydown(e: KeyboardEvent) {
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			moveFocus(menuEl, 1);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			moveFocus(menuEl, -1);
		} else if (e.key === 'Home') {
			e.preventDefault();
			moveFocus(menuEl, 'home');
		} else if (e.key === 'End') {
			e.preventDefault();
			moveFocus(menuEl, 'end');
		} else if (e.key === 'ArrowRight' && document.activeElement === playlistBtnEl) {
			e.preventDefault();
			openPlaylistPicker();
		}
	}

	function onSubmenuKeydown(e: KeyboardEvent) {
		if (creatingPlaylist && e.target instanceof HTMLInputElement) return;
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			moveFocus(submenuEl, 1);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			moveFocus(submenuEl, -1);
		} else if (e.key === 'ArrowLeft') {
			e.preventDefault();
			playlistSubOpen = false;
			playlistBtnEl?.focus();
		}
	}

	async function addTrackToPlaylist(playlistId: string, track: Track) {
		settings.setLastPlaylistId(playlistId);
		const title = editablePlaylists.find((p) => p.id === playlistId)?.title;
		closeAndRestoreFocus();
		await library.addToPlaylist(playlistId, track);
		if (title) shareNotice = `Added to ${title}`;
	}

	async function shareTrack(track: Track) {
		const activeTarget = target;
		const url = `https://music.youtube.com/watch?v=${encodeURIComponent(track.videoId)}`;
		shareNotice = '';
		try {
			if (navigator.share) {
				try {
					await navigator.share({ title: track.title, url });
					return;
				} catch (error) {
					if (error instanceof DOMException && error.name === 'AbortError') return;
				}
			}
			await navigator.clipboard.writeText(url);
			shareNotice = 'Link copied';
		} catch {
			shareNotice = 'Couldn’t copy the link';
		} finally {
			if (target === activeTarget) closeAndRestoreFocus();
		}
	}

	async function createAndAdd(e: SubmitEvent, track: Track) {
		e.preventDefault();
		const title = newPlaylistTitle.trim();
		if (!title) return;
		const activeTarget = target;
		const created = await library.createPlaylist(title);
		await library.addToPlaylist(created.id, track);
		if (target === activeTarget) closeAndRestoreFocus();
	}

	async function playCollection(kind: 'album' | 'playlist' | 'artist', id: string) {
		contextMenu.close();
		try {
			if (kind === 'album') {
				const album = await api.getAlbum(id);
				if (album.tracks.length) player.play(album.tracks[0]!, album.tracks, album.title, `/album/${encodeURIComponent(album.id)}`);
			} else if (kind === 'playlist') {
				const pl = await api.getPlaylist(id);
				if (pl.tracks.length) player.play(pl.tracks[0]!, pl.tracks, pl.title, `/playlist/${encodeURIComponent(pl.id)}`);
			} else {
				const artist = await api.getArtist(id);
				if (artist.topSongs.length) player.play(artist.topSongs[0]!, artist.topSongs, artist.name, `/artist/${encodeURIComponent(artist.id)}`);
			}
		} catch {
			shareNotice = 'Couldn’t load tracks';
		}
	}

	async function queueCollection(kind: 'album' | 'playlist', id: string) {
		contextMenu.close();
		try {
			const tracks = kind === 'album' ? (await api.getAlbum(id)).tracks : (await api.getPlaylist(id)).tracks;
			for (const t of tracks) {
				player.enqueue(t, false);
			}
		} catch {
			shareNotice = 'Couldn’t load tracks';
		}
	}

	async function downloadCollection(kind: 'album' | 'playlist', id: string) {
		contextMenu.close();
		try {
			await enqueueCollectionDownload(kind, id);
		} catch {
			shareNotice = 'Couldn’t load tracks';
		}
	}

	async function enqueueCollectionDownload(kind: 'album' | 'playlist', id: string) {
		if (kind === 'album') {
			const a = await api.getAlbum(id);
			void downloads.enqueueList({
				id: a.id,
				kind: 'album',
				title: a.title,
				subtitle: a.subtitle || 'Album',
				thumbnail: a.thumbnail,
				meta: a.meta,
				tracks: a.tracks
			});
		} else {
			const p = await api.getPlaylist(id);
			void downloads.enqueueList({
				id: p.id,
				kind: 'playlist',
				title: p.title,
				subtitle: p.subtitle || p.meta || 'Playlist',
				thumbnail: p.thumbnail,
				meta: p.meta,
				tracks: p.tracks
			});
		}
	}

	const rowCls =
		'flex w-full items-center gap-2.5 rounded-[10px] px-2.5 py-2 text-left type-callout text-primary hover:bg-quinary focus-visible:bg-quinary focus-visible:outline-none';
	const shortcutCls = 'ml-auto shrink-0 font-sans type-caption-1 text-tertiary';
</script>

{#snippet shortcut(label: string)}
	<kbd class={shortcutCls}>{label}</kbd>
{/snippet}

{#snippet playlistPicker(track: Track)}
	{#if narrowScreen}
		<button
			type="button"
			class="{rowCls} font-medium text-secondary"
			role="menuitem"
			onclick={() => {
				playlistSubOpen = false;
				creatingPlaylist = false;
				queueMicrotask(() => playlistBtnEl?.focus());
			}}
		>
			<ChevronLeft size={15} />
			<span>Back</span>
		</button>
		<div class="my-1 border-t border-[var(--labelDivider)]"></div>
	{/if}
	<div class="max-h-56 overflow-y-auto overscroll-none">
		{#each editablePlaylists as pl (pl.id)}
			<button
				type="button"
				class="{rowCls} justify-between"
				role="menuitem"
				onclick={() => void addTrackToPlaylist(pl.id, track)}
			>
				<span class="truncate">{pl.title}</span>
				{#if pl.meta}<span class="shrink-0 type-caption-1 text-tertiary">{pl.meta}</span>{/if}
			</button>
		{/each}
	</div>
	<div class="my-1 border-t border-[var(--labelDivider)]"></div>
	{#if creatingPlaylist}
		<form class="flex items-center gap-1.5 px-1.5 py-1" onsubmit={(e) => void createAndAdd(e, track)}>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				bind:value={newPlaylistTitle}
				placeholder="Playlist name"
				aria-label="New playlist name"
				class="ot-field h-8 min-w-0 flex-1 px-2.5 type-callout"
				autofocus
			/>
			<button type="submit" class="h-8 shrink-0 rounded-[8px] bg-key-bg px-2.5 type-callout-emphasized text-white">
				Add
			</button>
		</form>
	{:else}
		<button
			type="button"
			class={rowCls}
			role="menuitem"
			onclick={() => (creatingPlaylist = true)}
		>
			<Plus size={15} class="shrink-0 text-secondary" />
			<span>New playlist</span>
		</button>
	{/if}
{/snippet}

{#if target && anchor}
	<div
		bind:this={menuEl}
		role="menu"
		tabindex="-1"
		aria-label="Options"
		class="glass-popover fixed z-[10020] max-h-[calc(100dvh-16px)] w-60 overflow-y-auto overscroll-none rounded-2xl border border-[var(--labelDivider)] p-1.5 shadow-[0_14px_36px_var(--dialogShadowColor)]"
		style="left: {pos.left}px; top: {pos.top}px;"
		onkeydown={onMenuKeydown}
	>
		{#if target.kind === 'track'}
			{@const track = target.track}
			{@const liked = library.isLiked(track.videoId)}
			{@const dl = track.videoId ? downloads.entry(track.videoId) : undefined}
			{@const primaryArtist = track.artists.find((a) => a.id)}

			{#if narrowScreen && playlistSubOpen}
				{@render playlistPicker(track)}
			{:else}
				<button
					bind:this={playlistBtnEl}
					type="button"
					class="{rowCls} justify-between"
					role="menuitem"
					aria-haspopup="menu"
					aria-expanded={playlistSubOpen}
					onmouseenter={() => {
						if (!narrowScreen) playlistSubOpen = true;
					}}
					onclick={(e) => {
						if ((e.ctrlKey || e.metaKey) && settings.lastPlaylistId) {
							const last = editablePlaylists.find((p) => p.id === settings.lastPlaylistId);
							if (last) {
								void addTrackToPlaylist(last.id, track);
								return;
							}
						}
						openPlaylistPicker();
					}}
				>
					<span class="flex items-center gap-2.5">
						<Plus size={15} class="shrink-0 text-secondary" />
						<span>Add to playlist</span>
					</span>
					<span class="flex shrink-0 items-center gap-2">
						{@render shortcut('P')}
						<ChevronRight size={14} class="text-tertiary" />
					</span>
				</button>

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						void library.toggleLike(track);
						closeAndRestoreFocus();
					}}
				>
					<Heart size={15} class="shrink-0 {liked ? 'text-key' : 'text-secondary'}" fill={liked ? 'currentColor' : 'none'} />
					<span>{liked ? 'Remove from Liked Songs' : 'Add to Liked Songs'}</span>
					{@render shortcut('L')}
				</button>

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						player.enqueue(track, true);
						closeAndRestoreFocus();
					}}
				>
					<ListStart size={15} class="shrink-0 text-secondary" />
					<span>Play next</span>
				</button>

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						player.enqueue(track, false);
						closeAndRestoreFocus();
					}}
				>
					<ListEnd size={15} class="shrink-0 text-secondary" />
					<span>Add to queue</span>
					{@render shortcut('Q')}
				</button>

				{#if track.videoId && (!target.nowPlaying || !track.source)}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							if (dl?.state === 'done' || dl?.state === 'queued' || dl?.state === 'downloading') {
								void downloads.removeTrack(track.videoId);
							} else if (dl?.state === 'failed') {
								void downloads.retryTrack(track.videoId);
							} else {
								void downloads.enqueueTrack(track);
							}
							closeAndRestoreFocus();
						}}
					>
						{#if dl?.state === 'done'}
							<CheckCircle2 size={15} class="shrink-0 text-key" />
							<span>Remove download</span>
						{:else if dl?.state === 'queued' || dl?.state === 'downloading'}
							<LoaderCircle size={15} class="shrink-0 animate-spin text-primary" />
							<span>Cancel download</span>
						{:else if dl?.state === 'failed'}
							<AlertCircle size={15} class="shrink-0 text-red" />
							<span>Retry download</span>
						{:else}
							<Download size={15} class="shrink-0 text-secondary" />
							<span>Download</span>
						{/if}
					</button>
				{/if}

				{#if track.videoId && !track.source}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => void shareTrack(track)}
					>
						<Share2 size={15} class="shrink-0 text-secondary" />
						<span>Share</span>
					</button>
				{/if}

				<div class="my-1 border-t border-[var(--labelDivider)]"></div>

				{#if canStartRadio}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							void player.startSongRadio(track);
							closeAndRestoreFocus();
						}}
					>
						<Radio size={15} class="shrink-0 text-secondary" />
						<span>Go to song radio</span>
						{@render shortcut('R')}
					</button>
				{/if}

				{#if primaryArtist?.id}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							const artistId = primaryArtist.id!;
							contextMenu.close();
							void goto(`/artist/${encodeURIComponent(artistId)}`);
						}}
					>
						<UserRound size={15} class="shrink-0 text-secondary" />
						<span>Go to artist</span>
						{@render shortcut('Alt A')}
					</button>
				{/if}

				{#if track.album?.id}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							const albumId = track.album!.id!;
							contextMenu.close();
							void goto(`/album/${encodeURIComponent(albumId)}`);
						}}
					>
						<Disc3 size={15} class="shrink-0 text-secondary" />
						<span>Go to album</span>
						{@render shortcut('A')}
					</button>
				{/if}

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						creditsTrack = track;
						contextMenu.close();
					}}
				>
					<Info size={15} class="shrink-0 text-secondary" />
					<span>View credits</span>
				</button>

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						if (settings.isTrackHidden(track.videoId)) {
							settings.unhideTrack(track.videoId);
							shareNotice = 'Song shown again';
						} else {
							settings.hideTrack(track.videoId, track.title || 'Untitled');
							shareNotice = 'Song hidden';
						}
						closeAndRestoreFocus();
					}}
				>
					<EyeOff size={15} class="shrink-0 text-secondary" />
					<span>{settings.isTrackHidden(track.videoId) ? 'Unhide song' : 'Hide song'}</span>
				</button>

				{#if primaryArtist}
					{@const artistKey = primaryArtist.id ?? primaryArtist.name}
					<button
						type="button"
						class={rowCls}
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							if (settings.isArtistHidden(artistKey)) {
								settings.unhideArtist(artistKey);
								shareNotice = `Unhid ${primaryArtist.name}`;
							} else {
								settings.hideArtist(artistKey, primaryArtist.name);
								shareNotice = `Hid ${primaryArtist.name}`;
							}
							closeAndRestoreFocus();
						}}
					>
						<EyeOff size={15} class="shrink-0 text-secondary" />
						<span>{settings.isArtistHidden(artistKey) ? 'Unhide artist' : `Hide ${primaryArtist.name}`}</span>
					</button>
				{/if}

				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onmouseenter={() => (playlistSubOpen = false)}
					onclick={() => {
						const t = target.track;
						const rem = target.onremove;
						contextMenu.close();
						selection.toggle(t, rem);
					}}
				>
					<CheckSquare size={15} class="shrink-0 text-secondary" />
					<span>Select</span>
				</button>

				{#if target.removable && target.onremove}
					<div class="my-1 border-t border-[var(--labelDivider)]"></div>
					<button
						type="button"
						class="{rowCls} text-red"
						role="menuitem"
						onmouseenter={() => (playlistSubOpen = false)}
						onclick={() => {
							const fn = target.onremove;
							contextMenu.close();
							fn?.();
						}}
					>
						<Trash2 size={15} class="shrink-0" />
						<span>Remove from playlist</span>
					</button>
				{/if}
			{/if}
		{:else}
			{@const item = target.item}
			{@const itemKind = item.kind === 'album' ? 'album' : item.kind === 'playlist' ? 'playlist' : 'artist'}
			{@const saved = library.isSaved(itemKind, item.id)}
			{@const primaryArtist = item.artists.find((a) => a.id)}

			<button
				type="button"
				class={rowCls}
				role="menuitem"
				onclick={() => void playCollection(itemKind, item.id)}
			>
				<Play size={15} class="shrink-0 text-secondary" />
				<span>{itemKind === 'artist' ? 'Play top songs' : 'Play'}</span>
			</button>

			{#if itemKind === 'album' || itemKind === 'playlist'}
				{@const pinned = pins.isPinned(itemKind, item.id)}
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => void queueCollection(itemKind, item.id)}
				>
					<ListPlus size={15} class="shrink-0 text-secondary" />
					<span>Add to queue</span>
				</button>
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => {
						contextMenu.close();
						pins.toggle({
							kind: itemKind,
							id: item.id,
							title: item.title,
							subtitle: item.subtitle,
							thumbnail: item.thumbnail
						});
					}}
				>
					{#if pinned}
						<BookmarkMinus size={15} class="shrink-0 text-key" />
						<span>Unpin</span>
					{:else}
						<Pin size={15} class="shrink-0 text-secondary" />
						<span>Pin</span>
					{/if}
				</button>
			{/if}

			{#if !isDailyMix(item.id)}
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => {
						contextMenu.close();
						void library.toggleSave({
							kind: itemKind,
							id: item.id,
							title: item.title,
							subtitle: item.subtitle,
							thumbnail: item.thumbnail
						});
					}}
				>
					<Heart size={15} class="shrink-0 {saved ? 'text-key' : 'text-secondary'}" fill={saved ? 'currentColor' : 'none'} />
					<span>
						{#if itemKind === 'artist'}
							{saved ? 'Unfollow' : 'Follow'}
						{:else}
							{saved ? 'Remove from Library' : 'Save to Library'}
						{/if}
					</span>
				</button>
			{/if}

			{#if itemKind === 'album' || itemKind === 'playlist'}
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => void downloadCollection(itemKind, item.id)}
				>
					<Download size={15} class="shrink-0 text-secondary" />
					<span>Download</span>
				</button>
			{/if}

			{#if itemKind === 'album' && primaryArtist?.id}
				<div class="my-1 border-t border-[var(--labelDivider)]"></div>
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => {
						contextMenu.close();
						void goto(`/artist/${encodeURIComponent(primaryArtist.id!)}`);
					}}
				>
					<UserRound size={15} class="shrink-0 text-secondary" />
					<span>Go to artist</span>
				</button>
			{:else if itemKind === 'artist'}
				<div class="my-1 border-t border-[var(--labelDivider)]"></div>
				<button
					type="button"
					class={rowCls}
					role="menuitem"
					onclick={() => {
						contextMenu.close();
						void goto(`/artist/${encodeURIComponent(item.id)}`);
					}}
				>
					<UserRound size={15} class="shrink-0 text-secondary" />
					<span>Go to artist</span>
				</button>
			{/if}
		{/if}
	</div>

	{#if !narrowScreen && playlistSubOpen && target.kind === 'track'}
		<div
			bind:this={submenuEl}
			role="menu"
			tabindex="-1"
			aria-label="Add to playlist"
			class="glass-popover fixed z-[10021] w-56 rounded-2xl border border-[var(--labelDivider)] p-1.5 shadow-[0_14px_36px_var(--dialogShadowColor)]"
			style="left: {subPos.left}px; top: {subPos.top}px;"
			onkeydown={onSubmenuKeydown}
		>
			{@render playlistPicker(target.track)}
		</div>
	{/if}
{/if}

<div
	role="status"
	class={shareNotice
		? 'glass-popover fixed bottom-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+32px)] left-1/2 z-[10025] -translate-x-1/2 rounded-xl px-4 py-2 type-callout-emphasized text-primary'
		: 'sr-only'}
>
	{shareNotice}
</div>

{#if creditsTrack}
	<div
		class="fixed inset-0 z-[10030] grid place-items-center bg-scrim p-4"
		role="presentation"
		onclick={(e) => {
			if (e.target === e.currentTarget) creditsTrack = null;
		}}
		onkeydown={(e) => {
			if (e.key === 'Escape') {
				e.preventDefault();
				creditsTrack = null;
			}
		}}
	>
		<div
			role="dialog"
			aria-modal="true"
			aria-labelledby="track-credits-title"
			class="glass-popover w-full max-w-sm rounded-2xl border border-[var(--labelDivider)] p-4 shadow-[0_14px_36px_var(--dialogShadowColor)]"
		>
			<div class="flex items-start gap-3">
				<Artwork src={creditsTrack.thumbnail} width={48} radius="var(--radius-artwork-small)" />
				<div class="min-w-0 flex-1">
					<h2 id="track-credits-title" class="flex min-w-0 items-center type-title-3 text-primary">
						<span class="truncate">{creditsTrack.title}</span>
						{#if creditsTrack.explicit}<ExplicitBadge />{/if}
					</h2>
					<p class="type-caption-1 text-secondary">Credits</p>
				</div>
				<!-- svelte-ignore a11y_autofocus -->
				<button
					type="button"
					aria-label="Close credits"
					autofocus
					class="grid size-7 shrink-0 place-items-center rounded-full text-secondary hover:bg-quinary hover:text-primary"
					onclick={() => (creditsTrack = null)}
				>
					<X size={15} />
				</button>
			</div>

			<dl class="mt-4 space-y-2.5 border-t border-[var(--labelDivider)] pt-3 type-callout">
				{#if creditsTrack.artists.length > 0}
					<div class="flex justify-between gap-4">
						<dt class="shrink-0 text-secondary">Performed by</dt>
						<dd class="min-w-0 text-right text-primary">
							{#each creditsTrack.artists as artist, i (`${artist.name}-${i}`)}
								{#if i > 0}, {/if}
								{#if artist.id}
									<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>
								{:else}
									{artist.name}
								{/if}
							{/each}
						</dd>
					</div>
				{/if}
				{#if creditsTrack.album}
					<div class="flex justify-between gap-4">
						<dt class="shrink-0 text-secondary">Album</dt>
						<dd class="min-w-0 truncate text-right text-primary">
							{#if creditsTrack.album.id}
								<a href="/album/{encodeURIComponent(creditsTrack.album.id)}" class="ot-link">{creditsTrack.album.name}</a>
							{:else}
								{creditsTrack.album.name}
							{/if}
						</dd>
					</div>
				{/if}
				{#if creditsTrack.durationSec !== null}
					<div class="flex justify-between gap-4">
						<dt class="shrink-0 text-secondary">Duration</dt>
						<dd class="text-right text-primary tabular-nums">{formatTime(creditsTrack.durationSec)}</dd>
					</div>
				{/if}
				{#if creditsTrack.plays}
					<div class="flex justify-between gap-4">
						<dt class="shrink-0 text-secondary">Plays</dt>
						<dd class="text-right text-primary">{creditsTrack.plays}</dd>
					</div>
				{/if}
				{#if creditsTrack.videoId}
					<div class="flex justify-between gap-4">
						<dt class="shrink-0 text-secondary">Track ID</dt>
						<dd class="select-all font-mono type-caption-1 text-secondary">{creditsTrack.videoId}</dd>
					</div>
				{/if}
			</dl>
		</div>
	</div>
{/if}
