<!--
  The grid of cover tiles. One tile is in the tab order at a time; arrow
  keys, Home/End and PageUp/PageDown move between tiles, Enter opens the
  game page, the menu key or Shift+F10 opens the game menu. Hovering or
  focusing a tile shows its Play button.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import Play from '@lucide/svelte/icons/play';
	import Download from '@lucide/svelte/icons/download';
	import { SOURCE_NAMES } from '$lib/types';
	import type { Game } from '$lib/types';
	import { library, needsUpdate } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { isMenuKey, openGameMenuAt, openGameMenuAtPointer } from '$lib/actions';
	import { formatPlaytime } from '$lib/format';
	import Cover from './Cover.svelte';

	let { inert = false }: { inert?: boolean } = $props();

	let gridEl = $state<HTMLUListElement | null>(null);
	let scroller = $state<HTMLDivElement | null>(null);

	const list = $derived(library.visible);
	/** The tile in the tab order: the selected game, or the first. */
	const current = $derived(list.find((g) => g.id === library.selectedId)?.id ?? list[0]?.id ?? null);

	function tileEl(id: string): HTMLElement | null {
		return gridEl?.querySelector<HTMLElement>(`[data-tile="${CSS.escape(id)}"]`) ?? null;
	}

	async function moveTo(game: Game | undefined) {
		if (!game) return;
		library.select(game.id);
		await tick();
		const el = tileEl(game.id);
		el?.focus({ preventScroll: true });
		el?.scrollIntoView({ block: 'nearest' });
	}

	function columns(): number {
		if (!gridEl) return 1;
		return Math.max(1, getComputedStyle(gridEl).gridTemplateColumns.split(' ').filter(Boolean).length);
	}

	function onkeydown(e: KeyboardEvent, game: Game, i: number) {
		if (isMenuKey(e)) {
			e.preventDefault();
			openGameMenuAt(game, e.currentTarget as HTMLElement);
			return;
		}
		const cols = columns();
		const rows = Math.max(1, Math.floor((scroller?.clientHeight ?? 600) / 300));
		let next: number | null = null;
		switch (e.key) {
			case 'ArrowRight':
				next = Math.min(i + 1, list.length - 1);
				break;
			case 'ArrowLeft':
				next = Math.max(i - 1, 0);
				break;
			case 'ArrowDown':
				next = i + cols < list.length ? i + cols : i;
				break;
			case 'ArrowUp':
				next = i - cols >= 0 ? i - cols : i;
				break;
			case 'Home':
				next = 0;
				break;
			case 'End':
				next = list.length - 1;
				break;
			case 'PageDown':
				next = Math.min(i + cols * rows, list.length - 1);
				break;
			case 'PageUp':
				next = Math.max(i - cols * rows, 0);
				break;
			default:
				return;
		}
		e.preventDefault();
		void moveTo(list[next]);
	}

	function open(game: Game) {
		library.select(game.id);
		ui.openPage(game.id);
	}

	function statusText(game: Game): string {
		if (game.running) return ', running';
		if (library.starting.has(game.id)) return ', starting';
		if (game.updateState === 'updating') return ', updating';
		if (game.updateState === 'available') return ', update required';
		return '';
	}
</script>

<div class="scroller" bind:this={scroller} {inert}>
	<ul class="grid" bind:this={gridEl} aria-label="Games">
		{#each list as game, i (game.id)}
			{@const starting = !game.running && library.starting.has(game.id)}
			{@const action = library.primaryAction(game)}
			<li
				class="tile"
				oncontextmenu={(e) => {
					e.preventDefault();
					library.select(game.id);
					const opener = tileEl(game.id);
					if (opener) {
						opener.focus({ preventScroll: true });
						openGameMenuAtPointer(game, e, opener);
					}
				}}
			>
				<button
					type="button"
					class="open"
					data-tile={game.id}
					tabindex={game.id === current ? 0 : -1}
					aria-label="{game.name}, {SOURCE_NAMES[game.source]}, {formatPlaytime(game.playtimeSecs)}{statusText(game)}"
					onclick={() => open(game)}
					onfocus={() => library.select(game.id)}
					onkeydown={(e) => onkeydown(e, game, i)}
				>
					<span class="art">
						<Cover {game} />
						{#if game.running}
							<span class="tag run">RUNNING</span>
						{:else if starting}
							<span class="tag">STARTING</span>
						{:else if needsUpdate(game)}
							<span class="tag">{game.updateState === 'updating' ? 'UPDATING' : 'UPDATE'}</span>
						{/if}
					</span>
					<span class="name">{game.name}</span>
					<span class="meta">{SOURCE_NAMES[game.source]} · {formatPlaytime(game.playtimeSecs)}</span>
				</button>
				{#if action === 'play' || action === 'update'}
					<button
						type="button"
						class="go"
						tabindex={game.id === current ? 0 : -1}
						aria-label="{action === 'update' ? 'Update' : 'Play'} {game.name}"
						onclick={() => library.playOrUpdate(game)}
					>
						{#if action === 'update'}
							<Download size={14} strokeWidth={2.6} aria-hidden="true" />Update
						{:else}
							<Play size={13} fill="currentColor" aria-hidden="true" />Play
						{/if}
					</button>
				{/if}
			</li>
		{/each}
	</ul>
</div>

<style>
	.scroller {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		scroll-padding: 12px 0;
	}
	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(146px, 1fr));
		gap: 20px 18px;
		margin: 0;
		padding: 4px 28px 28px;
		list-style: none;
	}
	.tile {
		position: relative;
		min-width: 0;
		container-type: inline-size;
	}
	.open {
		display: block;
		width: 100%;
		padding: 0;
		border: 0;
		background: transparent;
		text-align: left;
		color: var(--text);
		border-radius: var(--r-md);
	}
	.open:focus-visible {
		outline: none;
	}
	.art {
		position: relative;
		display: block;
		aspect-ratio: 2 / 3;
		margin-bottom: 8px;
		border-radius: var(--r-md);
		overflow: hidden;
		background: var(--raise);
		box-shadow: 0 0 0 1px rgb(255 255 255 / 0.06);
		transition: box-shadow var(--dur-fast);
	}
	.art::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(to top, rgb(10 8 20 / 0.85), transparent 55%);
		opacity: 0;
		transition: opacity var(--dur-fast);
	}
	.tile:hover .art,
	.tile:focus-within .art {
		box-shadow: 0 0 0 2px var(--accent);
	}
	.tile:hover .art::after,
	.tile:focus-within .art::after {
		opacity: 1;
	}
	.open:focus-visible .art {
		box-shadow:
			0 0 0 2px var(--bg),
			0 0 0 4px var(--focus);
	}
	.tag {
		position: absolute;
		z-index: 1;
		left: 6px;
		top: 6px;
		display: inline-flex;
		align-items: center;
		height: 18px;
		padding: 0 6px;
		border-radius: 3px;
		background: var(--accent);
		color: var(--accent-ink);
		font-size: 10px;
		font-weight: 800;
		letter-spacing: 0.05em;
	}
	.tag.run {
		background: var(--ok);
		color: var(--ok-ink);
	}
	.name,
	.meta {
		display: block;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.name {
		font-weight: 600;
	}
	.meta {
		margin-top: 1px;
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.go {
		position: absolute;
		z-index: 2;
		left: 10px;
		right: 10px;
		/* The cover is 2:3, so its bottom sits at 150% of the tile width. */
		top: calc(150cqw - 42px);
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		height: 32px;
		border: 0;
		border-radius: var(--r-sm);
		background: var(--accent);
		color: var(--accent-ink);
		font-weight: 700;
		opacity: 0;
		pointer-events: none;
		transition: opacity var(--dur-fast);
	}
	.go:hover {
		background: var(--accent-hover);
	}
	.tile:hover .go,
	.tile:focus-within .go {
		opacity: 1;
		pointer-events: auto;
	}
	.go:focus-visible {
		outline: 2px solid var(--text);
		outline-offset: 2px;
	}
</style>
