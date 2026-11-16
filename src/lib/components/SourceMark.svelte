<!-- A tiny monogram tag naming the launcher a game came from. -->
<script lang="ts">
	import type { Source } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';

	let { source, labelled = false }: { source: Source; labelled?: boolean } = $props();

	const MONO: Record<Source, string> = {
		steam: 'ST',
		epic: 'EG',
		battlenet: 'BN',
		riot: 'RG',
		ubisoft: 'UB',
		gog: 'GOG',
		rockstar: 'RS',
		xbox: 'XB',
		standalone: 'SA'
	};
</script>

{#if labelled}
	<span class="mark labelled" style="--c: var(--src-{source})">
		<span class="mono" aria-hidden="true">{MONO[source]}</span>{SOURCE_NAMES[source]}
	</span>
{:else}
	<span class="mark" style="--c: var(--src-{source})" title={SOURCE_NAMES[source]}>
		<span class="mono" aria-hidden="true">{MONO[source]}</span>
		<span class="sr-only">{SOURCE_NAMES[source]}</span>
	</span>
{/if}

<style>
	.mark {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		flex: none;
	}
	.mono {
		display: inline-grid;
		place-items: center;
		min-width: 21px;
		height: 15px;
		padding: 0 3px;
		border-radius: 4px;
		font-size: 9.5px;
		font-weight: 700;
		letter-spacing: 0.04em;
		color: var(--c);
		background: color-mix(in srgb, var(--c) 14%, transparent);
		box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 28%, transparent);
	}
	.labelled {
		font-weight: 500;
	}
</style>
