<!-- Ported from OpenTune (GPL-3.0): web/app/src/pages/IntegrationSettings.tsx (Toggle). Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { settingsUi } from './styles';

	let {
		label,
		detail = '',
		checked,
		disabled = false,
		onchange
	}: { label: string; detail?: string; checked: boolean; disabled?: boolean; onchange: (on: boolean) => void } = $props();
</script>

<label class="{settingsUi.controlRow} {disabled ? 'opacity-50' : ''}">
	<span class={settingsUi.rowText}>
		<span>{label}</span>
		{#if detail}<span class={settingsUi.rowDetail}>{detail}</span>{/if}
	</span>
	<input type="checkbox" class={settingsUi.switch} {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} />
</label>
