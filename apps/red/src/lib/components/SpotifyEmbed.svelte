<script lang="ts">
	import { player } from '$lib/state/player.svelte';
	import X from '@lucide/svelte/icons/x';

	let embed = $state<HTMLIFrameElement>();

	function update(event: MessageEvent) {
		if (event.origin !== location.origin || !embed || event.source !== embed.contentWindow) return;
		const data = event.data;
		if (data?.type !== 'spotify-progress' || typeof data.isPaused !== 'boolean') return;
		player.playing = !data.isPaused;
		player.positionMs = Number(data.position) || 0;
		player.durationMs = Number(data.duration) || 0;
		player.sampledAtMs = performance.now();
	}
</script>
<svelte:window onmessage={update}/>
{#key player.currentTrack?.videoId}
	<div class="spotify-embed">
		<iframe title="Spotify playback" bind:this={embed}
			sandbox="allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox"
			allow="encrypted-media; autoplay; fullscreen; picture-in-picture"
			src={'/spotify-embed.html#'+player.currentTrack?.videoId}></iframe>
		<button aria-label="Close Spotify player" onclick={()=>{
			player.currentTrack=null; player.playing=false; player.expanded=false; player.queueEntries=[]; player.index=-1;
		}}><X size={16}/></button>
	</div>
{/key}
<style>
	.spotify-embed {position:relative;z-index:50;width:min(100%,560px);margin:0 auto;flex:none;padding:0 22px}
	iframe {display:block;width:100%;height:80px;border:0;border-radius:12px}
	button {position:absolute;right:0;top:4px;color:var(--ot-secondary);cursor:pointer}
	@media(max-width:767px){.spotify-embed{margin-bottom:calc(142px + var(--safe-bottom,0px))}}
</style>
