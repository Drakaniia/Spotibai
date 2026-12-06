<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/icons/Transport.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import type { SVGAttributes } from 'svelte/elements';

	let { size = 24, ...rest }: SVGAttributes<SVGSVGElement> & { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="2 0 28 28" fill="currentColor" aria-hidden="true" {...rest}>
	<path d="M10.345 23.287c.415 0 .763-.15 1.22-.407l12.742-7.404c.838-.481 1.178-.855 1.178-1.46 0-.599-.34-.972-1.178-1.462L11.565 5.158c-.457-.265-.805-.407-1.22-.407-.789 0-1.345.606-1.345 1.57V21.71c0 .971.556 1.577 1.345 1.577z" />
</svg>
