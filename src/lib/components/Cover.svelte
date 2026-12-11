<!--
  A game's portrait cover (2:3), filling its container. Without a cover, or
  when it fails to load, a generated one stands in: the game's icon and name
  on a dusk tile tinted from the name.
-->
<script lang="ts">
	import { artUrl } from '$lib/api';
	import { initialOf, paletteFor } from '$lib/art';
	import type { Game } from '$lib/types';

	let { game, variant = 'tile' }: { game: Game; variant?: 'tile' | 'thumb' } = $props();

	const src = $derived(artUrl(game.coverArt));
	const icon = $derived(artUrl(game.icon));
	let failed = $state<string | null>(null);
	let iconFailed = $state<string | null>(null);
	const showCover = $derived(src !== null && failed !== src);
	const showIcon = $derived(icon !== null && iconFailed !== icon);
	const hue = $derived(paletteFor(game.name).hue);
</script>

<span class="cover {variant}" style="--h:{hue}" aria-hidden="true">
	{#if showCover}
		<img {src} alt="" draggable="false" loading="lazy" onerror={() => (failed = src)} />
	{:else}
		<span class="gen">
			{#if showIcon}
				<img class="icon" src={icon} alt="" draggable="false" onerror={() => (iconFailed = icon)} />
			{:else if variant === 'thumb'}
				<span class="letter">{initialOf(game.name)}</span>
			{/if}
			{#if variant === 'tile'}
				<span class="title">{game.name}</span>
			{/if}
		</span>
	{/if}
</span>

<style>
	.cover {
		position: absolute;
		inset: 0;
		display: block;
		overflow: hidden;
		background: var(--raise);
		container-type: inline-size;
	}
	img {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
	.gen {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		padding: 8cqw;
		background: linear-gradient(160deg, hsl(var(--h) 32% 25%), hsl(var(--h) 30% 12%));
	}
	.icon {
		position: absolute;
		left: 8cqw;
		top: 8cqw;
		width: 22cqw;
		height: 22cqw;
		border-radius: 4px;
	}
	.title {
		font-family: var(--font-display);
		font-weight: 700;
		font-size: clamp(12px, 10cqw, 19px);
		line-height: 1.15;
		color: var(--text);
		overflow-wrap: anywhere;
		display: -webkit-box;
		-webkit-line-clamp: 5;
		line-clamp: 5;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}
	/* Small list thumbnail: icon or initial, centred. */
	.thumb .gen {
		padding: 0;
		align-items: center;
		justify-content: center;
	}
	.thumb .icon {
		position: static;
		width: 76%;
		height: auto;
		aspect-ratio: 1;
		border-radius: 2px;
	}
	.letter {
		font-family: var(--font-display);
		font-weight: 700;
		font-size: 15px;
		color: hsl(var(--h) 60% 88%);
	}
</style>
