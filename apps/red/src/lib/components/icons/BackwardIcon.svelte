<script lang="ts">
	import type { SVGAttributes } from 'svelte/elements';
	import ForwardIcon from './ForwardIcon.svelte';

	let { style = '', ...rest }: SVGAttributes<SVGSVGElement> & { size?: number } = $props();
</script>

<!-- Apple draws Previous as Next, mirrored. -->
<ForwardIcon {...rest} style="transform: scaleX(-1);{style ?? ''}" />
