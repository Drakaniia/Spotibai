<script lang="ts">
	import { plural } from '$lib/format';
	import Flame from '@lucide/svelte/icons/flame';
	import Play from '@lucide/svelte/icons/play';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import Trophy from '@lucide/svelte/icons/trophy';
	import { onMount } from 'svelte';
	import Artwork from '$lib/components/Artwork.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import {
		api,
		type ReplayRange,
		type ReplaySummary,
		type StatsBadge,
		type TopEntry,
		type WrappedSummary
	} from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const RANGES: { id: ReplayRange; label: string }[] = [
		{ id: 'week', label: 'This week' },
		{ id: 'month', label: 'This month' },
		{ id: 'year', label: 'This year' },
		{ id: 'all', label: 'All time' }
	];

	let range = $state<ReplayRange>('month');
	let replay = $state<ReplaySummary | null>(null);
	let wrapped = $state<WrappedSummary | null>(null);
	let badges = $state<StatsBadge[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const maxHour = $derived(Math.max(1, ...(replay?.hours ?? [1])));
	const maxMonth = $derived(Math.max(1, ...(wrapped?.months.map((m) => m.minutes) ?? [1])));

	async function loadReplay(next: ReplayRange) {
		range = next;
		try {
			replay = await api.statsGetReplay(next);
		} catch (e) {
			error = String(e);
		}
	}

	onMount(async () => {
		loading = true;
		error = null;
		try {
			const [r, w, b] = await Promise.all([
				api.statsGetReplay(range),
				api.statsGetWrapped({ kind: 'rolling12Months' }),
				api.statsGetBadges()
			]);
			replay = r;
			wrapped = w;
			badges = b;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	});

	function playEntry(entry: TopEntry) {
		if (!entry.track) return;
		player.play(entry.track, undefined, 'Replay');
	}

	function formatTime(minutes: number): string {
		if (minutes < 60) return `${minutes} min`;
		const h = Math.floor(minutes / 60);
		const m = minutes % 60;
		return m > 0 ? `${h}h ${m}m` : `${h}h`;
	}

	function formatDate(ms: number | null): string {
		if (!ms) return '';
		return new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
	}
</script>

<PageTitle title="Listening Stats" />

<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-4 pb-10">
	<div class="flex flex-wrap gap-2" role="tablist" aria-label="Stats time range">
		{#each RANGES as item (item.id)}
			<button
				role="tab"
				aria-selected={range === item.id}
				class="rounded-full px-3.5 py-1.5 text-[13px] font-medium transition-colors {range === item.id
					? 'bg-key text-white'
					: 'bg-quinary text-secondary hover:text-primary'}"
				onclick={() => void loadReplay(item.id)}
			>
				{item.label}
			</button>
		{/each}
	</div>

	{#if error}
		<p role="alert" class="rounded-xl bg-red/10 px-4 py-3 text-[13px] text-red">{error}</p>
	{:else if loading}
		<p class="py-12 text-center text-[13px] text-secondary">Crunching your on-device history…</p>
	{:else if replay && replay.plays === 0}
		<div class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-8 text-center">
			<p class="type-title-3-emphasized">No listening stats yet</p>
			<p class="mt-1 text-[13px] text-secondary">
				Play songs for at least 30 seconds and your Replay, streaks, and Wrapped story will appear here. Everything stays on this device.
			</p>
		</div>
	{:else if replay}
		{#if badges.length > 0}
			<section class="flex flex-wrap gap-2" aria-label="Milestones">
				{#each badges as badge, i (i)}
					<span class="inline-flex items-center gap-1.5 rounded-full bg-quinary px-3 py-1.5 text-[12px] font-medium text-primary">
						{#if badge.kind === 'dayStreak'}
							<Flame size={14} class="text-key" />
							{badge.days}-day streak
						{:else if badge.kind === 'newArtists'}
							<Sparkles size={14} class="text-key" />
							{badge.count} new artists this week
						{:else}
							<Trophy size={14} class="text-key" />
							{badge.hours}h with {badge.artist}
						{/if}
					</span>
				{/each}
			</section>
		{/if}

		<!-- Summary cards -->
		<section class="grid grid-cols-2 gap-3 sm:grid-cols-4" aria-label="Overview">
			{#each [
				['Time listened', formatTime(replay.minutes)],
				['Plays', String(replay.plays)],
				['Songs', String(replay.songs)],
				['Artists', String(replay.artists)]
			] as [label, value] (label)}
				<div class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4">
					<p class="text-[12px] text-secondary">{label}</p>
					<p class="mt-1 text-[22px] font-bold tracking-tight text-primary tabular-nums">{value}</p>
				</div>
			{/each}
		</section>

		<!-- Wrapped story highlights -->
		{#if wrapped && wrapped.plays > 0}
			<section class="grid gap-3 md:grid-cols-3" aria-label="Wrapped highlights">
				<div class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4">
					<p class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">Listening clock</p>
					<p class="mt-1 text-[18px] font-bold text-primary">{wrapped.clockTitle}</p>
					<p class="mt-0.5 text-[12px] text-secondary">{wrapped.clockLine}</p>
				</div>
				<div class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4">
					<p class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">Longest streak & peak day</p>
					<p class="mt-1 text-[18px] font-bold text-primary">{wrapped.streakDays} {wrapped.streakDays === 1 ? 'day' : 'days'}</p>
					{#if wrapped.busiestDayMs}
						<p class="mt-0.5 text-[12px] text-secondary">
							Busiest: {formatDate(wrapped.busiestDayMs)} ({formatTime(wrapped.busiestDayMinutes)})
						</p>
					{/if}
				</div>
				<div class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4">
					<p class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">On repeat</p>
					{#if wrapped.onRepeat}
						<p class="mt-1 truncate text-[16px] font-bold text-primary">{wrapped.onRepeat.title}</p>
						<p class="mt-0.5 truncate text-[12px] text-secondary">
							{plural(wrapped.onRepeat.plays, 'play')} in one day · {wrapped.onRepeat.subtitle}
						</p>
					{:else}
						<p class="mt-1 text-[14px] text-secondary">Play a track twice in one day to unlock</p>
					{/if}
				</div>
			</section>
		{/if}

		<!-- 24-hour distribution -->
		<section class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4" aria-label="Listening by hour">
			<div class="mb-3 flex items-baseline justify-between">
				<h2 class="type-title-3-emphasized">Hours of the day</h2>
				<span class="text-[12px] text-secondary">{replay.heading}</span>
			</div>
			<div class="grid h-24 grid-cols-24 items-end gap-1">
				{#each replay.hours as mins, hour (hour)}
					<div class="flex h-full flex-col items-center justify-end" title="{hour}:00 — {mins} min">
						<div
							class="w-full rounded-t bg-key/85 transition-all"
							style:height="{Math.max(4, Math.round((mins / maxHour) * 100))}%"
							style:opacity={mins > 0 ? 1 : 0.18}
						></div>
					</div>
				{/each}
			</div>
			<div class="mt-1.5 flex justify-between text-[11px] text-tertiary">
				<span>12 AM</span><span>6 AM</span><span>12 PM</span><span>6 PM</span><span>11 PM</span>
			</div>
		</section>

		<!-- 12-month history -->
		{#if wrapped && wrapped.months.length > 0}
			<section class="rounded-2xl border border-[var(--labelDivider)] bg-quinary/40 p-4" aria-label="Last 12 months">
				<h2 class="mb-3 type-title-3-emphasized">Last 12 months</h2>
				<div class="grid h-24 grid-cols-12 items-end gap-2">
					{#each wrapped.months as m (`${m.year}-${m.month}`)}
						<div class="flex h-full flex-col items-center justify-end gap-1" title="{m.month} {m.year}: {m.minutes} min">
							<div
								class="w-full rounded-t bg-key/85"
								style:height="{Math.max(5, Math.round((m.minutes / maxMonth) * 80))}%"
								style:opacity={m.minutes > 0 ? 1 : 0.18}
							></div>
							<span class="text-[10px] text-tertiary">{m.month}</span>
						</div>
					{/each}
				</div>
			</section>
		{/if}

		<!-- Top songs & Top artists -->
		<div class="grid gap-6 md:grid-cols-2">
			<section aria-label="Top songs">
				<h2 class="mb-3 type-title-3-emphasized">Top songs</h2>
				<ol class="flex flex-col gap-1">
					{#each replay.topSongs as song, idx (song.key)}
						<li>
							<button
								class="flex w-full items-center gap-3 rounded-xl px-2 py-2 text-left transition-colors hover:bg-quinary"
								onclick={() => playEntry(song)}
							>
								<span class="w-5 text-right text-[12px] font-semibold text-tertiary tabular-nums">{idx + 1}</span>
								<Artwork src={song.thumbnail} width={44} radius="8px" />
								<span class="min-w-0 flex-1">
									<span class="block truncate text-[14px] font-medium text-primary">{song.title}</span>
									<span class="block truncate text-[12px] text-secondary">{song.subtitle}</span>
								</span>
								<span class="flex items-center gap-1 text-[12px] text-tertiary tabular-nums">
									{song.plays}×
									<Play size={13} />
								</span>
							</button>
						</li>
					{/each}
				</ol>
			</section>

			<section aria-label="Top artists">
				<h2 class="mb-3 type-title-3-emphasized">Top artists</h2>
				<ol class="flex flex-col gap-1">
					{#each replay.topArtists as artist, idx (artist.key)}
						<li>
							{#if artist.browseId}
								<a
									href="/artist/{encodeURIComponent(artist.browseId)}"
									class="flex items-center gap-3 rounded-xl px-2 py-2 transition-colors hover:bg-quinary"
								>
									<span class="w-5 text-right text-[12px] font-semibold text-tertiary tabular-nums">{idx + 1}</span>
									<Artwork src={artist.thumbnail} width={44} radius="50%" />
									<span class="min-w-0 flex-1">
										<span class="block truncate text-[14px] font-medium text-primary">{artist.title}</span>
										<span class="block truncate text-[12px] text-secondary">{artist.subtitle} · {formatTime(artist.minutes)}</span>
									</span>
									<span class="text-[12px] text-tertiary tabular-nums">{artist.plays}×</span>
								</a>
							{:else}
								<div class="flex items-center gap-3 rounded-xl px-2 py-2">
									<span class="w-5 text-right text-[12px] font-semibold text-tertiary tabular-nums">{idx + 1}</span>
									<Artwork src={artist.thumbnail} width={44} radius="50%" />
									<span class="min-w-0 flex-1">
										<span class="block truncate text-[14px] font-medium text-primary">{artist.title}</span>
										<span class="block truncate text-[12px] text-secondary">{artist.subtitle} · {formatTime(artist.minutes)}</span>
									</span>
									<span class="text-[12px] text-tertiary tabular-nums">{artist.plays}×</span>
								</div>
							{/if}
						</li>
					{/each}
				</ol>
			</section>
		</div>
	{/if}
</div>
