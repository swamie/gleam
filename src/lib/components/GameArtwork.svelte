<!-- The Artwork tab: the splash and cover in use, each with Change and Reset. -->
<script lang="ts">
	import ImagePlus from '@lucide/svelte/icons/image-plus';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import Search from '@lucide/svelte/icons/search';
	import type { Game } from '$lib/types';
	import { changeArt, changeCover, refetchArt, resetArt, resetCover } from '$lib/actions';
	import Cover from './Cover.svelte';
	import Splash from './Splash.svelte';

	let { game }: { game: Game } = $props();

	let busy = $state(false);
	async function run(op: () => Promise<void>) {
		if (busy) return;
		busy = true;
		try {
			await op();
		} finally {
			busy = false;
		}
	}

	const splashNote = $derived(
		game.hasCustomArt ? 'Your image' : game.heroArt ? 'Found automatically' : game.coverArt ? 'None found: the cover stands in' : 'None found: generated'
	);
	const coverNote = $derived(
		game.hasCustomCover ? 'Your image' : game.coverArt ? 'Found automatically' : 'None found: generated'
	);
</script>

<div class="artwork">
	<div class="pair">
		<figure class="card">
			<figcaption>
				<span class="label-caps">Splash art</span>
				<span class="note">{splashNote}</span>
			</figcaption>
			<div class="frame splash"><Splash {game} poster={false} /></div>
			<div class="actions">
				<button type="button" class="btn" disabled={busy} onclick={() => run(() => changeArt(game))}>
					<ImagePlus size={14} aria-hidden="true" />Change…
				</button>
				{#if game.hasCustomArt}
					<button type="button" class="btn btn-ghost" disabled={busy} onclick={() => run(() => resetArt(game))}>
						<RotateCcw size={14} aria-hidden="true" />Reset
					</button>
				{/if}
			</div>
		</figure>

		<figure class="card">
			<figcaption>
				<span class="label-caps">Cover</span>
				<span class="note">{coverNote}</span>
			</figcaption>
			<div class="frame cover"><Cover {game} /></div>
			<div class="actions">
				<button type="button" class="btn" disabled={busy} onclick={() => run(() => changeCover(game))}>
					<ImagePlus size={14} aria-hidden="true" />Change…
				</button>
				{#if game.hasCustomCover}
					<button type="button" class="btn btn-ghost" disabled={busy} onclick={() => run(() => resetCover(game))}>
						<RotateCcw size={14} aria-hidden="true" />Reset
					</button>
				{/if}
			</div>
		</figure>
	</div>

	<div class="again">
		<div>
			<b>Look for artwork again</b>
			<p>Checks the launcher’s files, then official online sources if allowed in Settings. Your own images are kept.</p>
		</div>
		<button type="button" class="btn" disabled={busy} onclick={() => run(() => refetchArt(game))}>
			<Search size={14} aria-hidden="true" />Look again
		</button>
	</div>
</div>

<style>
	.artwork {
		padding: 22px 28px 28px;
		max-width: 1000px;
	}
	.pair {
		display: grid;
		/* 8:3 makes a 16:9 splash and a 2:3 cover the same height. */
		grid-template-columns: minmax(0, 8fr) minmax(0, 3fr);
		gap: 20px;
	}
	figure {
		margin: 0;
		min-width: 0;
	}
	figcaption {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 10px;
		margin-bottom: 8px;
	}
	.note {
		color: var(--dim);
		font-size: var(--text-sm);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		min-width: 0;
	}
	.frame {
		position: relative;
		border-radius: var(--r-md);
		overflow: hidden;
		background: var(--raise);
		box-shadow: 0 0 0 1px var(--line);
	}
	.splash {
		aspect-ratio: 16 / 9;
	}
	.cover {
		aspect-ratio: 2 / 3;
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
		margin-top: 10px;
	}
	.again {
		display: flex;
		align-items: center;
		gap: 20px;
		margin-top: 24px;
		padding-top: 16px;
		border-top: 1px solid var(--line);
	}
	.again > div {
		flex: 1;
		min-width: 0;
	}
	.again b {
		font-weight: 600;
	}
	.again p {
		margin: 2px 0 0;
		color: var(--dim);
	}
	@container (max-width: 760px) {
		.artwork {
			padding: 18px 20px 24px;
		}
		.note {
			display: none;
		}
	}
</style>
