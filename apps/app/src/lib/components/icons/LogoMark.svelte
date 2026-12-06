<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/icons/LogoMark.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { MARK_PATH } from './mark';

	/**
	 * Spotibai's mark: the white bars on their black tile. [bare] is the bars alone, without the
	 * tile, in currentColor so it follows the text colour it sits in, drawn from the square box
	 * around them.
	 */
	let { size = 20, class: className = '', bare = false }: { size?: number; class?: string; bare?: boolean } =
		$props();
</script>

<span aria-hidden="true" class={className} style="display: inline-flex; width: {size}px; height: {size}px">
	{#if bare}
		<svg xmlns="http://www.w3.org/2000/svg" viewBox="17 17 74 74" width="100%" height="100%">
			<path d={MARK_PATH} fill="currentColor" />
		</svg>
	{:else}
		<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 108 108" width="100%" height="100%">
			<rect width="108" height="108" rx="30" fill="#000" />
			<path d={MARK_PATH} fill="#fff" />
		</svg>
	{/if}
</span>
