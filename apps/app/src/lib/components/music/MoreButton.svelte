<script lang="ts">
	import Ellipsis from '@lucide/svelte/icons/ellipsis';

	let {
		label,
		open = false,
		always = false,
		class: extraClass = '',
		onclick
	}: {
		label: string;
		open?: boolean;
		always?: boolean;
		class?: string;
		onclick: (e: MouseEvent) => void;
	} = $props();
</script>

<button
	type="button"
	class="grid size-8 shrink-0 place-items-center rounded-full text-secondary transition-opacity hover:bg-quinary hover:text-primary focus-visible:opacity-100 {open
		? 'bg-quinary text-primary opacity-100'
		: always
			? ''
			: '[@media(hover:hover)]:opacity-0'} {extraClass}"
	aria-label={label}
	aria-haspopup="menu"
	aria-expanded={open}
	onclick={(e) => {
		e.preventDefault();
		e.stopPropagation();
		onclick(e);
	}}
>
	<Ellipsis size={16} />
</button>
