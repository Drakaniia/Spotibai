<script lang="ts">
	import Cast from '@lucide/svelte/icons/cast';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Speaker from '@lucide/svelte/icons/speaker';
	import Tv from '@lucide/svelte/icons/tv';
	import Volume2 from '@lucide/svelte/icons/volume-2';
	import X from '@lucide/svelte/icons/x';
	import { cast } from '$lib/state/cast.svelte';

	const snap = $derived(cast.snapshot);
</script>

{#if cast.sheetOpen}
	<div
		class="fixed inset-0 z-[10001] flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
		role="dialog"
		aria-modal="true"
		aria-label="Cast to device"
		tabindex="-1"
		onclick={(e) => e.target === e.currentTarget && cast.closeSheet()}
		onkeydown={(e) => e.key === 'Escape' && cast.closeSheet()}
	>
		<div class="w-full max-w-md rounded-2xl border border-[var(--labelDivider)] bg-[var(--pageBG)] p-5 shadow-2xl">
			<div class="mb-4 flex items-center justify-between">
				<div class="flex items-center gap-2.5">
					<Cast size={18} class={snap.active ? 'text-key' : 'text-secondary'} />
					<h2 class="type-title-3-emphasized">Cast to device</h2>
				</div>
				<div class="flex items-center gap-1">
					<button
						class="grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary disabled:opacity-40"
						aria-label="Scan for devices"
						disabled={snap.scanning}
						onclick={() => void cast.scan()}
					>
						<RefreshCw size={16} class={snap.scanning ? 'animate-spin' : ''} />
					</button>
					<button
						class="grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary"
						aria-label="Close cast dialog"
						onclick={() => cast.closeSheet()}
					>
						<X size={18} />
					</button>
				</div>
			</div>

			{#if snap.active}
				<div class="mb-4 rounded-xl bg-quinary p-3.5">
					<div class="flex items-center justify-between gap-3">
						<div class="min-w-0">
							<p class="truncate text-[14px] font-semibold text-primary">{snap.active.name}</p>
							<p class="text-[12px] text-secondary">
								{snap.active.kind === 'chromecast' ? 'Chromecast' : 'DLNA'} · {snap.status.state}
							</p>
						</div>
						<button
							class="rounded-full bg-quaternary px-3 py-1.5 text-[12px] font-medium text-primary hover:bg-tertiary/30"
							onclick={() => void cast.disconnect()}
						>
							Stop casting
						</button>
					</div>
					<label class="mt-3 flex items-center gap-2.5 text-secondary">
						<Volume2 size={15} class="flex-none" />
						<input
							type="range"
							min="0"
							max="1"
							step="0.02"
							value={snap.status.volume}
							aria-label="Cast device volume"
							class="h-1.5 w-full accent-[var(--ot-seed)]"
							oninput={(e) => void cast.setVolume(Number((e.currentTarget as HTMLInputElement).value))}
						/>
						<span class="w-8 text-right text-[11px] tabular-nums">{Math.round(snap.status.volume * 100)}%</span>
					</label>
				</div>
			{/if}

			{#if snap.error}
				<p role="alert" class="mb-3 rounded-lg bg-red/10 px-3 py-2 text-[12px] text-red">{snap.error}</p>
			{/if}

			<div class="flex max-h-64 flex-col gap-1 overflow-y-auto overscroll-none">
				{#if snap.devices.length === 0}
					<p class="py-8 text-center text-[13px] text-secondary">
						{snap.scanning ? 'Looking for Chromecast and DLNA devices on your Wi-Fi…' : 'No cast devices found on this network.'}
					</p>
				{:else}
					{#each snap.devices as device (device.id)}
						{@const isCurrent = snap.active?.id === device.id}
						<button
							class="flex items-center gap-3 rounded-xl px-3 py-2.5 text-left transition-colors hover:bg-quinary disabled:opacity-50 {isCurrent ? 'bg-quinary text-key' : 'text-primary'}"
							disabled={snap.connecting || isCurrent}
							onclick={() => void cast.connect(device)}
						>
							{#if device.kind === 'chromecast'}
								<Tv size={18} class="flex-none" />
							{:else}
								<Speaker size={18} class="flex-none" />
							{/if}
							<span class="min-w-0 flex-1">
								<span class="block truncate text-[14px] font-medium">{device.name}</span>
								<span class="block truncate text-[12px] text-secondary">
									{device.kind === 'chromecast' ? 'Chromecast' : 'DLNA'}{device.model ? ` · ${device.model}` : ''}
								</span>
							</span>
							{#if isCurrent}
								<span class="text-[11px] font-semibold uppercase">Active</span>
							{/if}
						</button>
					{/each}
				{/if}
			</div>
		</div>
	</div>
{/if}
