<!--
  The list view's game list (listbox): "Recent" (the five most recently
  played) above "All games", or just the results while filtering.
  Up/Down/Home/End/PageUp/PageDown move the selection, typing jumps to a
  matching name, Enter or a double-click plays, and the menu key or
  Shift+F10 opens the game menu.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { library } from '$lib/state/library.svelte';
	import { gameMenu, isMenuKey, openGameMenuAt } from '$lib/actions';
	import { ui } from '$lib/state/ui.svelte';
	import { plural } from '$lib/format';
	import type { Game } from '$lib/types';
	import GameRow from './GameRow.svelte';

	interface Row {
		key: string;
		game: Game;
	}

	let listEl = $state<HTMLDivElement | null>(null);
	let typed = '';
	let typedAt = 0;
	/** The row holding the tab stop (a game can appear twice). */
	let cursor = $state<string | null>(null);

	const showRecent = $derived(!library.filtering && library.recent.length > 0 && library.games.length > 5);
	const recentRows = $derived<Row[]>(showRecent ? library.recent.map((g) => ({ key: `recent-${g.id}`, game: g })) : []);
	const allRows = $derived<Row[]>(library.visible.map((g) => ({ key: `all-${g.id}`, game: g })));
	const rows = $derived([...recentRows, ...allRows]);

	// Keep the tab stop on a row of the selected game.
	$effect(() => {
		const id = library.selectedId;
		const r = rows;
		const cur = r.find((x) => x.key === cursor);
		if (cur && cur.game.id === id) return;
		cursor = (r.find((x) => x.key === `all-${id}`) ?? r.find((x) => x.game.id === id) ?? r[0])?.key ?? null;
	});

	// Keep that row in view.
	$effect(() => {
		const key = cursor;
		if (!key || !listEl) return;
		void tick().then(() => {
			listEl?.querySelector(`[data-row="${CSS.escape(key)}"]`)?.scrollIntoView({ block: 'nearest' });
		});
	});

	async function moveTo(row: Row | undefined) {
		if (!row) return;
		cursor = row.key;
		library.select(row.game.id);
		await tick();
		listEl?.querySelector<HTMLElement>(`[data-row="${CSS.escape(row.key)}"]`)?.focus({ preventScroll: true });
	}

	function onkeydown(e: KeyboardEvent) {
		const list = rows;
		if (!list.length) return;
		const i = Math.max(0, list.findIndex((r) => r.key === cursor));
		const page = Math.max(1, Math.floor((listEl?.clientHeight ?? 400) / 50) - 1);
		const current = list[i];
		if (isMenuKey(e)) {
			e.preventDefault();
			const row = listEl?.querySelector<HTMLElement>(`[data-row="${CSS.escape(current.key)}"]`);
			if (row) openGameMenuAt(current.game, row);
			return;
		}
		switch (e.key) {
			case 'ArrowDown':
				void moveTo(list[Math.min(i + 1, list.length - 1)]);
				break;
			case 'ArrowUp':
				void moveTo(list[Math.max(i - 1, 0)]);
				break;
			case 'Home':
				void moveTo(list[0]);
				break;
			case 'End':
				void moveTo(list[list.length - 1]);
				break;
			case 'PageDown':
				void moveTo(list[Math.min(i + page, list.length - 1)]);
				break;
			case 'PageUp':
				void moveTo(list[Math.max(i - page, 0)]);
				break;
			case 'Enter':
				library.playOrUpdate(current.game);
				break;
			default: {
				if (e.key.length !== 1 || e.ctrlKey || e.altKey || e.metaKey) return;
				// Type-ahead over All games: jump to the next name starting with what was typed.
				const now = Date.now();
				typed = now - typedAt > 700 ? e.key : typed + e.key;
				typedAt = now;
				const q = typed.toLowerCase();
				const all = allRows;
				const at = all.findIndex((r) => r.game.id === current.game.id);
				const start = typed.length === 1 ? at + 1 : Math.max(at, 0);
				for (let k = 0; k < all.length; k++) {
					const r = all[(start + k + all.length) % all.length];
					if (r.game.name.toLowerCase().startsWith(q)) {
						void moveTo(r);
						break;
					}
				}
				if (e.key === ' ') break;
				return;
			}
		}
		e.preventDefault();
	}

	function onmenu(row: Row, e: MouseEvent, el: HTMLElement) {
		cursor = row.key;
		library.select(row.game.id);
		el.focus({ preventScroll: true });
		ui.openMenu({
			x: e.clientX,
			y: e.clientY,
			label: `Actions for ${row.game.name}`,
			items: gameMenu(row.game),
			opener: el
		});
	}
</script>

{#snippet rowFor(row: Row)}
	<GameRow
		game={row.game}
		rowId={row.key}
		selected={row.game.id === library.selectedId}
		current={row.key === cursor}
		starting={library.starting.has(row.game.id)}
		onselect={() => {
			cursor = row.key;
			library.select(row.game.id);
		}}
		onplay={() => library.playOrUpdate(row.game)}
		onmenu={(e, el) => onmenu(row, e, el)}
	/>
{/snippet}

<aside class="sidebar" aria-label="Games">
	{#if library.filtering}
		<div class="filtered label-caps">
			<span aria-live="polite">{library.visible.length} of {plural(library.games.length, 'game')}</span>
			<button type="button" class="clear" onclick={() => library.clearFilters()}>Clear filters</button>
		</div>
	{/if}
	<!-- svelte-ignore a11y_interactive_supports_focus -->
	<div bind:this={listEl} id="game-list" class="list" role="listbox" aria-label="Games" {onkeydown}>
		{#if showRecent}
			<div role="group" aria-labelledby="h-recent">
				<h2 id="h-recent" class="label-caps">Recent</h2>
				{#each recentRows as row (row.key)}
					{@render rowFor(row)}
				{/each}
			</div>
		{/if}
		<div role="group" aria-labelledby="h-all">
			{#if library.filtering}
				<h2 id="h-all" class="sr-only">Matching games</h2>
			{:else}
				<h2 id="h-all" class="label-caps">All games · {library.games.length}</h2>
			{/if}
			{#each allRows as row (row.key)}
				{@render rowFor(row)}
			{:else}
				<p class="nothing">No games match.</p>
			{/each}
		</div>
	</div>
</aside>

<style>
	.sidebar {
		display: flex;
		flex-direction: column;
		width: clamp(240px, 23vw, 292px);
		flex: none;
		min-height: 0;
		background: var(--panel);
		border-right: 1px solid var(--line);
	}
	.list {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		padding: 10px 8px 12px;
		scroll-padding: 30px 0 8px;
	}
	h2 {
		margin: 0;
		padding: 10px 8px 6px;
	}
	.filtered {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		flex: none;
		padding: 16px 16px 2px;
	}
	.clear {
		border: 0;
		background: transparent;
		padding: 2px 6px;
		margin-right: -6px;
		border-radius: var(--r-sm);
		color: var(--accent);
		font-size: var(--text-xs);
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: none;
	}
	.clear:hover {
		background: var(--raise);
	}
	.nothing {
		margin: 8px;
		color: var(--dim);
	}
</style>
