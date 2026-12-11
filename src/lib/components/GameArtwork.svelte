<!--
  The Artwork tab: the splash and cover in use, each with Change and Reset,
  and the logo drawn over the splash with its position and size.
-->
<script lang="ts">
	import ImagePlus from '@lucide/svelte/icons/image-plus';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import Search from '@lucide/svelte/icons/search';
	import type { Game, LogoLayout, LogoPosition } from '$lib/types';
	import { changeArt, changeCover, changeLogo, refetchArt, resetArt, resetCover, resetLogo, setLogoLayout } from '$lib/actions';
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
	const logoNote = $derived(game.hasCustomLogo ? 'Your image' : game.logoArt ? 'Found automatically' : 'None found');

	const POSITIONS: Array<{ id: LogoPosition; label: string }> = [
		{ id: 'upperLeft', label: 'Top left' },
		{ id: 'upperCenter', label: 'Top' },
		{ id: 'centerCenter', label: 'Centre' },
		{ id: 'bottomLeft', label: 'Bottom left' },
		{ id: 'bottomCenter', label: 'Bottom' }
	];

	/** A layout being tried out (while the size slider is dragged) before it is saved. */
	let draft = $state<LogoLayout | null>(null);
	const layout = $derived(draft ?? game.logoLayout);
	const size = $derived(Math.max(layout.widthPct, layout.heightPct));

	async function saveLayout(next: LogoLayout | null) {
		draft = next;
		await setLogoLayout(game, next);
		draft = null;
	}
	const place = (position: LogoPosition) => saveLayout({ ...layout, position });
	// One size for both sides of the box: the logo is fitted inside it, so
	// this scales a logo of any shape.
	const sized = (value: number): LogoLayout => ({ ...layout, widthPct: value, heightPct: value });
</script>

<div class="artwork">
	<div class="pair">
		<figure class="card">
			<figcaption>
				<span class="label-caps">Splash art</span>
				<span class="note">{splashNote}</span>
			</figcaption>
			<div class="frame splash"><Splash {game} poster={false} {layout} /></div>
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

	<section class="logo" aria-label="Logo">
		<div class="logo-head">
			<div class="logo-text">
				<span class="label-caps">Logo</span>
				<span class="note">{logoNote}</span>
				<p>The game’s title, drawn over the splash art. An image with a see-through background works best.</p>
			</div>
			<div class="actions">
				<button type="button" class="btn" disabled={busy} onclick={() => run(() => changeLogo(game))}>
					<ImagePlus size={14} aria-hidden="true" />Change…
				</button>
				{#if game.hasCustomLogo}
					<button type="button" class="btn btn-ghost" disabled={busy} onclick={() => run(() => resetLogo(game))}>
						<RotateCcw size={14} aria-hidden="true" />Reset
					</button>
				{/if}
			</div>
		</div>
		{#if game.logoArt}
			<div class="place">
				<div class="field">
					<span class="field-name" id="logo-pos">Position</span>
					<div class="seg" role="group" aria-labelledby="logo-pos">
						{#each POSITIONS as p (p.id)}
							<button type="button" aria-pressed={layout.position === p.id} onclick={() => place(p.id)}>{p.label}</button>
						{/each}
					</div>
				</div>
				<label class="field">
					<span class="field-name">Size</span>
					<input
						type="range"
						min="10"
						max="100"
						step="1"
						value={size}
						oninput={(e) => (draft = sized(Number(e.currentTarget.value)))}
						onchange={(e) => saveLayout(sized(Number(e.currentTarget.value)))}
					/>
					<span class="pct">{size}%</span>
				</label>
				{#if game.hasCustomLogoLayout}
					<button type="button" class="btn btn-ghost" onclick={() => saveLayout(null)}>
						<RotateCcw size={14} aria-hidden="true" />Reset position
					</button>
				{/if}
			</div>
		{/if}
	</section>

	<div class="again">
		<div>
			<b>Look for artwork again</b>
			<p>Checks the launcher’s files, then official online sources if allowed in Settings, for the splash, cover and logo. Your own images are kept.</p>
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
	.logo {
		margin-top: 22px;
		padding-top: 16px;
		border-top: 1px solid var(--line);
	}
	.logo-head {
		display: flex;
		align-items: flex-start;
		gap: 20px;
	}
	.logo-text {
		flex: 1;
		min-width: 0;
	}
	.logo-text .note {
		margin-left: 10px;
	}
	.logo-text p {
		margin: 4px 0 0;
		color: var(--dim);
	}
	.logo-head .actions {
		margin-top: 0;
		flex: none;
	}
	.place {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 12px 24px;
		margin-top: 14px;
	}
	.field {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.field-name {
		color: var(--mute);
		font-weight: 600;
	}
	.seg {
		display: flex;
		border-radius: var(--r-md);
		box-shadow: 0 0 0 1px var(--line);
		overflow: hidden;
	}
	.seg button {
		padding: 5px 11px;
		border: 0;
		border-right: 1px solid var(--line);
		background: var(--raise);
		color: var(--mute);
		font-weight: 600;
		white-space: nowrap;
	}
	.seg button:last-child {
		border-right: 0;
	}
	.seg button:hover {
		color: var(--text);
	}
	.seg button[aria-pressed='true'] {
		background: var(--accent);
		color: var(--accent-ink);
	}
	.seg button:focus-visible {
		outline-offset: -2px;
	}
	input[type='range'] {
		width: 160px;
		accent-color: var(--accent);
	}
	.pct {
		width: 38px;
		color: var(--dim);
		font-variant-numeric: tabular-nums;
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
