<!--
  Backdrop for games without splash art: an abstract composition whose hues,
  glows and motif are derived from the game's name, so each game always gets
  the same, distinct image.
-->
<script lang="ts">
	import { initialOf, paletteFor, seeded } from '$lib/art';

	let { name }: { name: string } = $props();
	const uid = $props.id();

	const art = $derived.by(() => {
		const p = paletteFor(name);
		const rand = seeded(p.seed);
		const glows = [p.hue, p.hue2, (p.hue + 180) % 360].map((h, i) => ({
			h,
			x: 200 + rand() * 1200,
			y: 100 + rand() * 600,
			r: 380 + rand() * 420,
			o: i === 2 ? 0.18 : 0.42
		}));
		const motif = p.seed % 3;
		const cx = 900 + rand() * 500;
		const cy = 200 + rand() * 400;
		const angle = Math.floor(rand() * 60) - 30;
		return { ...p, glows, motif, cx, cy, angle, letter: initialOf(name) };
	});
</script>

<svg
	class="gen"
	viewBox="0 0 1600 900"
	preserveAspectRatio="xMidYMid slice"
	aria-hidden="true"
	focusable="false"
>
	<defs>
		<linearGradient id="{uid}-base" x1="0" y1="0" x2="1" y2="1">
			<stop offset="0" stop-color="hsl({art.hue} 42% 22%)" />
			<stop offset="0.55" stop-color="hsl({art.hue2} 40% 12%)" />
			<stop offset="1" stop-color="hsl({art.hue2} 45% 6%)" />
		</linearGradient>
		{#each art.glows as g, i (i)}
			<radialGradient id="{uid}-glow{i}">
				<stop offset="0" stop-color="hsl({g.h} 75% 58%)" stop-opacity={g.o} />
				<stop offset="1" stop-color="hsl({g.h} 75% 58%)" stop-opacity="0" />
			</radialGradient>
		{/each}
	</defs>

	<rect width="1600" height="900" fill="url(#{uid}-base)" />
	{#each art.glows as g, i (i)}
		<circle cx={g.x} cy={g.y} r={g.r} fill="url(#{uid}-glow{i})" />
	{/each}

	<g stroke="hsl({art.hue} 80% 85%)" fill="none" opacity="0.07">
		{#if art.motif === 0}
			{#each Array.from({ length: 16 }, (_, i) => i) as i (i)}
				<circle cx={art.cx} cy={art.cy} r={60 + i * 52} stroke-width="1.5" />
			{/each}
		{:else if art.motif === 1}
			<g transform="rotate({art.angle} 800 450)">
				{#each Array.from({ length: 40 }, (_, i) => i) as i (i)}
					<line x1="-400" y1={i * 44 - 400} x2="2000" y2={i * 44 - 400} stroke-width="1.5" />
				{/each}
			</g>
		{:else}
			{#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
				<path
					d="M -100 {700 - i * 38} Q 800 {300 - i * 30 + art.angle * 4} 1700 {650 - i * 34}"
					stroke-width="1.5"
				/>
			{/each}
		{/if}
	</g>

	<text
		x="1180"
		y="760"
		text-anchor="middle"
		font-family="Fraunces Variable, Georgia, serif"
		font-size="820"
		font-weight="700"
		fill="hsl({art.hue} 70% 85%)"
		opacity="0.06">{art.letter}</text
	>
</svg>

<style>
	.gen {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		display: block;
	}
</style>
