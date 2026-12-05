<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { settingsUi } from './styles';

	let { href, label, detail = '' }: { href: string; label: string; detail?: string } = $props();
</script>

<!-- A settings row that opens a page of its own (OpenTune's linkRow). -->
<a {href} class={settingsUi.linkRow}>
	<span class={settingsUi.rowText}>
		<span>{label}</span>
		{#if detail}<span class={settingsUi.rowDetail}>{detail}</span>{/if}
	</span>
	<ChevronRight size={18} class={settingsUi.chevron} />
</a>
