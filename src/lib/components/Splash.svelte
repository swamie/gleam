<!--
  A game's splash art filling its container. Without splash art (or when it
  fails to load) the cover stands in, blurred and darkened behind a sharp
  copy of itself; without either, a generated backdrop.
-->
<script lang="ts">
	import { artUrl } from '$lib/api';
	import type { Game } from '$lib/types';
	import GeneratedArt from './GeneratedArt.svelte';

	let { game, poster = true }: { game: Game; poster?: boolean } = $props();

	const hero = $derived(artUrl(game.heroArt));
	const cover = $derived(artUrl(game.coverArt));
	let heroFailed = $state<string | null>(null);
	let coverFailed = $state<string | null>(null);
	const mode = $derived(
		hero && heroFailed !== hero ? 'hero' : cover && coverFailed !== cover ? 'cover' : 'generated'
	);
</script>

<div class="splash" aria-hidden="true">
	{#if mode === 'hero'}
		<img class="hero" src={hero} alt="" draggable="false" onerror={() => (heroFailed = hero)} />
	{:else if mode === 'cover'}
		<img class="blur" src={cover} alt="" draggable="false" onerror={() => (coverFailed = cover)} />
		{#if poster}
			<img class="poster" src={cover} alt="" draggable="false" />
		{/if}
	{:else}
		<GeneratedArt name={game.name} />
	{/if}
</div>

<style>
	.splash {
		position: absolute;
		inset: 0;
		overflow: hidden;
		background: var(--art-bg);
	}
	img {
		display: block;
	}
	.hero {
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center 30%;
	}
	.blur {
		position: absolute;
		inset: -40px;
		width: calc(100% + 80px);
		height: calc(100% + 80px);
		object-fit: cover;
		filter: blur(36px) brightness(0.42) saturate(1.1);
	}
	.poster {
		position: absolute;
		left: 50%;
		top: 50%;
		height: min(74%, 420px);
		aspect-ratio: 2 / 3;
		object-fit: cover;
		transform: translate(-50%, -54%);
		border-radius: var(--r-sm);
		box-shadow:
			0 14px 40px rgb(0 0 0 / 0.5),
			0 0 0 1px rgb(255 255 255 / 0.08);
	}
</style>
