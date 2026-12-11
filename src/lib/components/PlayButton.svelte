<!--
  The big button in the game page's play bar: PLAY, UPDATE (when the
  launcher can be asked to update), UPDATING…, Starting…, Running.
-->
<script lang="ts">
	import Play from '@lucide/svelte/icons/play';
	import Download from '@lucide/svelte/icons/download';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Game } from '$lib/types';
	import { library } from '$lib/state/library.svelte';

	let { game }: { game: Game } = $props();
	const state = $derived(library.primaryAction(game));
	const updateHint = $derived(
		game.source === 'steam'
			? 'Steam checks the game’s files, then downloads the update. The game is not started.'
			: game.source === 'battlenet'
				? 'Opens Battle.net on this game, where you can start the update.'
				: undefined
	);

	function onclick() {
		if (state === 'play') void library.play(game);
		else if (state === 'update') void library.update(game);
	}
</script>

<button
	type="button"
	class="play {state}"
	aria-disabled={state !== 'play' && state !== 'update'}
	aria-busy={state === 'starting' || state === 'updating'}
	aria-label={state === 'play' ? `Play ${game.name}` : state === 'update' ? `Update ${game.name}` : undefined}
	title={state === 'update' ? updateHint : undefined}
	{onclick}
>
	{#if state === 'running'}
		<span class="dot" aria-hidden="true"></span>Running
	{:else if state === 'starting'}
		<LoaderCircle size={20} class="spin" aria-hidden="true" />Starting…
	{:else if state === 'updating'}
		<LoaderCircle size={20} class="spin" aria-hidden="true" />Updating…
	{:else if state === 'update'}
		<Download size={20} strokeWidth={2.6} aria-hidden="true" />Update
	{:else}
		<Play size={18} fill="currentColor" aria-hidden="true" />Play
	{/if}
</button>

<style>
	.play {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 12px;
		width: var(--play-w, 248px);
		height: 64px;
		padding: 0 16px;
		border: 0;
		border-radius: var(--r-sm);
		background: var(--accent);
		color: var(--accent-ink);
		font-family: var(--font-display);
		font-size: 21px;
		font-weight: 800;
		letter-spacing: 0.14em;
		text-transform: uppercase;
		white-space: nowrap;
		box-shadow:
			inset 0 -5px 0 rgb(0 0 0 / 0.22),
			inset 0 2px 0 rgb(255 255 255 / 0.28),
			0 0 0 3px var(--panel);
		transition: background var(--dur-fast);
	}
	.play.play:hover,
	.play.update:hover {
		background: var(--accent-hover);
	}
	.play.play:active,
	.play.update:active {
		box-shadow:
			inset 0 -2px 0 rgb(0 0 0 / 0.22),
			inset 0 2px 0 rgb(255 255 255 / 0.2),
			0 0 0 3px var(--panel);
	}
	.play:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 4px;
	}
	.play.starting,
	.play.updating {
		background: #d99a48;
		font-size: 17px;
		letter-spacing: 0.08em;
	}
	.play.running {
		background: var(--raise);
		color: var(--ok);
		font-size: 17px;
		letter-spacing: 0.08em;
		box-shadow:
			inset 0 0 0 1px var(--ok),
			0 0 0 3px var(--panel);
	}
	.dot {
		width: 10px;
		height: 10px;
		border-radius: 50%;
		background: var(--ok);
	}
</style>
