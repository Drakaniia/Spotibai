<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import { updater } from '$lib/platform/updater.svelte';

	const working = $derived(updater.status === 'downloading' || updater.status === 'installing');
	const label = $derived(
		updater.status === 'downloading'
			? `Downloading… ${updater.progress ?? 0}%`
			: updater.status === 'installing'
				? 'Opening installer…'
				: updater.status === 'error'
					? 'Try again'
					: 'Update'
	);
</script>

{#if updater.promptOpen}
	<div
		class="fixed inset-0 z-[10002] flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
		role="dialog"
		aria-modal="true"
		aria-label="Update available"
		tabindex="-1"
		onkeydown={(e) => e.key === 'Escape' && !working && updater.dismissPrompt()}
	>
		<div class="w-full max-w-sm rounded-2xl border border-[var(--labelDivider)] bg-[var(--pageBG)] p-5 shadow-2xl">
			<div class="mb-3 flex items-center gap-2.5">
				<Download size={18} class="text-key" />
				<h2 class="type-title-3-emphasized">Update available</h2>
			</div>
			<p class="type-callout text-secondary">
				Spotibai v{updater.availableVersion} is ready. You have v{__APP_VERSION__}.
			</p>
			{#if updater.notes}
				<p class="mt-3 max-h-40 overflow-y-auto overscroll-none whitespace-pre-line text-[12px] text-secondary">{updater.notes}</p>
			{/if}
			{#if working}
				<div class="mt-4 h-1.5 overflow-hidden rounded-full bg-quinary" aria-hidden="true">
					<div class="h-full bg-key-bg transition-[width]" style="width: {updater.progress ?? 0}%"></div>
				</div>
			{/if}
			{#if updater.error}
				<p role="alert" class="mt-3 rounded-lg bg-red/10 px-3 py-2 text-[12px] text-red">{updater.error}</p>
			{/if}
			<div class="mt-5 flex justify-end gap-2">
				<button
					class="rounded-[12px] px-3 py-1.5 type-callout text-secondary transition-colors hover:text-primary disabled:opacity-40"
					disabled={working}
					onclick={() => updater.dismissPrompt()}
				>
					Later
				</button>
				<button
					class="rounded-[12px] bg-key-bg px-3 py-1.5 type-callout-emphasized text-white transition-opacity active:opacity-80 disabled:opacity-60"
					disabled={working}
					onclick={() => void updater.install()}
				>
					{label}
				</button>
			</div>
		</div>
	</div>
{/if}
