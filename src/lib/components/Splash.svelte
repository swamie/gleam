<!--
  A game's splash art filling its container, with the game's logo drawn over
  it. Without splash art (or when it fails to load) the cover stands in,
  blurred and darkened behind a sharp copy of itself; without either, a
  generated backdrop.

  The logo is placed the way Steam places it: a box that is a percentage of
  a wide region (Steam's library banner shape, so sizes read the same here),
  pinned to one of five places, with the logo fitted inside the box.
-->
<script lang="ts">
	import { artUrl } from '$lib/api';
	import type { Game, LogoLayout } from '$lib/types';
	import GeneratedArt from './GeneratedArt.svelte';

	let {
		game,
		poster = true,
		layout
	}: {
		game: Game;
		poster?: boolean;
		/** Overrides the game's own logo layout, for previewing a change. */
		layout?: LogoLayout;
	} = $props();

	const hero = $derived(artUrl(game.heroArt));
	const cover = $derived(artUrl(game.coverArt));
	const logo = $derived(artUrl(game.logoArt));
	let heroFailed = $state<string | null>(null);
	let coverFailed = $state<string | null>(null);
	let logoFailed = $state<string | null>(null);
	const mode = $derived(
		hero && heroFailed !== hero ? 'hero' : cover && coverFailed !== cover ? 'cover' : 'generated'
	);
	const place = $derived(layout ?? game.logoLayout);
	// A found logo belongs on real splash art; the stand-ins already show the
	// title. A logo the user chose is always shown.
	const showLogo = $derived(!!logo && logoFailed !== logo && (mode === 'hero' || game.hasCustomLogo));
</script>

<div class="splash" aria-hidden="true">
	{#if mode === 'hero'}
		<img class="hero" src={hero} alt="" draggable="false" onerror={() => (heroFailed = hero)} />
	{:else if mode === 'cover'}
		<img class="blur" src={cover} alt="" draggable="false" onerror={() => (coverFailed = cover)} />
		{#if poster && !showLogo}
			<img class="poster" src={cover} alt="" draggable="false" />
		{/if}
	{:else}
		<GeneratedArt name={game.name} />
	{/if}
	{#if showLogo}
		<div class="logo-region {place.position}">
			<img
				class="logo"
				src={logo}
				alt=""
				draggable="false"
				style:width="{place.widthPct}%"
				style:height="{place.heightPct}%"
				onerror={() => (logoFailed = logo)}
			/>
		</div>
	{/if}
</div>

<style>
	.splash {
		position: absolute;
		inset: 0;
		overflow: hidden;
		background: var(--art-bg);
		container-type: size;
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

	.logo-region {
		--side: clamp(12px, 3cqw, 48px);
		--top: clamp(10px, 4cqh, 40px);
		--bottom: clamp(16px, 8cqh, 72px);
		position: absolute;
		z-index: 1;
		left: var(--side);
		right: var(--side);
		/* 85% of a 1920x620 banner as wide as this one, or what fits. */
		height: min(100cqh - var(--top) - var(--bottom), 27.45cqw);
		display: flex;
		pointer-events: none;
	}
	.logo {
		flex: none;
		min-width: 0;
		object-fit: contain;
		filter: drop-shadow(0 2px 12px rgb(0 0 0 / 0.45));
	}
	.bottomLeft,
	.bottomCenter {
		bottom: var(--bottom);
		align-items: flex-end;
	}
	.upperLeft,
	.upperCenter {
		top: var(--top);
		align-items: flex-start;
	}
	.centerCenter {
		top: 50%;
		transform: translateY(-50%);
		align-items: center;
	}
	.bottomCenter,
	.upperCenter,
	.centerCenter {
		justify-content: center;
	}
	.bottomLeft .logo {
		object-position: left bottom;
	}
	.upperLeft .logo {
		object-position: left top;
	}
	.bottomCenter .logo {
		object-position: center bottom;
	}
	.upperCenter .logo {
		object-position: center top;
	}
</style>
