<script lang="ts">
	import { seeAllGrid, shelfHeader, shelfKinds, shelfList, shelfSection } from './shelf';

	type Variant = 'shelf' | 'grid' | 'tracks' | 'detail' | 'artist';

	let {
		variant = 'shelf',
		count,
		wide = false,
		label = 'Loading'
	}: {
		variant?: Variant;
		count?: number;
		wide?: boolean;
		label?: string;
	} = $props();

	const titleWidths = ['w-[58%]', 'w-[46%]', 'w-[64%]', 'w-[52%]', 'w-[60%]', 'w-[42%]'];
	const subWidths = ['w-[38%]', 'w-[32%]', 'w-[44%]', 'w-[28%]', 'w-[36%]', 'w-[40%]'];
	const itemCount = $derived(count ?? (variant === 'shelf' ? 3 : variant === 'grid' ? 10 : 8));
	const cardCount = $derived(wide ? 4 : 6);
</script>

<div role="status" aria-busy="true" aria-label={label}>
	{#if variant === 'shelf'}
		{#each Array.from({ length: itemCount }) as _, s (s)}
			<section class={shelfSection} aria-hidden="true">
				<div class={shelfHeader}>
					<div class="h-[20px] w-40 animate-shimmer rounded-md bg-skeleton"></div>
				</div>
				<ul class="{shelfList} {shelfKinds[wide ? 'video' : 'square']}">
					{#each Array.from({ length: cardCount }) as __, c (c)}
						<li style="--shimmer-delay: {(s * 4 + c) * 45}ms">
							<div
								class="w-full animate-shimmer bg-skeleton {wide
									? 'aspect-video rounded-artwork-md'
									: 'aspect-square rounded-artwork-md'}"
							></div>
							<div class="mt-2 h-3.5 {titleWidths[c % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
							<div class="mt-1.5 h-3 {subWidths[c % subWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	{:else if variant === 'grid'}
		<ul class={seeAllGrid} data-wide={wide || undefined} aria-hidden="true">
			{#each Array.from({ length: itemCount }) as _, i (i)}
				<li style="--shimmer-delay: {(i % 8) * 40}ms">
					<div
						class="w-full animate-shimmer bg-skeleton {wide
							? 'aspect-video rounded-artwork-md'
							: 'aspect-square rounded-artwork-md'}"
					></div>
					<div class="mt-2 h-3.5 {titleWidths[i % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
					<div class="mt-1.5 h-3 {subWidths[i % subWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
				</li>
			{/each}
		</ul>
	{:else if variant === 'tracks'}
		<div class="mx-(--body-gutter) divide-y divide-quaternary/60" aria-hidden="true">
			{#each Array.from({ length: itemCount }) as _, i (i)}
				<div class="flex h-[54px] items-center gap-3 px-1" style="--shimmer-delay: {(i % 8) * 35}ms">
					<div class="size-10 shrink-0 animate-shimmer rounded-artwork-sm bg-skeleton"></div>
					<div class="min-w-0 flex-1 space-y-1.5">
						<div class="h-3.5 {titleWidths[i % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
						<div class="h-3 {subWidths[i % subWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
					</div>
					<div class="h-3 w-9 shrink-0 animate-shimmer rounded-sm bg-skeleton"></div>
				</div>
			{/each}
		</div>
	{:else if variant === 'detail'}
		<div aria-hidden="true">
			<div class="mx-(--body-gutter) flex flex-col items-center gap-5 pt-6 pb-6 md:flex-row md:items-end md:gap-7 md:pt-8">
				<div class="size-[210px] shrink-0 animate-shimmer rounded-artwork-lg bg-skeleton md:size-[232px]"></div>
				<div class="flex w-full min-w-0 flex-col items-center gap-2.5 md:items-start">
					<div class="h-7 w-[55%] max-w-[320px] animate-shimmer rounded-md bg-skeleton"></div>
					<div class="h-4 w-[38%] max-w-[200px] animate-shimmer rounded-sm bg-skeleton"></div>
					<div class="h-3.5 w-[45%] max-w-[260px] animate-shimmer rounded-sm bg-skeleton"></div>
					<div class="mt-2 flex gap-2.5">
						<div class="h-9 w-24 animate-shimmer rounded-pill bg-skeleton"></div>
						<div class="h-9 w-24 animate-shimmer rounded-pill bg-skeleton"></div>
					</div>
				</div>
			</div>
			<div class="mx-(--body-gutter) divide-y divide-quaternary/60">
				{#each Array.from({ length: itemCount }) as _, i (i)}
					<div class="flex h-[54px] items-center gap-3 px-1" style="--shimmer-delay: {(i % 8) * 35}ms">
						<div class="size-10 shrink-0 animate-shimmer rounded-artwork-sm bg-skeleton"></div>
						<div class="min-w-0 flex-1 space-y-1.5">
							<div class="h-3.5 {titleWidths[i % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
							<div class="h-3 {subWidths[i % subWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
						</div>
						<div class="h-3 w-9 shrink-0 animate-shimmer rounded-sm bg-skeleton"></div>
					</div>
				{/each}
			</div>
		</div>
	{:else if variant === 'artist'}
		<div aria-hidden="true">
			<div class="relative h-[260px] w-full animate-shimmer bg-skeleton md:h-[340px]"></div>
			<div class="mx-(--body-gutter) mt-5 flex gap-2.5">
				<div class="h-9 w-28 animate-shimmer rounded-pill bg-skeleton"></div>
				<div class="h-9 w-24 animate-shimmer rounded-pill bg-skeleton"></div>
			</div>
			<section class={shelfSection}>
				<div class={shelfHeader}>
					<div class="h-[20px] w-36 animate-shimmer rounded-md bg-skeleton"></div>
				</div>
				<div class="mx-(--body-gutter) divide-y divide-quaternary/60">
					{#each Array.from({ length: 5 }) as _, i (i)}
						<div class="flex h-[54px] items-center gap-3 px-1" style="--shimmer-delay: {i * 35}ms">
							<div class="size-10 shrink-0 animate-shimmer rounded-artwork-sm bg-skeleton"></div>
							<div class="min-w-0 flex-1 space-y-1.5">
								<div class="h-3.5 {titleWidths[i % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
								<div class="h-3 {subWidths[i % subWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
							</div>
							<div class="h-3 w-9 shrink-0 animate-shimmer rounded-sm bg-skeleton"></div>
						</div>
					{/each}
				</div>
			</section>
			<section class={shelfSection}>
				<div class={shelfHeader}>
					<div class="h-[20px] w-32 animate-shimmer rounded-md bg-skeleton"></div>
				</div>
				<ul class="{shelfList} {shelfKinds.square}">
					{#each Array.from({ length: 6 }) as __, c (c)}
						<li style="--shimmer-delay: {c * 45}ms">
							<div class="aspect-square w-full animate-shimmer rounded-artwork-md bg-skeleton"></div>
							<div class="mt-2 h-3.5 {titleWidths[c % titleWidths.length]} animate-shimmer rounded-sm bg-skeleton"></div>
						</li>
					{/each}
				</ul>
			</section>
		</div>
	{/if}
</div>
