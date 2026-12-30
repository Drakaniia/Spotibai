<script lang="ts">
	import CheckSquare from '@lucide/svelte/icons/check-square';
	import Heart from '@lucide/svelte/icons/heart';
	import ListEnd from '@lucide/svelte/icons/list-end';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import ListStart from '@lucide/svelte/icons/list-start';
	import Play from '@lucide/svelte/icons/play';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import X from '@lucide/svelte/icons/x';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { selection } from '$lib/state/selection.svelte';

	let pickerOpen = $state(false);
	let busy = $state(false);

	const tracks = $derived(selection.tracks);
	const count = $derived(selection.count);
	const allLiked = $derived(tracks.length > 0 && tracks.every((t) => library.isLiked(t.videoId)));
	const playlists = $derived(
		library.snapshot.isRemote
			? library.snapshot.savedPlaylists.map((p) => ({ id: p.id, title: p.title }))
			: library.snapshot.localPlaylists.map((p) => ({ id: p.id, title: p.title }))
	);

	function playSelected() {
		if (!tracks.length) return;
		player.play(tracks[0]!, [...tracks], `${count} selected`);
		selection.clear();
	}

	function playNextSelected() {
		const list = [...tracks].reverse();
		for (const t of list) player.enqueue(t, true);
		selection.clear();
	}

	function queueSelected() {
		for (const t of tracks) player.enqueue(t, false);
		selection.clear();
	}

	async function toggleLikeAll() {
		if (busy) return;
		busy = true;
		try {
			const targets = tracks.filter((t) => library.isLiked(t.videoId) === allLiked);
			for (const t of targets) await library.toggleLike(t);
		} finally {
			busy = false;
			selection.clear();
		}
	}

	async function addToPlaylist(playlistId: string) {
		if (busy) return;
		busy = true;
		pickerOpen = false;
		try {
			for (const t of tracks) await library.addToPlaylist(playlistId, t);
		} finally {
			busy = false;
			selection.clear();
		}
	}

	function removeAll() {
		const list = selection.list;
		selection.clear();
		for (const entry of list) entry.onremove?.();
	}

	const btnCls =
		'inline-flex h-8 items-center gap-1.5 rounded-[8px] px-2.5 text-[12.5px] font-medium text-primary transition-colors hover:bg-quinary disabled:opacity-40';
</script>

{#if selection.active}
	<div
		class="pointer-events-none absolute inset-x-0 bottom-4 z-(--z-web-chrome) hidden justify-center px-4 md:flex"
		role="region"
		aria-label="{count} selected"
	>
		<div
			class="glass-popover shadow-glass pointer-events-auto relative flex h-12 items-center gap-1 rounded-[14px] border border-[var(--vibrantDivider)] px-2"
		>
			<button
				type="button"
				class="grid size-8 place-items-center rounded-[8px] text-secondary hover:bg-quinary hover:text-primary"
				aria-label="Clear selection"
				onclick={() => {
					pickerOpen = false;
					selection.clear();
				}}
			>
				<X size={16} />
			</button>
			<span class="min-w-[80px] pr-1 text-[13px] font-semibold tabular-nums text-primary">
				{count} selected
			</span>

			<div class="mx-1 h-5 w-px bg-[var(--labelDivider)]"></div>

			<button type="button" class={btnCls} onclick={() => selection.selectAll()}>
				<CheckSquare size={14} />
				<span class="hidden lg:inline">Select all</span>
			</button>
			<button type="button" class="{btnCls} bg-primary text-[var(--pageBG)] hover:bg-primary/90" onclick={playSelected}>
				<Play size={14} fill="currentColor" />
				<span>Play</span>
			</button>
			<button type="button" class={btnCls} onclick={playNextSelected} title="Play next">
				<ListStart size={14} />
				<span class="hidden lg:inline">Play next</span>
			</button>
			<button type="button" class={btnCls} onclick={queueSelected} title="Add to queue">
				<ListEnd size={14} />
				<span class="hidden lg:inline">Queue</span>
			</button>

			{#if playlists.length > 0}
				<div class="relative">
					<button
						type="button"
						class={btnCls}
						disabled={busy}
						aria-expanded={pickerOpen}
						onclick={() => (pickerOpen = !pickerOpen)}
					>
						<ListPlus size={14} />
						<span class="hidden lg:inline">Playlist</span>
					</button>
					{#if pickerOpen}
						<div
							class="glass-popover shadow-glass absolute right-0 bottom-full mb-2 max-h-60 w-52 overflow-y-auto overscroll-none rounded-[10px] border border-[var(--labelDivider)] p-1"
							role="menu"
						>
							{#each playlists as pl (pl.id)}
								<button
									type="button"
									role="menuitem"
									class="flex w-full items-center rounded-[6px] px-2.5 py-2 text-left text-[13px] text-primary hover:bg-quinary"
									onclick={() => void addToPlaylist(pl.id)}
								>
									<span class="truncate">{pl.title}</span>
								</button>
							{/each}
						</div>
					{/if}
				</div>
			{/if}

			<button type="button" class={btnCls} disabled={busy} onclick={() => void toggleLikeAll()}>
				<Heart size={14} fill={allLiked ? 'currentColor' : 'none'} class={allLiked ? 'text-key' : ''} />
				<span class="hidden lg:inline">{allLiked ? 'Unlike' : 'Like'}</span>
			</button>

			{#if selection.canRemoveAll}
				<button type="button" class="{btnCls} text-red" onclick={removeAll}>
					<Trash2 size={14} />
					<span class="hidden lg:inline">Remove</span>
				</button>
			{/if}
		</div>
	</div>
{/if}
