<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Gauge from '@lucide/svelte/icons/gauge';
	import Headphones from '@lucide/svelte/icons/headphones';
	import Moon from '@lucide/svelte/icons/moon';
	import { audioOutput } from '$lib/state/audioOutput.svelte';
	import { player } from '$lib/state/player.svelte';
	import { PODCAST_SPEEDS, SPEED_PRESETS, settings } from '$lib/state/settings.svelte';
	import { SLEEP_CHOICES, sleepTimer } from '$lib/state/sleepTimer.svelte';

	let open = $state<'sleep' | 'output' | 'effects' | null>(null);
	let root: HTMLDivElement | undefined = $state();
	const effectsActive = $derived(
		settings.speedPreset !== 'normal' || settings.bassBoostDb > 0 || (player.isPodcast && settings.podcastSpeed !== 1)
	);

	const btn =
		'grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary active:scale-95 aria-pressed:bg-quinary aria-pressed:text-key';
	const row =
		'flex w-full items-center justify-between gap-3 rounded-lg px-3 py-2 text-left text-[13px] text-primary transition-colors hover:bg-quinary';

	function toggle(which: 'sleep' | 'output' | 'effects') {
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
		aria-label="Speed and effects"
		title="Speed & effects"
		aria-haspopup="menu"
		aria-expanded={open === 'effects'}
		aria-pressed={effectsActive}
		onclick={() => toggle('effects')}
	>
		<Gauge size={17} />
	</button>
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
			class="absolute right-0 bottom-full z-40 mb-3 w-72 rounded-2xl border border-[var(--labelDivider)] bg-[var(--pageBG)] p-3 shadow-2xl"
		>
			{#if open === 'effects'}
				<div class="mb-2 flex items-center justify-between px-1">
					<p class="text-[11px] font-semibold tracking-wide text-tertiary uppercase">Speed &amp; effects</p>
					{#if effectsActive}
						<button
							type="button"
							class="text-[11px] font-semibold text-key hover:underline"
							onclick={() => {
								player.setSpeedPreset('normal');
								player.setPodcastSpeed(1);
								player.setBassBoostDb(0);
							}}
						>
							Reset
						</button>
					{/if}
				</div>
				<div class="grid grid-cols-3 gap-1.5">
					{#each SPEED_PRESETS as preset (preset.id)}
						<button
							type="button"
							role="menuitemradio"
							aria-checked={settings.speedPreset === preset.id}
							class="rounded-lg px-2 py-1.5 text-center text-[12px] font-semibold transition-colors {settings.speedPreset === preset.id
								? 'bg-primary text-[var(--pageBG)]'
								: 'bg-quinary text-secondary hover:bg-quaternary hover:text-primary'}"
							onclick={() => player.setSpeedPreset(preset.id)}
						>
							{preset.label}
						</button>
					{/each}
				</div>
				<div class="mt-3 border-t border-[var(--labelDivider)] pt-2.5">
					<div class="mb-1.5 flex items-center justify-between px-1 text-[12px]">
						<span class="text-secondary">Podcast speed</span>
						<span class="font-semibold tabular-nums text-primary">{settings.podcastSpeed}×</span>
					</div>
					<div class="grid grid-cols-5 gap-1">
						{#each PODCAST_SPEEDS as spd (spd)}
							<button
								type="button"
								class="rounded-md py-1 text-center text-[11px] font-semibold tabular-nums transition-colors {settings.podcastSpeed === spd
									? 'bg-primary text-[var(--pageBG)]'
									: 'bg-quinary text-secondary hover:bg-quaternary hover:text-primary'}"
								onclick={() => player.setPodcastSpeed(spd)}
							>
								{spd}×
							</button>
						{/each}
					</div>
				</div>
				<label class="mt-3 block border-t border-[var(--labelDivider)] pt-2.5">
					<div class="mb-1.5 flex items-center justify-between px-1 text-[12px]">
						<span class="text-secondary">Bass boost</span>
						<span class="font-semibold tabular-nums text-primary">+{settings.bassBoostDb} dB</span>
					</div>
					<input
						type="range"
						min="0"
						max="12"
						step="1"
						value={settings.bassBoostDb}
						aria-valuetext="Plus {settings.bassBoostDb} decibels"
						class="h-1.5 w-full accent-[var(--ot-seed)]"
						oninput={(e) => player.setBassBoostDb(Number(e.currentTarget.value))}
					/>
				</label>
			{:else if open === 'sleep'}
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
