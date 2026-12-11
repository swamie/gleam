<!-- The Details tab: four figures, then where the game lives and how it starts. -->
<script lang="ts">
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { openFolder } from '$lib/actions';
	import { fileName, formatDate, formatLastPlayed, formatPlaytime } from '$lib/format';

	let { game }: { game: Game } = $props();

	const sourceName = $derived(SOURCE_NAMES[game.source]);
	const status = $derived(
		game.running
			? 'Running'
			: game.updateState === 'available'
				? 'Update required'
				: game.updateState === 'updating'
					? 'Updating'
					: game.updateState === 'current'
						? 'Up to date'
						: 'Installed'
	);
	const lastPlayedFull = $derived(
		game.lastPlayed
			? new Date(game.lastPlayed * 1000).toLocaleString(undefined, { dateStyle: 'full', timeStyle: 'short' })
			: undefined
	);
	const launchesThrough = $derived(
		game.source === 'standalone' ? 'Its own executable' : game.source === 'riot' ? 'Riot Client' : sourceName
	);
	const uninstallText = $derived(
		!game.uninstall ? null : game.uninstall.kind === 'url' ? `Through ${sourceName}` : 'Its own uninstaller'
	);
</script>

<div class="details">
	<dl class="stats">
		<div class="stat">
			<dt class="label-caps">Time played</dt>
			<dd>{formatPlaytime(game.playtimeSecs)}</dd>
		</div>
		<div class="stat">
			<dt class="label-caps">Last played</dt>
			<dd title={lastPlayedFull}>{formatLastPlayed(game.lastPlayed, library.now)}</dd>
		</div>
		<div class="stat">
			<dt class="label-caps">Status</dt>
			<dd class:warn={game.updateState === 'available' || game.updateState === 'updating'} class:ok={game.running}>
				{status}
			</dd>
		</div>
		<div class="stat">
			<dt class="label-caps">Added</dt>
			<dd>{formatDate(game.addedAt, library.now)}</dd>
		</div>
	</dl>

	<dl class="facts">
		<div class="fact">
			<dt>Install location</dt>
			<dd>
				{#if game.installDir}
					<button type="button" class="link-btn path" title="Open {game.installDir}" onclick={() => openFolder(game)}>
						<FolderOpen size={14} aria-hidden="true" />
						<span class="truncate">{game.installDir}</span>
					</button>
				{:else}
					<span class="muted">Unknown</span>
				{/if}
			</dd>
		</div>
		<div class="fact">
			<dt>Executable</dt>
			<dd>
				{#if game.exePath}
					<span class="truncate selectable block" title={game.exePath}>{fileName(game.exePath)}</span>
				{:else if game.launch.kind === 'url'}
					<span class="muted">Managed by {sourceName}</span>
				{:else}
					<span class="muted">Unknown</span>
				{/if}
			</dd>
		</div>
		<div class="fact">
			<dt>Launches through</dt>
			<dd>{launchesThrough}</dd>
		</div>
		<div class="fact">
			<dt>Uninstall</dt>
			<dd>
				{#if uninstallText}
					<button type="button" class="link-btn" onclick={() => ui.openDialog({ kind: 'uninstall', game })}>
						{uninstallText}
					</button>
				{:else}
					<span class="muted">Gleam doesn’t know an uninstaller for this game</span>
				{/if}
			</dd>
		</div>
	</dl>
</div>

<style>
	.details {
		padding: 22px 28px 28px;
		max-width: 1100px;
	}
	dl {
		margin: 0;
	}
	dd {
		margin: 0;
		min-width: 0;
	}
	.stats {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		border: 1px solid var(--line);
		border-radius: var(--r-lg);
		background: var(--panel);
	}
	.stat {
		padding: 14px 18px;
		border-left: 1px solid var(--line);
		min-width: 0;
	}
	.stat:first-child {
		border-left: 0;
	}
	.stat dt {
		color: var(--dim);
	}
	.stat dd {
		margin-top: 3px;
		font-family: var(--font-display);
		font-size: 22px;
		font-weight: 650;
		letter-spacing: -0.01em;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		font-variant-numeric: tabular-nums;
	}
	.stat dd.warn {
		color: var(--accent);
	}
	.stat dd.ok {
		color: var(--ok);
	}
	.facts {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 0 40px;
		margin-top: 24px;
	}
	.fact {
		display: flex;
		gap: 14px;
		min-width: 0;
		padding: 10px 0;
		border-bottom: 1px solid var(--line);
	}
	.fact dt {
		width: 120px;
		flex: none;
		color: var(--dim);
	}
	.fact dd {
		flex: 1;
	}
	.path :global(svg) {
		flex: none;
	}
	.muted {
		color: var(--dim);
	}
	.block {
		display: block;
	}
	@container (max-width: 760px) {
		.details {
			padding: 18px 20px 24px;
		}
		.stats {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
		.stat:nth-child(3) {
			border-left: 0;
		}
		.stat:nth-child(n + 3) {
			border-top: 1px solid var(--line);
		}
		.stat dd {
			font-size: 19px;
		}
		.facts {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
