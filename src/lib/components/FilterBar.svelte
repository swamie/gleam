<!--
  The filter row: All, one chip per launcher that has games (multi-select),
  Needs update, a one-click clear, and the sort menu. When the row is hidden
  but filters are on, a one-line summary with Clear stays in its place.
-->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import X from '@lucide/svelte/icons/x';
	import { SOURCE_NAMES } from '$lib/types';
	import { library, SORT_LABELS, SOURCE_ORDER, type SortKey } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { plural } from '$lib/format';

	let { collapsed = false }: { collapsed?: boolean } = $props();

	const chips = $derived(SOURCE_ORDER.filter((s) => library.counts[s] > 0));
	const sortKeys = Object.keys(SORT_LABELS) as SortKey[];
	const allOn = $derived(!library.chipFiltering);
	const summary = $derived(
		[
			...SOURCE_ORDER.filter((s) => library.sources.has(s)).map((s) => SOURCE_NAMES[s]),
			...(library.updatesOnly ? ['Needs update'] : [])
		].join(', ')
	);

	let sortBtn = $state<HTMLButtonElement | null>(null);
	const sortOpen = $derived(ui.menu !== null && ui.menu.opener === sortBtn);

	function openSort() {
		if (!sortBtn) return;
		if (sortOpen) return ui.closeMenu(true);
		const r = sortBtn.getBoundingClientRect();
		ui.openMenu({
			x: r.right - 180,
			y: r.bottom + 4,
			label: 'Sort games by',
			opener: sortBtn,
			items: sortKeys.map((k) => ({
				label: SORT_LABELS[k],
				checked: library.sort === k,
				onSelect: () => library.setSort(k)
			}))
		});
	}
</script>

{#if collapsed}
	{#if library.chipFiltering}
		<div class="row summary" role="status">
			<span class="truncate">
				Showing {library.visible.length} of {plural(library.games.length, 'game')} · <b>{summary}</b>
			</span>
			<button type="button" class="clear" onclick={() => library.showAll()}>
				<X size={13} aria-hidden="true" />Clear filters
			</button>
		</div>
	{/if}
{:else}
	<div id="filter-row" class="row" role="region" aria-label="Filter and sort">
		<div class="chips" role="group" aria-label="Show">
			<button type="button" class="chip" class:on={allOn} aria-pressed={allOn} onclick={() => library.showAll()}>
				All <b>{library.games.length}</b>
			</button>
			{#each chips as s (s)}
				{@const on = library.sources.has(s)}
				<button
					type="button"
					class="chip"
					class:on
					aria-pressed={on}
					onclick={() => library.toggleSource(s)}
				>
					{SOURCE_NAMES[s]} <b>{library.counts[s]}</b>
				</button>
			{/each}
			{#if library.updateCount > 0 || library.updatesOnly}
				<button
					type="button"
					class="chip warn"
					class:on={library.updatesOnly}
					aria-pressed={library.updatesOnly}
					onclick={() => (library.updatesOnly = !library.updatesOnly)}
				>
					Needs update <b>{library.updateCount}</b>
				</button>
			{/if}
		</div>

		{#if library.filtering}
			<button type="button" class="clear" onclick={() => library.clearFilters()}>
				<X size={13} aria-hidden="true" />Clear filters
			</button>
		{/if}

		<button
			bind:this={sortBtn}
			type="button"
			class="sort"
			aria-haspopup="menu"
			aria-expanded={sortOpen}
			onclick={openSort}
		>
			Sort <b>{SORT_LABELS[library.sort]}</b><ChevronDown size={13} strokeWidth={2.6} aria-hidden="true" />
		</button>
	</div>
{/if}

<style>
	.row {
		position: relative;
		z-index: 4;
		flex: none;
		display: flex;
		align-items: center;
		gap: 10px;
		min-height: 46px;
		padding: 0 20px 0 28px;
	}
	.chips {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 4px 6px;
		padding: 8px 0;
	}
	.chip {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		height: 26px;
		padding: 0 11px;
		border: 0;
		border-radius: 13px;
		background: transparent;
		color: var(--mute);
		font-weight: 600;
		white-space: nowrap;
		transition:
			background var(--dur-fast),
			color var(--dur-fast);
	}
	.chip b {
		font-weight: 600;
		color: var(--dim);
		font-variant-numeric: tabular-nums;
	}
	.chip:hover {
		color: var(--text);
		background: var(--raise);
	}
	.chip.on {
		background: var(--raise);
		color: var(--text);
		box-shadow: inset 0 0 0 1px var(--line-2);
	}
	.chip.on b {
		color: var(--mute);
	}
	.chip.warn,
	.chip.warn b {
		color: var(--accent);
	}
	.chip.warn.on {
		box-shadow: inset 0 0 0 1px var(--accent);
	}
	.clear {
		flex: none;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 26px;
		padding: 0 8px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--accent);
		font-weight: 600;
		white-space: nowrap;
	}
	.clear:hover {
		background: var(--raise);
	}
	.sort {
		flex: none;
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 26px;
		padding: 0 8px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--mute);
		white-space: nowrap;
	}
	.sort b {
		color: var(--text);
		font-weight: 600;
	}
	.sort:hover,
	.sort[aria-expanded='true'] {
		background: var(--raise);
	}
	.summary {
		min-height: 34px;
		gap: 12px;
		color: var(--mute);
		border-bottom: 1px solid var(--line);
	}
	.summary b {
		color: var(--text);
		font-weight: 600;
	}
</style>
