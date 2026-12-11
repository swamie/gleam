<!-- Shown in place of the games when search and filters match nothing. -->
<script lang="ts">
	import { SOURCE_NAMES } from '$lib/types';
	import { library, SOURCE_ORDER } from '$lib/state/library.svelte';

	const q = $derived(library.query.trim());
	const scope = $derived(
		[
			...SOURCE_ORDER.filter((s) => library.sources.has(s)).map((s) => SOURCE_NAMES[s]),
			...(library.updatesOnly ? ['games that need an update'] : [])
		].join(', ')
	);
</script>

<section class="none" aria-live="polite">
	<h1>No games match</h1>
	<p>
		{#if q}Nothing named “<span class="q">{q}</span>”{:else}Nothing{/if}{#if scope}
			in {scope}{/if}.
	</p>
	<button type="button" class="btn" onclick={() => library.clearFilters()}>Clear filters</button>
</section>

<style>
	.none {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		padding: 32px;
		text-align: center;
	}
	h1 {
		margin: 0 0 4px;
		font-family: var(--font-serif);
		font-size: 20px;
		font-weight: 400;
		letter-spacing: -0.015em;
	}
	p {
		margin: 0 0 16px;
		max-width: 46ch;
		color: var(--mute);
		overflow-wrap: anywhere;
	}
	.q {
		color: var(--text);
	}
</style>
