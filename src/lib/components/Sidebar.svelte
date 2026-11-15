<!--
  The game list (listbox). Up/Down/Home/End/PageUp/PageDown move the
  selection, typing jumps to a matching name, Enter plays, and the context
  menu key or Shift+F10 opens the game menu.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { gameMenu, openGameMenuAt } from '$lib/actions';
	import { plural } from '$lib/format';
	import type { Game } from '$lib/types';
	import GameRow from './GameRow.svelte';

	let listEl = $state<HTMLDivElement | null>(null);
	let typed = '';
	let typedAt = 0;

	const total = $derived(library.games.length);
	const shown = $derived(library.visible.length);

	// Keep the selected row in view whenever the selection or list changes.
	$effect(() => {
		const id = library.selectedId;
		void library.visible;
		if (!id || !listEl) return;
		void tick().then(() => {
			listEl?.querySelector(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' });
		});
	});

	async function selectAndFocus(game: Game | undefined) {
		if (!game) return;
		library.select(game.id);
		await tick();
		listEl?.querySelector<HTMLElement>(`[data-id="${CSS.escape(game.id)}"]`)?.focus({ preventScroll: true });
	}

	function onkeydown(e: KeyboardEvent) {
		const list = library.visible;
		if (!list.length) return;
		const i = list.findIndex((g) => g.id === library.selectedId);
		const page = Math.max(1, Math.floor((listEl?.clientHeight ?? 360) / 36) - 1);
		const current = list[i];
		if ((e.key === 'F10' && e.shiftKey) || e.key === 'ContextMenu') {
			e.preventDefault();
			const row = listEl?.querySelector<HTMLElement>(`[data-id="${CSS.escape(current?.id ?? '')}"]`);
			if (current && row) openGameMenuAt(current, row);
			return;
		}
		switch (e.key) {
			case 'ArrowDown':
				void selectAndFocus(list[Math.min(i + 1, list.length - 1)]);
				break;
			case 'ArrowUp':
				void selectAndFocus(list[Math.max(i - 1, 0)]);
				break;
			case 'Home':
				void selectAndFocus(list[0]);
				break;
			case 'End':
				void selectAndFocus(list[list.length - 1]);
				break;
			case 'PageDown':
				void selectAndFocus(list[Math.min(i + page, list.length - 1)]);
				break;
			case 'PageUp':
				void selectAndFocus(list[Math.max(i - page, 0)]);
				break;
			case 'Enter':
				if (current) void library.play(current);
				break;
			default: {
				if (e.key.length !== 1 || e.ctrlKey || e.altKey || e.metaKey) return;
				// Type-ahead: jump to the next name starting with what was typed.
				const now = Date.now();
				typed = now - typedAt > 700 ? e.key : typed + e.key;
				typedAt = now;
				const q = typed.toLowerCase();
				const start = typed.length === 1 ? i + 1 : i;
				for (let k = 0; k < list.length; k++) {
					const g = list[(start + k + list.length) % list.length];
					if (g.name.toLowerCase().startsWith(q)) {
						void selectAndFocus(g);
						break;
					}
				}
				if (e.key === ' ') break;
				return;
			}
		}
		e.preventDefault();
	}

	function onmenu(game: Game, e: MouseEvent, el: HTMLElement) {
		library.select(game.id);
		el.focus({ preventScroll: true });
		ui.openMenu({
			x: e.clientX,
			y: e.clientY,
			label: `Actions for ${game.name}`,
			items: gameMenu(game),
			opener: el
		});
	}
</script>

<aside class="sidebar" aria-label="Games">
	<div class="head">
		{#if library.filtering}
			<span class="count" aria-live="polite">{shown} of {plural(total, 'game')}</span>
			<button type="button" class="clear" onclick={() => library.clearFilters()}>Clear filters</button>
		{:else}
			<span class="count">{plural(total, 'game')}</span>
		{/if}
	</div>

	<!-- svelte-ignore a11y_interactive_supports_focus -->
	<div
		bind:this={listEl}
		id="game-list"
		class="list"
		role="listbox"
		aria-label="Games"
		{onkeydown}
	>
		{#each library.visible as game (game.id)}
			<GameRow
				{game}
				selected={game.id === library.selectedId}
				starting={library.starting.has(game.id)}
				onselect={() => library.select(game.id)}
				onplay={() => library.play(game)}
				onmenu={(e, el) => onmenu(game, e, el)}
			/>
		{:else}
			<p class="nothing">No games match.</p>
		{/each}
	</div>
</aside>

<style>
	.sidebar {
		position: relative;
		z-index: 2;
		display: flex;
		flex-direction: column;
		width: var(--sidebar-w);
		flex: none;
		min-height: 0;
		background: linear-gradient(180deg, rgb(10 13 28 / 0.62), rgb(10 13 28 / 0.78));
		backdrop-filter: blur(24px) saturate(1.15);
		border-right: 1px solid var(--line);
	}
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		height: 34px;
		padding: 0 18px;
		flex: none;
	}
	.count {
		color: var(--text-3);
		font-size: var(--text-xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		white-space: nowrap;
	}
	.clear {
		border: 0;
		background: transparent;
		padding: 2px 6px;
		margin-right: -6px;
		border-radius: 5px;
		color: var(--accent-text);
		font-size: var(--text-xs);
		font-weight: 600;
	}
	.clear:hover {
		background: rgb(255 255 255 / 0.07);
	}
	.list {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		padding: 0 0 12px;
		scroll-padding: 8px;
	}
	.nothing {
		margin: 16px 18px;
		color: var(--text-3);
		font-size: var(--text-sm);
	}
</style>
