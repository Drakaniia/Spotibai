<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/ExplicitBadge.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	let { size = 12 }: { size?: number } = $props();
</script>

<!-- One shape with the letter cut out, so the E shows whatever is behind it. -->
<svg class="ms-1 inline-block shrink-0 align-[-1px] text-secondary" width={size} height={size} viewBox="0 0 12 12" role="img" aria-label="Explicit">
	<path
		fill="currentColor"
		fill-rule="evenodd"
		d="M2.5 0h7A2.5 2.5 0 0 1 12 2.5v7A2.5 2.5 0 0 1 9.5 12h-7A2.5 2.5 0 0 1 0 9.5v-7A2.5 2.5 0 0 1 2.5 0ZM3.9 3v6h4.2V7.75H5.35v-1.15H7.8V5.4H5.35V4.25H8.1V3Z"
	/>
</svg>
