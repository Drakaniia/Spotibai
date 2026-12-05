<script lang="ts">
	let {
		src = null,
		seed = '',
		alt = '',
		class: cls = ''
	}: {
		src?: string | null;
		seed?: string;
		alt?: string;
		class?: string;
	} = $props();

	let failed = $state(false);

	$effect(() => {
		src;
		failed = false;
	});

	const PALETTE: [string, string][] = [
		['#b2382f', '#2b0f0c'],
		['#43348a', '#120d26'],
		['#2a4f7a', '#0a1626'],
		['#2f6a5a', '#0c201b'],
		['#8a5a44', '#1f120d'],
		['#8a2f4f', '#260b15']
	];

	function colorsFor(key: string): [string, string] {
		let h = 0;
		for (let i = 0; i < key.length; i++) h = (h * 31 + key.charCodeAt(i)) | 0;
		return PALETTE[Math.abs(h) % PALETTE.length]!;
	}

	const fallback = $derived(colorsFor(seed || src || 'spotibai'));
</script>

<div
	class="relative shrink-0 overflow-hidden bg-surface-container-high {cls}"
	style="background: linear-gradient(135deg, {fallback[0]}, {fallback[1]})"
>
	{#if src && !failed}
		<img
			{src}
			{alt}
			loading="lazy"
			referrerpolicy="no-referrer"
			class="size-full object-cover"
			onerror={() => (failed = true)}
		/>
	{/if}
</div>
