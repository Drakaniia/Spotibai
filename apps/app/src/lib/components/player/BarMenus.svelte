<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Headphones from '@lucide/svelte/icons/headphones';
	import Moon from '@lucide/svelte/icons/moon';
	import { audioOutput } from '$lib/state/audioOutput.svelte';
	import { SLEEP_CHOICES, sleepTimer } from '$lib/state/sleepTimer.svelte';

	let open = $state<'sleep' | 'output' | null>(null);
	let root: HTMLDivElement | undefined = $state();

	const btn =
		'grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary active:scale-95 aria-pressed:bg-quinary aria-pressed:text-key';
	const row =
		'flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-[13px] text-primary transition-colors hover:bg-quinary';

	function toggle(which: 'sleep' | 'output') {
		open = open === which ? null : which;
		if (open === 'output') void audioOutput.refresh();
	}

	function pickSleep(choice: number | 'end' | null) {
		sleepTimer.set(choice);
		open = null;
	}

	async function pickOutput(id: string) {
		await audioOutput.select(id);
		if (!audioOutput.error) open = null;
	}
</script>

<svelte:window
	onpointerdown={(e) => open && root && !root.contains(e.target as Node) && (open = null)}
	onkeydown={(e) => e.key === 'Escape' && (open = null)}
/>

<div class="relative flex items-center gap-1.5" bind:this={root}>
	<button
		class={btn}
		aria-label="Audio output"
		title="Audio output"
		aria-haspopup="menu"
		aria-expanded={open === 'output'}
		aria-pressed={audioOutput.selected !== 'default'}
		onclick={() => toggle('output')}
	>
		<Headphones size={17} />
	</button>
	<button
		class={btn}
		aria-label={sleepTimer.label ? `Sleep timer: ${sleepTimer.label}` : 'Sleep timer'}
		title={sleepTimer.label ?? 'Sleep timer'}
		aria-haspopup="menu"
		aria-expanded={open === 'sleep'}
		aria-pressed={sleepTimer.active}
		onclick={() => toggle('sleep')}
	>
		<Moon size={17} />
	</button>

	{#if open}
		<div
			role="menu"
			class="absolute right-0 bottom-full z-40 mb-3 w-64 rounded-2xl border border-[var(--labelDivider)] bg-[var(--pageBG)] p-2 shadow-2xl"
		>
			{#if open === 'sleep'}
				<p class="px-3 pt-1 pb-2 text-[11px] font-semibold tracking-wide text-tertiary uppercase">
					Sleep timer{sleepTimer.label ? ` · ${sleepTimer.label}` : ''}
				</p>
				{#each SLEEP_CHOICES as m (m)}
					<button role="menuitem" class={row} onclick={() => pickSleep(m)}>{m} minutes</button>
				{/each}
				<button role="menuitem" class={row} onclick={() => pickSleep('end')}>
					End of this song
					{#if sleepTimer.endOfSong}<Check size={14} class="text-key" />{/if}
				</button>
				{#if sleepTimer.active}
					<button role="menuitem" class="{row} text-red" onclick={() => pickSleep(null)}>
						Turn off
					</button>
				{/if}
			{:else}
				<p class="px-3 pt-1 pb-2 text-[11px] font-semibold tracking-wide text-tertiary uppercase">
					Audio output
				</p>
				{#if !audioOutput.supported}
					<p class="px-3 py-2 text-[12px] text-secondary">Output selection is not supported here.</p>
				{:else}
					{#each audioOutput.devices.length ? audioOutput.devices : [{ id: 'default', label: 'System default' }] as d (d.id)}
						<button role="menuitemradio" aria-checked={audioOutput.selected === d.id} class={row} onclick={() => pickOutput(d.id)}>
							<span class="truncate">{d.label}</span>
							{#if audioOutput.selected === d.id}<Check size={14} class="flex-none text-key" />{/if}
						</button>
					{/each}
					{#if audioOutput.error}
						<p class="px-3 py-2 text-[12px] text-red">{audioOutput.error}</p>
					{/if}
				{/if}
			{/if}
		</div>
	{/if}
</div>
