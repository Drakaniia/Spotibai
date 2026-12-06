<!-- Ported from OpenTune (GPL-3.0): app/src/main/java/com/opentune/ui/components/MarkRefresh.kt. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import LogoMark from '$lib/components/icons/LogoMark.svelte';

	const PULL_THRESHOLD = 88;
	const PULL_ROOM = 72;

	let {
		refreshing,
		onrefresh,
		children
	}: {
		refreshing: boolean;
		onrefresh: () => void;
		children: Snippet;
	} = $props();

	let pulling = $state(false);
	let fraction = $state(0);
	let tucked = $state(false);
	let startY = 0;

	function damped(f: number): number {
		if (f <= 0) return 0;
		return f <= 1 ? f : 1 + (1 - 1 / f) * 0.6;
	}

	const activeFraction = $derived(refreshing && !tucked ? Math.max(fraction, 1) : fraction);
	const translateY = $derived(tucked ? 0 : PULL_ROOM * damped(activeFraction));
	const fill = $derived(refreshing ? 1 : Math.min(1, Math.max(0, activeFraction)));
	const indicatorOpacity = $derived(tucked ? 0 : Math.min(1, activeFraction * 1.6));
	const indicatorScale = $derived(
		0.55 + 0.45 * Math.min(1, activeFraction) + 0.1 * Math.max(0, activeFraction - 1)
	);

	$effect(() => {
		if (!refreshing) {
			tucked = false;
			if (!pulling) fraction = 0;
		}
	});

	$effect(() => {
		const scroller = document.getElementById('scrollable-page');
		if (!scroller) return;

		const onTouchStart = (e: TouchEvent) => {
			if (e.touches.length !== 1) return;
			if (scroller.scrollTop > 0) return;
			startY = e.touches[0]!.clientY;
			pulling = true;
		};

		const onTouchMove = (e: TouchEvent) => {
			if (!pulling || e.touches.length !== 1) return;
			const dy = e.touches[0]!.clientY - startY;
			if (dy <= 0 || scroller.scrollTop > 0) {
				if (refreshing && dy < -8) tucked = true;
				fraction = 0;
				return;
			}
			// Prevent native overscroll bounce while pulling to refresh.
			e.preventDefault();
			tucked = false;
			fraction = Math.min(1.6, dy / PULL_THRESHOLD);
		};

		const onTouchEnd = () => {
			if (!pulling) return;
			pulling = false;
			if (fraction >= 1 && !refreshing) {
				fraction = 1;
				onrefresh();
			} else if (!refreshing) {
				fraction = 0;
			}
		};

		const onScroll = () => {
			if (refreshing && scroller.scrollTop > 12) tucked = true;
		};

		scroller.addEventListener('touchstart', onTouchStart, { passive: true });
		scroller.addEventListener('touchmove', onTouchMove, { passive: false });
		scroller.addEventListener('touchend', onTouchEnd, { passive: true });
		scroller.addEventListener('touchcancel', onTouchEnd, { passive: true });
		scroller.addEventListener('scroll', onScroll, { passive: true });

		return () => {
			scroller.removeEventListener('touchstart', onTouchStart);
			scroller.removeEventListener('touchmove', onTouchMove);
			scroller.removeEventListener('touchend', onTouchEnd);
			scroller.removeEventListener('touchcancel', onTouchEnd);
			scroller.removeEventListener('scroll', onScroll);
		};
	});
</script>

<div class="mark-refresh">
	<div
		class="mark-indicator"
		class:swaying={refreshing && !tucked}
		aria-hidden={!refreshing}
		style:opacity={indicatorOpacity}
		style:transform="translate(-50%, {-20 * (1 - Math.min(1, activeFraction))}px) scale({indicatorScale})"
	>
		<span class="mark-base"><LogoMark bare size={44} /></span>
		<span class="mark-fill" style:clip-path="inset(0 {(1 - fill) * 100}% 0 0)"><LogoMark bare size={44} /></span>
	</div>

	<div
		class="mark-content"
		class:settling={!pulling}
		style:transform={translateY > 0 ? `translateY(${translateY}px)` : undefined}
		style:will-change={translateY > 0 ? 'transform' : undefined}
	>
		{@render children()}
	</div>
</div>

<style>
	.mark-refresh {
		position: relative;
	}
	.mark-indicator {
		position: absolute;
		top: 14px;
		left: 50%;
		z-index: 20;
		width: 44px;
		height: 44px;
		pointer-events: none;
		will-change: transform, opacity;
	}
	.mark-base,
	.mark-fill {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
	}
	.mark-base {
		color: rgb(255 255 255 / 0.22);
	}
	.mark-fill {
		color: var(--keyColor, #ff2d55);
	}
	.mark-indicator.swaying .mark-fill {
		animation: mark-sway 1.1s ease-in-out infinite;
	}
	.mark-content {
		/* The home glow reaches up past the pulled-down edge so no bare gap shows. */
		--ot-home-glow-top: 200px;
	}
	.mark-content.settling {
		transition: transform 240ms cubic-bezier(0.22, 1, 0.36, 1);
	}
	@keyframes mark-sway {
		0%,
		100% {
			transform: scaleY(1);
		}
		50% {
			transform: scaleY(1.12);
		}
	}
	@media (prefers-reduced-motion: reduce) {
		.mark-indicator.swaying .mark-fill {
			animation: none;
		}
	}
</style>
