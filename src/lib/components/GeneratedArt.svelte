<!--
  Backdrop for a game with no splash art and no cover: a flat dusk field
  tinted from the game's name, with fine diagonal rules and the name set
  large and faint. The same name always gives the same backdrop.
-->
<script lang="ts">
	import { paletteFor } from '$lib/art';

	let { name }: { name: string } = $props();

	const p = $derived(paletteFor(name));
	const angle = $derived(30 + (p.seed % 5) * 15);
</script>

<div class="gen" style="--h:{p.hue}; --a:{angle}deg" aria-hidden="true">
	<span class="word">{name}</span>
</div>

<style>
	.gen {
		position: absolute;
		inset: 0;
		overflow: hidden;
		container-type: size;
		background-color: hsl(var(--h) 28% 13%);
		background-image: repeating-linear-gradient(
			var(--a),
			hsl(var(--h) 30% 17%) 0 1px,
			transparent 1px 22px
		);
	}
	.word {
		position: absolute;
		left: 5cqw;
		right: 5cqw;
		bottom: 7cqh;
		font-family: var(--font-display);
		font-weight: 800;
		font-size: clamp(28px, 9cqw, 120px);
		line-height: 0.95;
		letter-spacing: -0.02em;
		color: hsl(var(--h) 35% 24%);
		overflow-wrap: anywhere;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}
</style>
