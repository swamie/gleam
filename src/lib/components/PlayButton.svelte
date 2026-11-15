<script lang="ts">
	import Play from '@lucide/svelte/icons/play';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Game } from '$lib/types';
	import { library } from '$lib/state/library.svelte';

	let { game }: { game: Game } = $props();
	const starting = $derived(library.starting.has(game.id));
	const state = $derived(game.running ? 'running' : starting ? 'starting' : 'idle');
</script>

<button
	type="button"
	class="play {state}"
	aria-disabled={state !== 'idle'}
	aria-busy={state === 'starting'}
	aria-label={state === 'idle' ? `Play ${game.name}` : undefined}
	onclick={() => library.play(game)}
>
	{#if state === 'running'}
		<span class="dot" aria-hidden="true"></span>Running
	{:else if state === 'starting'}
		<LoaderCircle size={18} class="spin" aria-hidden="true" />Starting…
	{:else}
		<Play size={17} fill="currentColor" aria-hidden="true" />Play
	{/if}
</button>

<style>
	.play {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		height: 46px;
		min-width: 168px;
		padding: 0 26px;
		border: 0;
		border-radius: 11px;
		background: var(--gleam);
		color: var(--accent-ink);
		font-size: 16px;
		font-weight: 650;
		letter-spacing: 0.01em;
		box-shadow:
			0 10px 30px -10px rgb(255 138 92 / 0.65),
			inset 0 1px 0 rgb(255 255 255 / 0.35);
		transition:
			transform var(--dur-fast),
			filter var(--dur-fast),
			box-shadow var(--dur-med);
	}
	.play.idle:hover {
		filter: brightness(1.06);
		transform: translateY(-1px);
		box-shadow:
			0 14px 34px -10px rgb(255 138 92 / 0.8),
			inset 0 1px 0 rgb(255 255 255 / 0.35);
	}
	.play.idle:active {
		transform: translateY(0);
	}
	.play.starting {
		filter: saturate(0.75);
	}
	.play.running {
		background: rgb(127 220 176 / 0.14);
		color: var(--running);
		box-shadow: inset 0 0 0 1px rgb(127 220 176 / 0.45);
	}
	.dot {
		width: 9px;
		height: 9px;
		border-radius: 50%;
		background: var(--running);
		animation: pulse-dot 1.6s ease-in-out infinite;
	}
</style>
