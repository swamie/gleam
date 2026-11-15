<!-- Source chips (multi-select, with counts) and the sort choice. -->
<script lang="ts">
	import { slide } from 'svelte/transition';
	import { prefersReducedMotion } from 'svelte/motion';
	import Check from '@lucide/svelte/icons/check';
	import X from '@lucide/svelte/icons/x';
	import { SOURCE_NAMES } from '$lib/types';
	import { library, SORT_LABELS, SOURCE_ORDER, type SortKey } from '$lib/state/library.svelte';

	const uid = $props.id();
	const chips = $derived(SOURCE_ORDER.filter((s) => library.counts[s] > 0));
	const sortKeys = Object.keys(SORT_LABELS) as SortKey[];
</script>

<div
	id="filter-bar"
	class="filters"
	role="region"
	aria-label="Filter and sort"
	transition:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
>
	<div class="inner">
		<div class="chips" role="group" aria-labelledby="{uid}-src">
			<span class="label" id="{uid}-src">Library</span>
			{#each chips as s (s)}
				{@const on = library.sources.has(s)}
				<button
					type="button"
					class="chip"
					class:on
					aria-pressed={on}
					style="--c: var(--src-{s})"
					onclick={() => library.toggleSource(s)}
				>
					{#if on}<Check size={13} strokeWidth={2.6} aria-hidden="true" />{:else}<span class="dot" aria-hidden="true"></span>{/if}
					{SOURCE_NAMES[s]}
					<span class="count">{library.counts[s]}</span>
				</button>
			{/each}
		</div>

		<div class="right">
			<label class="sort">
				<span class="label">Sort</span>
				<select value={library.sort} onchange={(e) => library.setSort(e.currentTarget.value as SortKey)}>
					{#each sortKeys as k (k)}
						<option value={k}>{SORT_LABELS[k]}</option>
					{/each}
				</select>
			</label>
			{#if library.filtering}
				<button type="button" class="btn btn-ghost clear" onclick={() => library.clearFilters()}>
					<X size={14} aria-hidden="true" />Clear filters
				</button>
			{/if}
		</div>
	</div>
</div>

<style>
	.filters {
		position: relative;
		z-index: 4;
		flex: none;
		background: var(--glass);
		backdrop-filter: blur(20px) saturate(1.2);
		border-bottom: 1px solid var(--line);
	}
	.inner {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px 16px;
		padding: 8px 14px;
		min-height: 48px;
	}
	.chips {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
		flex: 1;
		min-width: 0;
	}
	.label {
		margin-right: 4px;
		color: var(--text-3);
		font-size: var(--text-xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.08em;
	}
	.chip {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		height: 30px;
		padding: 0 10px 0 10px;
		border-radius: var(--r-pill);
		border: 1px solid var(--line-strong);
		background: rgb(255 255 255 / 0.03);
		color: var(--text-2);
		font-size: var(--text-sm);
		font-weight: 500;
		white-space: nowrap;
		transition:
			background var(--dur-fast),
			border-color var(--dur-fast),
			color var(--dur-fast);
	}
	.chip:hover {
		background: rgb(255 255 255 / 0.07);
		color: var(--text-1);
	}
	.chip.on {
		background: var(--accent-wash-strong);
		border-color: rgb(255 176 112 / 0.55);
		color: var(--accent-text);
	}
	.dot {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--c);
	}
	.count {
		min-width: 18px;
		padding: 0 5px;
		border-radius: var(--r-pill);
		background: rgb(255 255 255 / 0.08);
		font-size: 11px;
		font-variant-numeric: tabular-nums;
		text-align: center;
	}
	.right {
		display: flex;
		align-items: center;
		gap: 8px;
		margin-left: auto;
	}
	.sort {
		display: flex;
		align-items: center;
		gap: 4px;
	}
	select {
		height: 30px;
		padding: 0 8px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-strong);
		background: var(--bg-2);
		color: var(--text-1);
		font-size: var(--text-sm);
	}
	.clear {
		height: 30px;
		padding: 0 10px;
		font-size: var(--text-sm);
		color: var(--accent-text);
	}
</style>
