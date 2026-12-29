<script lang="ts">
	import { setContext } from 'svelte';
	import type { Snippet } from 'svelte';
	import type { Track } from '$lib/ipc';
	import { settings } from '$lib/state/settings.svelte';
	import NearViewport from './NearViewport.svelte';

	let { tracks, rowHeight = 56, class: className = '', children }: {
		tracks: Track[];
		rowHeight?: number;
		class?: string;
		children: Snippet<[Track, number]>;
	} = $props();

	const batchSize = 16;
	const visibleTracks = $derived(tracks.filter((t) => !settings.isHidden(t)));

	setContext('spotibai:tracklist', () => visibleTracks);
</script>

<div class="px-(--body-gutter) {className}" role="list">
	{#each Array(Math.ceil(visibleTracks.length / batchSize)) as _, batch (batch)}
		{@const start = batch * batchSize}
		<NearViewport height={Math.min(batchSize, visibleTracks.length - start) * rowHeight}>
			{#each visibleTracks.slice(start, start + batchSize) as track, i (track.setVideoId ?? track.videoId)}
				{@render children(track, start + i)}
			{/each}
		</NearViewport>
	{/each}
</div>
