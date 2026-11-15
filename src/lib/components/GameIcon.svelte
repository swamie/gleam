<!-- Small round game icon; a letter avatar when there is no icon or it fails to load. -->
<script lang="ts">
	import { artUrl } from '$lib/api';
	import { initialOf, paletteFor } from '$lib/art';

	let { name, icon, size = 24 }: { name: string; icon: string | null; size?: number } = $props();

	const src = $derived(artUrl(icon));
	let failedFor = $state<string | null>(null);
	const showImage = $derived(src !== null && failedFor !== src);
	const pal = $derived(paletteFor(name));
</script>

<span
	class="icon"
	style="--s:{size}px; --h1:{pal.hue}; --h2:{pal.hue2}"
	aria-hidden="true"
>
	{#if showImage}
		<img {src} alt="" draggable="false" onerror={() => (failedFor = src)} />
	{:else}
		<span class="letter">{initialOf(name)}</span>
	{/if}
</span>

<style>
	.icon {
		position: relative;
		flex: none;
		display: grid;
		place-items: center;
		width: var(--s);
		height: var(--s);
		border-radius: 50%;
		overflow: hidden;
		background: linear-gradient(140deg, hsl(var(--h1) 55% 46%), hsl(var(--h2) 60% 26%));
		box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12);
	}
	img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}
	.letter {
		font-family: var(--font-display);
		font-weight: 650;
		font-size: calc(var(--s) * 0.5);
		line-height: 1;
		color: hsl(var(--h1) 90% 94%);
		text-shadow: 0 1px 2px rgb(0 0 0 / 0.35);
	}
</style>
