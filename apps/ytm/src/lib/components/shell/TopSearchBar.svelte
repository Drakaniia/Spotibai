<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Mic from '@lucide/svelte/icons/mic';
	import SearchIcon from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import Artwork from '$lib/components/Artwork.svelte';
	import { api, artistLine, itemHref, type Suggestions } from '$lib/ipc';

	let query = $state('');
	let open = $state(false);
	let suggestions = $state<Suggestions>({ queries: [], items: [] });
	let timer: ReturnType<typeof setTimeout> | undefined;

	// Mirror the URL so back/forward and Recent-search clicks keep the field in step.
	$effect(() => {
		query = page.url.pathname === '/search' ? (page.url.searchParams.get('q') ?? '') : '';
	});

	const hasSuggestions = $derived(suggestions.queries.length > 0 || suggestions.items.length > 0);

	function oninput() {
		clearTimeout(timer);
		const q = query.trim();
		if (!q) {
			suggestions = { queries: [], items: [] };
			return;
		}
		open = true;
		timer = setTimeout(() => {
			void api
				.searchSuggestions(q)
				.then((s) => {
					if (query.trim() === q) suggestions = s;
				})
				.catch(() => {});
		}, 200);
	}

	function submit(term: string) {
		const q = term.trim();
		if (!q) return;
		query = q;
		open = false;
		clearTimeout(timer);
		void goto(`/search?q=${encodeURIComponent(q)}`);
	}
</script>

<div class="relative z-20 hidden items-center gap-1 px-(--body-gutter) py-2 md:flex">
	<button type="button" aria-label="Back" class="grid size-8 place-items-center rounded-full text-secondary hover:bg-quinary" onclick={() => history.back()}>
		<ChevronLeft size={18} />
	</button>
	<button type="button" aria-label="Forward" class="grid size-8 place-items-center rounded-full text-secondary hover:bg-quinary" onclick={() => history.forward()}>
		<ChevronRight size={18} />
	</button>

	<form
		class="relative ml-2 w-full max-w-xl"
		role="search"
		onsubmit={(e) => {
			e.preventDefault();
			submit(query);
		}}
	>
		<SearchIcon size={16} strokeWidth={2.4} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-secondary" aria-hidden="true" />
		<input
			id="top-search"
			type="search"
			enterkeyhint="search"
			autocomplete="off"
			bind:value={query}
			{oninput}
			onfocus={() => (open = true)}
			onblur={() => setTimeout(() => (open = false), 120)}
			onkeydown={(e) => {
				if (e.key === 'Escape') {
					open = false;
					(e.currentTarget as HTMLInputElement).blur();
				}
			}}
			placeholder="Search (Ctrl K)"
			aria-label="Search"
			class="h-9 w-full rounded-pill border border-search-border bg-quinary pr-16 pl-9 type-body text-primary placeholder:text-tertiary [&::-webkit-search-cancel-button]:hidden"
		/>
		{#if query}
			<button
				type="button"
				aria-label="Clear search"
				class="absolute top-1/2 right-9 grid size-5 -translate-y-1/2 place-items-center rounded-full bg-tertiary text-page"
				onclick={() => {
					query = '';
					suggestions = { queries: [], items: [] };
					document.getElementById('top-search')?.focus();
				}}
			>
				<X size={12} strokeWidth={3} />
			</button>
		{/if}
		<a
			href="/recognize?listen=1"
			aria-label="Recognize song"
			title="Recognize song"
			class="absolute top-1/2 right-2 grid size-6 -translate-y-1/2 place-items-center rounded-full text-secondary hover:bg-quaternary hover:text-primary"
		>
			<Mic size={15} />
		</a>

		{#if open && query.trim() && hasSuggestions}
			<ul class="absolute top-full right-0 left-0 mt-2 max-h-[60vh] overflow-y-auto overscroll-none rounded-[12px] border border-search-border bg-page p-1 shadow-lg">
				{#each suggestions.queries as sug (sug.text)}
					<li>
						<button type="button" class="flex w-full items-center gap-3 rounded-[8px] px-2 py-2 text-left hover:bg-quinary" onmousedown={(e) => e.preventDefault()} onclick={() => submit(sug.text)}>
							<SearchIcon size={16} class="flex-none text-tertiary" />
							<span class="truncate type-body">{sug.text}</span>
						</button>
					</li>
				{/each}
				{#each suggestions.items as item (item.id)}
					{@const href = itemHref(item)}
					{#if href}
						<li>
							<a {href} class="flex w-full items-center gap-3 rounded-[8px] px-2 py-2 hover:bg-quinary" onclick={() => (open = false)}>
								<Artwork src={item.thumbnail} width={36} radius={item.kind === 'artist' ? '50%' : 'var(--radius-artwork-small)'} />
								<span class="flex min-w-0 flex-col">
									<span class="truncate type-body">{item.title}</span>
									<span class="truncate type-callout text-secondary">{artistLine(item.artists, item.subtitle)}</span>
								</span>
							</a>
						</li>
					{/if}
				{/each}
			</ul>
		{/if}
	</form>
</div>
