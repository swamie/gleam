<script lang="ts">
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { needsUpdate } from '$lib/state/library.svelte';
	import { formatPlaytime } from '$lib/format';
	import Cover from './Cover.svelte';

	let {
		game,
		rowId,
		selected,
		current,
		starting,
		onselect,
		onplay,
		onmenu
	}: {
		game: Game;
		/** Unique per row: a game can appear in Recent and in All games. */
		rowId: string;
		selected: boolean;
		/** This row holds the list's tab stop. */
		current: boolean;
		starting: boolean;
		onselect: () => void;
		onplay: () => void;
		onmenu: (e: MouseEvent, el: HTMLElement) => void;
	} = $props();

	const state = $derived(
		game.running
			? 'Running'
			: starting
				? 'Starting'
				: game.updateState === 'updating'
					? 'Updating'
					: game.updateState === 'available'
						? 'Update required'
						: null
	);
</script>

<!-- Keyboard handling lives on the parent listbox (Sidebar). -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
	role="option"
	id={rowId}
	data-row={rowId}
	data-id={game.id}
	class="row"
	class:selected
	aria-selected={selected}
	tabindex={current ? 0 : -1}
	title={game.name}
	onclick={onselect}
	ondblclick={onplay}
	oncontextmenu={(e) => {
		e.preventDefault();
		onmenu(e, e.currentTarget);
	}}
>
	<span class="thumb"><Cover {game} variant="thumb" /></span>
	<span class="txt">
		<span class="name">{game.name}</span>
		<span class="meta">
			{#if game.running}<span class="run">Running</span> · {:else if starting}<span class="run">Starting</span> · {/if}{SOURCE_NAMES[
				game.source
			]} · {formatPlaytime(game.playtimeSecs)}
		</span>
	</span>
	{#if game.running}
		<span class="dot run" aria-hidden="true"></span>
	{:else if needsUpdate(game)}
		<span class="dot" aria-hidden="true" title={state ?? undefined}></span>
	{/if}
	{#if state && !game.running && !starting}<span class="sr-only">{state}</span>{/if}
</div>

<style>
	.row {
		position: relative;
		display: flex;
		align-items: center;
		gap: 11px;
		height: 50px;
		padding: 0 10px 0 8px;
		border-radius: var(--r-md);
		color: var(--text);
		transition: background var(--dur-fast);
	}
	.row:hover {
		background: rgb(255 255 255 / 0.04);
	}
	.row.selected {
		background: var(--raise);
	}
	.row.selected::before {
		content: '';
		position: absolute;
		left: -8px;
		top: 9px;
		bottom: 9px;
		width: 3px;
		border-radius: 2px;
		background: var(--accent);
	}
	.row:focus-visible {
		outline: 2px solid var(--focus);
		outline-offset: -2px;
	}
	.thumb {
		position: relative;
		flex: none;
		width: 30px;
		height: 40px;
		border-radius: 3px;
		overflow: hidden;
		box-shadow: 0 0 0 1px rgb(255 255 255 / 0.06);
	}
	.txt {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.name,
	.meta {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.name {
		font-weight: 600;
	}
	.meta {
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.run {
		color: var(--ok);
	}
	.dot {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--accent);
	}
	.dot.run {
		background: var(--ok);
	}
</style>
