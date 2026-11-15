<!-- Shown in place of the game page when search/filters match nothing. -->
<script lang="ts">
	import SearchX from '@lucide/svelte/icons/search-x';
	import { SOURCE_NAMES } from '$lib/types';
	import { library, SOURCE_ORDER } from '$lib/state/library.svelte';

	const q = $derived(library.query.trim());
	const sources = $derived(SOURCE_ORDER.filter((s) => library.sources.has(s)).map((s) => SOURCE_NAMES[s]));
</script>

<section class="none" aria-live="polite">
	<SearchX size={34} aria-hidden="true" />
	<h1>No games match</h1>
	<p>
		{#if q}Nothing named “<span class="q">{q}</span>”{:else}Nothing{/if}{#if sources.length}
			in {sources.join(', ')}{/if}.
	</p>
	<button type="button" class="btn btn-primary" onclick={() => library.clearFilters()}>Clear filters</button>
</section>

<style>
	.none {
		position: relative;
		z-index: 1;
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 4px;
		padding: 32px;
		text-align: center;
		color: var(--text-3);
	}
	h1 {
		margin: 10px 0 2px;
		font-family: var(--font-display);
		font-size: 28px;
		font-weight: 600;
		color: var(--text-1);
	}
	p {
		margin: 0 0 18px;
		max-width: 46ch;
		color: var(--text-2);
		overflow-wrap: anywhere;
	}
	.q {
		color: var(--text-1);
	}
</style>
