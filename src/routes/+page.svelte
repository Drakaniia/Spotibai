<script lang="ts" module>
	import type { Shelf } from '$lib/ipc';
	// Cache across tab switches so navigating back to Home is instant; invalidated on auth changes.
	let cachedShelves: Shelf[] = [];
	let cachedContinuation: string | null = null;
	let cachedSignedIn: boolean | null = null;
</script>

<script lang="ts">
	import PageTitle from '$lib/components/PageTitle.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { api } from '$lib/ipc';
	import { auth } from '$lib/state/auth.svelte';

	let shelves = $state<Shelf[]>(cachedShelves);
	let continuation = $state<string | null>(cachedContinuation);
	let loading = $state(cachedShelves.length === 0);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);

	async function load(signedInSnapshot: boolean) {
		loading = true;
		error = null;
		try {
			const page = await api.getHome();
			shelves = page.shelves;
			continuation = page.continuation;
			cachedShelves = page.shelves;
			cachedContinuation = page.continuation;
			cachedSignedIn = signedInSnapshot;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	async function loadMore() {
		if (!continuation || loadingMore) return;
		loadingMore = true;
		try {
			const next = await api.getHomeContinuation(continuation);
			shelves = [...shelves, ...next.shelves];
			continuation = next.continuation;
			cachedShelves = shelves;
			cachedContinuation = continuation;
		} catch {
			continuation = null;
			cachedContinuation = null;
		} finally {
			loadingMore = false;
		}
	}

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		if (cachedSignedIn !== signedIn || shelves.length === 0) {
			shelves = [];
			continuation = null;
			cachedShelves = [];
			cachedContinuation = null;
			void load(signedIn);
		}
	});
</script>

<PageTitle title="Home" />

{#if loading && shelves.length === 0}
	<div class="space-y-6 px-6">
		{#each [0, 1] as row (row)}
			<div>
				<div class="mb-3 h-6 w-36 animate-pulse rounded-sm bg-surface-container-high"></div>
				<div class="flex gap-3 overflow-hidden">
					{#each [0, 1, 2] as card (card)}
						<div class="w-36 shrink-0">
							<div class="size-36 animate-pulse rounded-md bg-surface-container-high"></div>
							<div class="mt-2 h-4 w-28 animate-pulse rounded-xs bg-surface-container"></div>
						</div>
					{/each}
				</div>
			</div>
		{/each}
	</div>
{:else if error && shelves.length === 0}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load Home</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
		<button
			class="mt-4 h-12 rounded-full bg-surface-container-high px-6 text-title-sm active:opacity-80"
			onclick={() => void load(auth.signedIn)}
		>
			Retry
		</button>
	</div>
{:else}
	{#each shelves as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
	{#if continuation}
		<div class="px-6 pb-6">
			<button
				class="h-12 w-full rounded-full bg-surface-container-high text-title-sm active:opacity-80 disabled:opacity-50"
				disabled={loadingMore}
				onclick={() => void loadMore()}
			>
				{loadingMore ? 'Loading…' : 'Load more'}
			</button>
		</div>
	{/if}
{/if}
