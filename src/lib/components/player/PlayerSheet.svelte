<script lang="ts">
	import { artistLine } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { formatTime, player } from '$lib/state/player.svelte';
	import Artwork from '../Artwork.svelte';
	import Icon from '../Icon.svelte';
	import LyricsPane from './LyricsPane.svelte';

	// Drag-to-dismiss: follow the finger, close past a distance or a fast flick.
	let dragY = $state(0);
	let dragging = $state(false);
	let pickerOpen = $state(false);
	let queueOpen = $state(false);
	let lyricsOpen = $state(false);
	let scrubbing = $state(false);
	let scrubSec = $state(0);
	let startY = 0;
	let startT = 0;

	function down(e: PointerEvent) {
		if ((e.target as HTMLElement).closest('button, input, a, [data-scrollable]')) return;
		dragging = true;
		startY = e.clientY;
		startT = e.timeStamp;
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
	}
	function move(e: PointerEvent) {
		if (dragging) dragY = Math.max(0, e.clientY - startY);
	}
	function up(e: PointerEvent) {
		if (!dragging) return;
		const velocity = dragY / Math.max(1, e.timeStamp - startT);
		if (dragY > 140 || velocity > 0.6) player.expanded = false;
		dragging = false;
		dragY = 0;
	}

	function toggleLyrics() {
		lyricsOpen = !lyricsOpen;
		if (lyricsOpen) {
			queueOpen = false;
			pickerOpen = false;
		}
	}

	function toggleQueue() {
		queueOpen = !queueOpen;
		if (queueOpen) {
			lyricsOpen = false;
			pickerOpen = false;
		}
	}

	const track = $derived(player.track);
	const liked = $derived(track ? library.isLiked(track.videoId) : false);
	const displayPos = $derived(scrubbing ? scrubSec : player.positionSec);
	const duration = $derived(Math.max(1, player.durationSec));
	const progress = $derived(track ? Math.min(1, displayPos / duration) : 0);
	const repeatIcon = $derived(player.repeat === 'one' ? 'repeatOne' : 'repeat');
	const repeatLabel = $derived(
		player.repeat === 'off'
			? 'Repeat off'
			: player.repeat === 'all'
				? 'Repeat all'
				: 'Repeat one'
	);
</script>

<div
	class="fixed inset-0 z-30 flex flex-col overflow-hidden bg-background px-5 pt-[var(--safe-top,env(safe-area-inset-top,0px))] pb-[calc(var(--safe-bottom,env(safe-area-inset-bottom,0px))+16px)] touch-none"
	class:sheet-open={player.expanded}
	class:dragging
	style="--drag: {dragY}px; background-image: {player.backdrop}"
	role="dialog"
	aria-modal="true"
	aria-label="Now playing"
	aria-hidden={!player.expanded}
	inert={!player.expanded}
	onpointerdown={down}
	onpointermove={move}
	onpointerup={up}
	onpointercancel={up}
>
	{#if track}
		<div class="mx-auto mt-2 h-1 w-10 rounded-full bg-on-surface/35"></div>
		<button
			class="absolute top-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] left-2 grid size-12 place-items-center rounded-full active:bg-on-surface/10"
			aria-label="Close player"
			onclick={() => (player.expanded = false)}
		>
			<Icon name="down" size={28} />
		</button>
		<div class="mt-3 px-12 text-center">
			<div class="text-label-md tracking-wider text-on-surface/80 uppercase">Playing from</div>
			<div class="truncate text-title-md text-on-surface">
				{player.sourceTitle || track.album?.name || 'Queue'}
			</div>
		</div>

		{#if lyricsOpen}
			<div class="mt-4 flex items-center gap-3">
				<Artwork
					src={track.thumbnail}
					seed={track.videoId}
					class="size-12 shrink-0 rounded-sm shadow-lg"
				/>
				<div class="min-w-0 flex-1">
					<div class="truncate text-title-lg text-white">{track.title}</div>
					<div class="truncate text-body-md text-on-surface/80">{player.artistText}</div>
				</div>
				<button
					class="grid size-12 shrink-0 place-items-center rounded-full bg-on-surface/15 active:bg-on-surface/25"
					aria-label={liked ? 'Unlike' : 'Like'}
					aria-pressed={liked}
					onclick={() => void library.toggleLike(track)}
				>
					<Icon name={liked ? 'favorite' : 'favoriteOutline'} />
				</button>
				<button
					class="grid size-12 shrink-0 place-items-center rounded-full bg-on-surface/15 active:bg-on-surface/25"
					aria-label="Add to playlist"
					aria-expanded={pickerOpen}
					onclick={() => (pickerOpen = !pickerOpen)}
				>
					<Icon name="playlistAdd" />
				</button>
			</div>

			<div class="mt-3 flex min-h-0 flex-1 flex-col">
				<LyricsPane {track} visible={player.expanded && lyricsOpen} />
			</div>
		{:else if queueOpen}
			<div class="mt-4 flex min-h-0 flex-1 flex-col rounded-md bg-surface-container/90 p-3">
				<div class="mb-2 flex items-center justify-between gap-2">
					<span class="text-title-sm">Up next ({player.queueEntries.length})</span>
					<div class="flex items-center gap-1">
						<button
							class="grid size-12 place-items-center rounded-full {player.shuffle
								? 'bg-on-surface/20 text-on-surface'
								: 'text-on-surface/80'}"
							aria-label="Shuffle"
							aria-pressed={player.shuffle}
							onclick={() => player.toggleShuffle()}
						>
							<Icon name="shuffle" size={20} />
						</button>
						<button
							class="grid size-12 place-items-center rounded-full {player.repeat !== 'off'
								? 'bg-on-surface/20 text-on-surface'
								: 'text-on-surface/80'}"
							aria-label={repeatLabel}
							aria-pressed={player.repeat !== 'off'}
							onclick={() => player.cycleRepeat()}
						>
							<Icon name={repeatIcon} size={20} />
						</button>
					</div>
				</div>
				<div data-scrollable class="flex-1 overflow-y-auto overscroll-contain touch-pan-y">
					{#each player.queueEntries as entry, i (entry.entryId)}
						{@const active = i === player.index}
						<div
							class="flex items-center gap-2 rounded-sm px-2 py-1 {active ? 'bg-on-surface/15' : ''}"
						>
							<button
								class="flex min-h-12 min-w-0 flex-1 items-center gap-2.5 text-left"
								onclick={() => player.jump(i)}
							>
								<Artwork
									src={entry.track.thumbnail}
									seed={entry.track.videoId}
									class="size-10 shrink-0 rounded-sm"
								/>
								<div class="min-w-0 flex-1">
									<div class="truncate text-body-md font-medium" class:text-primary={active}>
										{entry.track.title}
									</div>
									<div class="truncate text-body-sm text-on-surface-variant">
										{artistLine(entry.track.artists, 'Unknown artist')}
									</div>
								</div>
							</button>
							<button
								class="grid size-12 shrink-0 place-items-center rounded-full text-on-surface/80"
								aria-label={`Remove ${entry.track.title} from queue`}
								onclick={() => player.removeFromQueue(i)}
							>
								<Icon name="close" size={18} />
							</button>
						</div>
					{/each}
				</div>
			</div>
		{:else}
			<div class="flex flex-1 items-center py-4">
				<Artwork
					src={track.thumbnail}
					seed={track.videoId}
					class="mx-auto aspect-square w-full max-w-[360px] rounded-cover shadow-2xl"
				/>
			</div>
		{/if}

		{#if !lyricsOpen}
			<div class="mt-3 flex items-center gap-3">
				<div class="min-w-0 flex-1">
					<div class="truncate text-headline-sm text-white">{track.title}</div>
					<div class="truncate text-title-md font-normal text-on-surface/80">{player.artistText}</div>
				</div>
				<button
					class="grid size-12 shrink-0 place-items-center rounded-full bg-on-surface/15 active:bg-on-surface/25"
					aria-label={liked ? 'Unlike' : 'Like'}
					aria-pressed={liked}
					onclick={() => void library.toggleLike(track)}
				>
					<Icon name={liked ? 'favorite' : 'favoriteOutline'} />
				</button>
				<button
					class="grid size-12 shrink-0 place-items-center rounded-full bg-on-surface/15 active:bg-on-surface/25"
					aria-label="Add to playlist"
					aria-expanded={pickerOpen}
					onclick={() => (pickerOpen = !pickerOpen)}
				>
					<Icon name="playlistAdd" />
				</button>
			</div>
		{/if}

		{#if player.error}
			<div
				role="status"
				aria-live="polite"
				class="mt-2 truncate rounded-sm bg-black/45 px-3 py-1.5 text-label-md text-on-surface"
			>
				{player.error}
			</div>
		{:else if player.buffering}
			<div role="status" aria-live="polite" class="mt-2 text-label-md text-on-surface/80">
				Buffering…
			</div>
		{/if}

		{#if pickerOpen}
			{@const targetPlaylists = library.snapshot.isRemote
				? library.snapshot.savedPlaylists.map((p) => ({ id: p.id, title: p.title, meta: p.subtitle }))
				: library.snapshot.localPlaylists.map((p) => ({
						id: p.id,
						title: p.title,
						meta: String(p.trackCount)
					}))}
			<div class="mt-3 rounded-md bg-surface-container/95 p-3">
				<div class="mb-1 flex items-center justify-between text-label-md text-on-surface-variant">
					<span>{library.snapshot.isRemote ? 'Add to playlist' : 'Add to local playlist'}</span>
					<button
						class="flex h-12 items-center px-3 text-title-sm text-on-surface"
						onclick={() => (pickerOpen = false)}
					>
						Done
					</button>
				</div>
				{#if targetPlaylists.length === 0}
					<div class="text-body-sm text-on-surface-variant">Create a playlist in Library first.</div>
				{:else}
					<div data-scrollable class="flex max-h-32 flex-col gap-1 overflow-y-auto touch-pan-y">
						{#each targetPlaylists as pl (pl.id)}
							<button
								class="flex min-h-12 items-center justify-between rounded-sm px-2.5 py-2 text-left text-body-md active:bg-on-surface/10"
								onclick={() => {
									void library.addToPlaylist(pl.id, track);
									pickerOpen = false;
								}}
							>
								<span class="truncate">{pl.title}</span>
								{#if pl.meta}
									<span class="shrink-0 pl-2 text-label-sm text-on-surface-variant">{pl.meta}</span>
								{/if}
							</button>
						{/each}
					</div>
				{/if}
			</div>
		{/if}

		<input
			class="seek mt-3 w-full"
			type="range"
			min="0"
			max={duration}
			value={displayPos}
			style="--p: {progress * 100}%"
			aria-label="Seek"
			aria-valuetext={`${formatTime(displayPos)} of ${formatTime(duration)}`}
			onpointerdown={() => {
				scrubbing = true;
				scrubSec = player.positionSec;
			}}
			oninput={(e) => {
				scrubbing = true;
				scrubSec = +e.currentTarget.value;
			}}
			onchange={(e) => {
				scrubbing = false;
				player.seek(+e.currentTarget.value);
			}}
		/>
		<div class="mt-0.5 flex justify-between text-label-md text-on-surface/80 tabular-nums">
			<span>{formatTime(displayPos)}</span>
			<span>-{formatTime(Math.max(0, duration - displayPos))}</span>
		</div>

		<div class="mt-3 flex items-center justify-evenly">
			<button
				class="grid size-16 place-items-center transition-transform active:scale-90"
				aria-label="Previous"
				onclick={() => player.skip(-1)}
			>
				<Icon name="rewind" size={46} />
			</button>
			<button
				class="grid size-20 place-items-center transition-transform active:scale-90"
				class:opacity-60={player.buffering}
				aria-label={player.playing ? 'Pause' : 'Play'}
				onclick={() => player.toggle()}
			>
				<Icon name={player.playing ? 'pause' : 'play'} size={62} />
			</button>
			<button
				class="grid size-16 place-items-center transition-transform active:scale-90"
				aria-label="Next"
				onclick={() => player.skip(1)}
			>
				<Icon name="forward" size={46} />
			</button>
		</div>

		<div class="mt-3 flex items-center justify-around text-on-surface/80">
			<button
				class="grid size-12 place-items-center rounded-full active:bg-on-surface/10 {lyricsOpen
					? 'bg-on-surface/20 text-white'
					: ''}"
				aria-label="Lyrics"
				aria-pressed={lyricsOpen}
				onclick={toggleLyrics}
			>
				<Icon name="lyrics" size={22} />
			</button>
			<button
				class="grid size-12 place-items-center rounded-full active:bg-on-surface/10 {player.shuffle
					? 'bg-on-surface/20 text-white'
					: ''}"
				aria-label="Shuffle"
				aria-pressed={player.shuffle}
				onclick={() => player.toggleShuffle()}
			>
				<Icon name="shuffle" size={22} />
			</button>
			<button
				class="grid size-12 place-items-center rounded-full active:bg-on-surface/10 {player.repeat !== 'off'
					? 'bg-on-surface/20 text-white'
					: ''}"
				aria-label={repeatLabel}
				aria-pressed={player.repeat !== 'off'}
				onclick={() => player.cycleRepeat()}
			>
				<Icon name={repeatIcon} size={22} />
			</button>
			<button
				class="grid size-12 place-items-center rounded-full active:bg-on-surface/10 {queueOpen
					? 'bg-on-surface/20 text-white'
					: ''}"
				aria-label="Queue"
				aria-pressed={queueOpen}
				onclick={toggleQueue}
			>
				<Icon name="queue" size={22} />
			</button>
		</div>
	{/if}
</div>

<style>
	/* Sheet rises from the bottom; spring approximated (critically damped, stiffness ~400). */
	div[role='dialog'] {
		transform: translateY(100%);
		transition: transform 420ms cubic-bezier(0.2, 0.9, 0.3, 1);
	}
	div[role='dialog'].sheet-open {
		transform: translateY(var(--drag));
	}
	div[role='dialog'].dragging {
		transition: none;
	}

	.seek {
		appearance: none;
		height: 36px;
		background: transparent;
	}
	.seek::-webkit-slider-runnable-track {
		height: 4px;
		border-radius: 2px;
		background: linear-gradient(90deg, #fff var(--p), rgb(255 255 255 / 0.28) var(--p));
	}
	.seek::-webkit-slider-thumb {
		appearance: none;
		margin-top: -7px;
		width: 18px;
		height: 18px;
		border-radius: 50%;
		background: #fff;
	}
</style>
