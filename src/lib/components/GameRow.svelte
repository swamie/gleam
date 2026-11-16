<script lang="ts">
	import type { Game } from '$lib/types';
	import GameIcon from './GameIcon.svelte';
	import SourceMark from './SourceMark.svelte';

	let {
		game,
		selected,
		starting,
		onselect,
		onplay,
		onmenu
	}: {
		game: Game;
		selected: boolean;
		starting: boolean;
		onselect: () => void;
		onplay: () => void;
		onmenu: (e: MouseEvent, el: HTMLElement) => void;
	} = $props();
</script>

<!-- Keyboard handling lives on the parent listbox (Sidebar). -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
	role="option"
	id="game-{game.id}"
	data-id={game.id}
	class="row"
	class:selected
	class:running={game.running}
	aria-selected={selected}
	tabindex={selected ? 0 : -1}
	title={game.name}
	onclick={onselect}
	ondblclick={onplay}
	oncontextmenu={(e) => {
		e.preventDefault();
		onmenu(e, e.currentTarget);
	}}
>
	<span class="icon-wrap">
		<GameIcon name={game.name} icon={game.icon} size={24} />
		{#if game.running || starting}
			<span class="live" class:starting aria-hidden="true"></span>
		{/if}
	</span>
	<span class="name truncate">{game.name}</span>
	{#if game.running}
		<span class="state">Running</span>
	{:else if starting}
		<span class="state">Starting</span>
	{:else if game.updateState === 'available' || game.updateState === 'updating'}
		<span class="needs-update" title={game.updateState === 'updating' ? 'Updating' : 'Update required'}>
			<span class="sr-only">{game.updateState === 'updating' ? 'Updating' : 'Update required'}</span>
		</span>
	{/if}
	<span class="mark"><SourceMark source={game.source} /></span>
</div>

<style>
	.row {
		position: relative;
		display: flex;
		align-items: center;
		gap: 10px;
		height: var(--row-h);
		margin: 0 8px;
		padding: 0 8px 0 10px;
		border-radius: var(--r-md);
		color: var(--text-2);
		transition:
			background var(--dur-fast),
			color var(--dur-fast);
	}
	.row:hover {
		background: rgb(255 255 255 / 0.06);
		color: var(--text-1);
	}
	.row.selected {
		background: linear-gradient(90deg, var(--accent-wash-strong), var(--accent-wash) 70%, rgb(255 176 112 / 0.04));
		color: var(--accent-text);
	}
	.row.selected::before {
		content: '';
		position: absolute;
		left: -8px;
		top: 8px;
		bottom: 8px;
		width: 3px;
		border-radius: 0 3px 3px 0;
		background: var(--gleam);
	}
	.row:focus-visible {
		box-shadow: inset 0 0 0 2px var(--focus);
	}
	.icon-wrap {
		position: relative;
		flex: none;
		display: grid;
	}
	.live {
		position: absolute;
		right: -2px;
		bottom: -2px;
		width: 9px;
		height: 9px;
		border-radius: 50%;
		background: var(--running);
		box-shadow: 0 0 0 2px var(--bg-1);
		animation: pulse-dot 1.6s ease-in-out infinite;
	}
	.live.starting {
		background: var(--accent);
	}
	.name {
		flex: 1;
		font-size: var(--text-md);
		font-weight: 450;
	}
	.selected .name {
		font-weight: 550;
	}
	.needs-update {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--update);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--update) 18%, transparent);
	}
	.state {
		flex: none;
		font-size: 10.5px;
		font-weight: 600;
		color: var(--running);
		letter-spacing: 0.02em;
	}
	.mark {
		flex: none;
		display: flex;
		opacity: 0.7;
		transition: opacity var(--dur-fast);
	}
	.row:hover .mark,
	.row.selected .mark {
		opacity: 1;
	}
</style>
