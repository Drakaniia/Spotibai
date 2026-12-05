<!-- Ported from OpenTune (GPL-3.0): web/app/src/pages/AppearanceSettings.tsx (Segmented). Modified for Spotibai, 2026-12-05. -->
<script lang="ts" generics="T extends string">
	import { settingsUi } from './styles';

	let { title, value, options, onchange }: { title: string; value: T; options: [T, string][]; onchange: (v: T) => void } = $props();
</script>

<!-- A row of choices with the picked one raised. -->
<div class="{settingsUi.row} flex-wrap gap-3">
	<span>{title}</span>
	<div class="ot-segmented" role="radiogroup" aria-label={title}>
		{#each options as [v, name] (v)}
			<button role="radio" aria-checked={value === v} onclick={() => onchange(v)}>{name}</button>
		{/each}
	</div>
</div>
