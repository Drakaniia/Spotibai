<script lang="ts">
	import Cast from '@lucide/svelte/icons/cast';
	import Heart from '@lucide/svelte/icons/heart';
	import Maximize2 from '@lucide/svelte/icons/maximize-2';
	import PictureInPicture2 from '@lucide/svelte/icons/picture-in-picture-2';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import { cast } from '$lib/state/cast.svelte';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import Artwork from '../Artwork.svelte';
	import BackwardIcon from '../icons/BackwardIcon.svelte';
	import ForwardIcon from '../icons/ForwardIcon.svelte';
	import LyricsIcon from '../icons/LyricsIcon.svelte';
	import PauseIcon from '../icons/PauseIcon.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';
	import RepeatIcon from '../icons/RepeatIcon.svelte';
	import RepeatOneIcon from '../icons/RepeatOneIcon.svelte';
	import ShuffleIcon from '../icons/ShuffleIcon.svelte';
	import UpNextIcon from '../icons/UpNextIcon.svelte';
	import BarMenus from '../player/BarMenus.svelte';
	import Scrubber from '../player/Scrubber.svelte';
	import VolumeControl from '../player/VolumeControl.svelte';

	let {
		lyricsOpen = false,
		queueOpen = false,
		onToggleLyrics,
		onToggleQueue,
		onToggleMini
	}: {
		lyricsOpen?: boolean;
		queueOpen?: boolean;
		onToggleLyrics: () => void;
		onToggleQueue: () => void;
		onToggleMini?: () => void;
	} = $props();

	const track = $derived(player.track);
	const liked = $derived(track ? library.isLiked(track.videoId) : false);
	const iconBtn =
		'grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary active:scale-95 disabled:opacity-40';
</script>

<footer
	class="ot-playerbar relative z-20 hidden h-[78px] flex-none grid-cols-[minmax(220px,1fr)_minmax(340px,1.5fr)_minmax(220px,1fr)] items-center gap-4 border-t border-[var(--labelDivider)] px-4 select-none md:grid"
	aria-label="Player bar"
	oncontextmenu={(e) => {
		if (!track) return;
		e.preventDefault();
		contextMenu.openTrack(track, e, { key: `player-bar:${track.videoId}`, nowPlaying: true });
	}}
>
	<!-- Left: artwork, title/artist, like -->
	<div
		class="flex min-w-0 items-center gap-3"
		role={track ? 'group' : undefined}
	>
		{#if track}
			<button
				class="group relative size-11 flex-none overflow-hidden rounded-[6px] transition-transform active:scale-95"
				aria-label="Open Now Playing"
				onclick={() => (player.expanded = true)}
			>
				<Artwork src={track.thumbnail} width={44} radius="6px" />
			</button>
			<div class="flex min-w-0 flex-1 flex-col">
				<div class="flex min-w-0 items-center gap-1.5">
					{#if track.album?.id}
						<a href="/album/{encodeURIComponent(track.album.id)}" class="ot-link min-w-0 truncate text-[13px] font-semibold text-primary">
							{track.title}
						</a>
					{:else}
						<button class="min-w-0 truncate text-left text-[13px] font-semibold text-primary hover:underline" onclick={() => (player.expanded = true)}>
							{track.title}
						</button>
					{/if}
					{#if player.audioBadge && settings.qualityBesideTitle}
						<span
							class="flex-none rounded px-1.5 py-px text-[10px] font-semibold tracking-wide {player.audioBadge.lossless
								? 'bg-key/15 text-key'
								: 'bg-quinary text-tertiary'}"
						>
							{player.audioBadge.lossless ? 'Lossless · ' : ''}{player.audioBadge.label}
						</span>
					{/if}
				</div>
				<span class="truncate text-[12px] {player.error ? 'text-red' : 'text-secondary'}" title={player.error ?? undefined}>
					{#if player.error}
						{player.error}
					{:else}
						{#each track.artists as artist, i (`${artist.id}-${i}`)}
							{#if i > 0}{', '}{/if}
							{#if artist.id}<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>{:else}{artist.name}{/if}
						{:else}
							{player.artistText}
						{/each}
						{#if player.sourceHref && player.sourceTitle}
							<span class="mx-1 text-tertiary">·</span><a href={player.sourceHref} class="ot-link text-tertiary hover:text-primary" title="Go to {player.sourceTitle}">{player.sourceTitle}</a>
						{/if}
					{/if}
				</span>
				{#if player.audioBadge && !settings.qualityBesideTitle}
					<span
						class="mt-0.5 self-start rounded px-1.5 py-px text-[10px] font-semibold tracking-wide {player.audioBadge.lossless
							? 'bg-key/15 text-key'
							: 'bg-quinary text-tertiary'}"
					>
						{player.audioBadge.lossless ? 'Lossless · ' : ''}{player.audioBadge.label}
					</span>
				{/if}
			</div>
			<button
				class="grid size-8 flex-none place-items-center rounded-full transition-colors hover:bg-quinary {liked
					? 'text-key'
					: 'text-secondary hover:text-primary'}"
				aria-label={liked ? 'Remove from Liked Songs' : 'Add to Liked Songs'}
				aria-pressed={liked}
				onclick={() => void library.toggleLike(track)}
			>
				<Heart size={16} fill={liked ? 'currentColor' : 'none'} />
			</button>
		{:else}
			<div class="flex items-center gap-3 text-tertiary">
				<div class="size-11 rounded-[6px] bg-quinary"></div>
				<span class="text-[13px]">Nothing playing</span>
			</div>
		{/if}
	</div>

	<!-- Center: transport + scrubber -->
	<div class="mx-auto flex w-full max-w-[540px] flex-col items-center justify-center gap-1">
		<div class="flex items-center gap-3">
			<button
				class="{iconBtn} aria-pressed:text-key"
				aria-label={player.smartShuffle ? 'Smart shuffle on' : player.shuffle ? 'Shuffle on' : 'Shuffle off'}
				title={player.smartShuffle ? 'Smart shuffle' : player.shuffle ? 'Shuffle' : 'Shuffle off'}
				aria-pressed={player.shuffle}
				disabled={!track}
				onclick={() => player.toggleShuffle()}
			>
				{#if player.smartShuffle}
					<Sparkles size={16} />
				{:else}
					<ShuffleIcon size={18} />
				{/if}
			</button>
			<button class={iconBtn} aria-label="Previous" disabled={!track} onclick={() => player.skip(-1)}>
				<BackwardIcon size={20} />
			</button>
			<button
				class="grid size-9 place-items-center rounded-full bg-primary text-[var(--pageBG)] transition-transform hover:scale-105 active:scale-95 disabled:opacity-40"
				class:opacity-70={player.buffering}
				aria-label={player.playing ? 'Pause' : 'Play'}
				disabled={!track}
				onclick={() => player.toggle()}
			>
				{#if player.playing}<PauseIcon size={20} />{:else}<PlayIcon size={20} />{/if}
			</button>
			<button class={iconBtn} aria-label="Next" disabled={!track} onclick={() => player.skip(1)}>
				<ForwardIcon size={20} />
			</button>
			<button
				class="{iconBtn} aria-pressed:text-key"
				aria-label="Repeat"
				aria-pressed={player.repeat !== 'off'}
				disabled={!track}
				onclick={() => player.cycleRepeat()}
			>
				{#if player.repeat === 'one'}<RepeatOneIcon size={18} />{:else}<RepeatIcon size={18} />{/if}
			</button>
		</div>
		<div class="w-full">
			<Scrubber compact />
		</div>
	</div>

	<!-- Right: volume, lyrics, queue, expand -->
	<div class="flex items-center justify-end gap-1.5">
		<VolumeControl />
		<BarMenus />
		<button
			class="{iconBtn} aria-pressed:bg-quinary aria-pressed:text-key"
			aria-label={cast.active ? `Casting to ${cast.active.name}` : 'Cast to device'}
			title={cast.active ? `Casting to ${cast.active.name}` : 'Cast to device'}
			aria-pressed={cast.connected}
			onclick={() => cast.openSheet()}
		>
			<Cast size={17} />
		</button>
		<button
			class="{iconBtn} aria-pressed:bg-quinary aria-pressed:text-key"
			aria-label="Lyrics"
			title="Lyrics"
			aria-pressed={lyricsOpen}
			disabled={!track}
			onclick={onToggleLyrics}
		>
			<LyricsIcon size={19} />
		</button>
		<button
			class="{iconBtn} aria-pressed:bg-quinary aria-pressed:text-key"
			aria-label="Queue"
			title="Queue"
			aria-pressed={queueOpen}
			onclick={onToggleQueue}
		>
			<UpNextIcon size={19} />
		</button>
		{#if onToggleMini}
			<button
				class={iconBtn}
				aria-label="Mini player"
				title="Mini player"
				onclick={onToggleMini}
			>
				<PictureInPicture2 size={16} />
			</button>
		{/if}
		<button
			class={iconBtn}
			aria-label="Now Playing"
			title="Open Now Playing"
			disabled={!track}
			onclick={() => (player.expanded = true)}
		>
			<Maximize2 size={16} />
		</button>
	</div>
</footer>

<style>
	.ot-playerbar {
		background: color-mix(in srgb, var(--pageBG) 78%, transparent);
		-webkit-backdrop-filter: blur(28px) saturate(1.4);
		backdrop-filter: blur(28px) saturate(1.4);
	}
	:global(:root[data-window-material="mica"]) .ot-playerbar,
	:global(:root[data-window-material="acrylic"]) .ot-playerbar {
		background: color-mix(in srgb, var(--pageBG) 44%, transparent);
	}
</style>
