<script lang="ts">
	import Mic from '@lucide/svelte/icons/mic';
	import ProfileMenu from './ProfileMenu.svelte';
</script>

<header class="flex items-center justify-between px-(--body-gutter) pt-3 pb-1 md:hidden">
	<ProfileMenu size={36} />
	<a
		href="/recognize?listen=1"
		aria-label="Recognize song"
		class="grid size-9 place-items-center rounded-full bg-quinary text-primary active:bg-quaternary"
	>
		<Mic size={18} />
	</a>
</header>
