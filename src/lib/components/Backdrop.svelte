<!--
  Window-wide art layer. A blurred, dimmed "ambient" copy sits behind the
  whole window (seen through the sidebar and title bar); the sharp splash art
  fills the game page area. Both cross-fade when the selection changes, and a
  generated image stands in when art is missing or fails to load.
-->
<script lang="ts">
	import { fade } from 'svelte/transition';
	import { prefersReducedMotion } from 'svelte/motion';
	import { SvelteSet } from 'svelte/reactivity';
	import { artUrl } from '$lib/api';
	import type { Game } from '$lib/types';
	import GeneratedArt from './GeneratedArt.svelte';

	let { game }: { game: Game | null } = $props();

	const src = $derived(artUrl(game?.heroArt));
	const key = $derived(game ? `${game.id}|${src ?? ''}` : 'none');
	const dur = $derived(prefersReducedMotion.current ? 0 : 520);

	const loaded = new SvelteSet<string>();
	const failed = new SvelteSet<string>();
</script>

<div class="backdrop" aria-hidden="true">
	{#key key}
		<div class="layer" transition:fade={{ duration: dur }}>
			{#if game}
				<div class="ambient">
					{#if src && !failed.has(src)}
						<img {src} alt="" draggable="false" />
					{:else}
						<GeneratedArt name={game.name} />
					{/if}
				</div>
				<div class="hero">
					<GeneratedArt name={game.name} />
					{#if src && !failed.has(src)}
						<img
							{src}
							alt=""
							draggable="false"
							class:shown={loaded.has(src)}
							onload={(e) => loaded.add(e.currentTarget.getAttribute('src') ?? '')}
							onerror={(e) => failed.add(e.currentTarget.getAttribute('src') ?? '')}
						/>
					{/if}
				</div>
			{:else}
				<div class="brand"></div>
			{/if}
		</div>
	{/key}
	<div class="scrim"></div>
</div>

<style>
	.backdrop {
		position: absolute;
		inset: 0;
		overflow: hidden;
		background: var(--bg-0);
		z-index: 0;
	}
	.layer {
		position: absolute;
		inset: 0;
	}
	.ambient {
		position: absolute;
		inset: -80px;
		filter: blur(48px) saturate(1.2);
		opacity: 0.5;
	}
	.ambient img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.hero {
		position: absolute;
		top: 0;
		bottom: 0;
		right: 0;
		left: var(--sidebar-w);
		overflow: hidden;
	}
	.hero img {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center 30%;
		opacity: 0;
		transition: opacity var(--dur-slow) var(--ease-out);
	}
	.hero img.shown {
		opacity: 1;
	}
	.brand {
		position: absolute;
		inset: 0;
		background:
			radial-gradient(ellipse 60% 50% at 70% 30%, rgb(255 160 100 / 0.12), transparent 70%),
			radial-gradient(ellipse 80% 70% at 20% 80%, rgb(120 80 220 / 0.22), transparent 70%),
			linear-gradient(160deg, var(--dusk-1), var(--dusk-2));
	}
	/* Keeps title, details and chrome legible over any art. */
	.scrim {
		position: absolute;
		inset: 0;
		background:
			linear-gradient(to bottom, rgb(8 11 24 / 0.55) 0, rgb(8 11 24 / 0) 120px),
			linear-gradient(
				to top,
				rgb(8 11 24 / 0.97) 0%,
				rgb(8 11 24 / 0.9) 30%,
				rgb(8 11 24 / 0.45) 55%,
				rgb(8 11 24 / 0) 78%
			),
			linear-gradient(
				to right,
				rgb(8 11 24 / 0.55) var(--sidebar-w),
				rgb(8 11 24 / 0.25) calc(var(--sidebar-w) + 380px),
				rgb(8 11 24 / 0) 75%
			);
	}
</style>
