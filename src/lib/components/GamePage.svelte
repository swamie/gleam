<!--
  The selected game's page. The splash art itself is drawn by Backdrop behind
  this; the page lays the title low on the art, then the actions and details.
-->
<script lang="ts">
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import Square from '@lucide/svelte/icons/square';
	import { accounts, accountLabel } from '$lib/state/accounts.svelte';
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { fileName, formatDate, formatLastPlayed, formatPlaytime } from '$lib/format';
	import { openFolder, openGameMenuAt } from '$lib/actions';
	import PlayButton from './PlayButton.svelte';
	import SourceMark from './SourceMark.svelte';

	let { game }: { game: Game } = $props();

	let moreBtn = $state<HTMLButtonElement | null>(null);
	const moreOpen = $derived(ui.menu !== null && ui.menu.opener === moreBtn);
	const sourceName = $derived(SOURCE_NAMES[game.source]);
	const stopping = $derived(library.stopping.has(game.id));
	const account = $derived(accounts.find(game.accountId));
	const wrongAccount = $derived(
		game.source === 'steam' && !!account && !!accounts.active && accounts.active.id !== account.id
	);

	const lastPlayedFull = $derived(
		game.lastPlayed ? new Date(game.lastPlayed * 1000).toLocaleString(undefined, { dateStyle: 'full', timeStyle: 'short' }) : undefined
	);

	function showSource() {
		library.showOnly(game.source);
		ui.filterOpen = true;
	}

	function toggleMore() {
		if (!moreBtn) return;
		if (moreOpen) ui.closeMenu(true);
		else openGameMenuAt(game, moreBtn);
	}
</script>

<section class="page" aria-labelledby="game-title">
	<div class="scroller">
		<div class="hero">
			<div class="headline">
				<p class="eyebrow">
					<SourceMark source={game.source} labelled />
					{#if game.running}
						<span class="sep" aria-hidden="true">·</span><span class="running">Running now</span>
					{:else if game.updateState === 'available'}
						<span class="sep" aria-hidden="true">·</span><span class="update">Update required</span>
					{:else if game.updateState === 'updating'}
						<span class="sep" aria-hidden="true">·</span><span class="update">Updating</span>
					{/if}
				</p>
				<h1 id="game-title" title={game.name}>{game.name}</h1>
				<div class="actions">
					<PlayButton {game} />
					{#if game.running}
						<button
							type="button"
							class="more stop"
							disabled={stopping}
							onclick={() => ui.openDialog({ kind: 'stop', game })}
						>
							<Square size={14} fill="currentColor" aria-hidden="true" />{stopping ? 'Closing…' : 'Stop'}
						</button>
					{/if}
					<button
						bind:this={moreBtn}
						type="button"
						class="more"
						aria-haspopup="menu"
						aria-expanded={moreOpen}
						onclick={toggleMore}
					>
						<Ellipsis size={17} aria-hidden="true" />More
					</button>
				</div>
			</div>
		</div>

		<div class="info">
			<section class="details" aria-labelledby="details-h">
				<h2 id="details-h">Details</h2>
				<dl>
					<dt>Time played</dt>
					<dd class:muted={game.playtimeSecs <= 0}>{formatPlaytime(game.playtimeSecs)}</dd>

					<dt>Last played</dt>
					<dd class:muted={game.lastPlayed == null} title={lastPlayedFull}>
						{formatLastPlayed(game.lastPlayed, library.now)}
					</dd>

					<dt>Library</dt>
					<dd>
						<button type="button" class="link" title="Show only {sourceName} games" onclick={showSource}>
							{sourceName}
						</button>
					</dd>

					{#if game.updateState !== 'unknown'}
						<dt>Status</dt>
						<dd>
							{#if game.updateState === 'current'}
								Up to date
							{:else if game.updateState === 'updating'}
								<span class="update">Updating in {sourceName}</span>
							{:else}
								<span class="update" title="{sourceName} updates it before it starts">Update required</span>
							{/if}
						</dd>
					{/if}

					{#if game.source === 'steam' && (game.accountId || accounts.steam.length > 1)}
						<dt>Account</dt>
						<dd>
							<button
								type="button"
								class="link"
								class:warn={wrongAccount}
								title={wrongAccount
									? 'Steam is signed in to a different account. Click to change which account this game uses.'
									: 'Change which Steam account this game uses'}
								onclick={() => ui.openDialog({ kind: 'pickAccount', game })}
							>
								<span class="truncate">
									{account ? accountLabel(account) : game.accountId ? 'Another account (shared or not on this PC)' : 'Not set'}
								</span>
							</button>
						</dd>
					{/if}

					<dt>Install location</dt>
					<dd>
						{#if game.installDir}
							<button
								type="button"
								class="link path"
								title="Open {game.installDir}"
								onclick={() => openFolder(game)}
							>
								<FolderOpen size={14} aria-hidden="true" />
								<span class="truncate">{game.installDir}</span>
							</button>
						{:else}
							<span class="muted">Unknown</span>
						{/if}
					</dd>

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

					<dt>Added</dt>
					<dd>{formatDate(game.addedAt, library.now)}</dd>
				</dl>
			</section>

			<section class="launch" aria-labelledby="launch-h">
				<h2 id="launch-h">How it launches</h2>
				{#if game.launch.kind === 'url'}
					<p>Gleam asks {sourceName} to start the game, so {sourceName} handles updates and sign-in first.</p>
					<code class="selectable" title={game.launch.url}>{game.launch.url}</code>
				{:else}
					<p>
						{#if game.source === 'standalone'}
							Gleam starts the executable directly, from its own folder.
						{:else}
							Gleam starts the game through {sourceName}.
						{/if}
					</p>
					<code class="selectable" title={game.launch.path}
						>{game.launch.path}{game.launch.args.length ? ' ' + game.launch.args.join(' ') : ''}</code
					>
				{/if}
				<p class="uninstall">
					{#if !game.uninstall}
						No uninstaller is known for this game.
					{:else if game.uninstall.kind === 'url'}
						Uninstalling goes through {sourceName}.
					{:else}
						Uninstalling runs the game’s own uninstaller.
					{/if}
				</p>
			</section>
		</div>
	</div>
</section>

<style>
	.page {
		position: relative;
		z-index: 1;
		flex: 1;
		min-width: 0;
		min-height: 0;
		display: flex;
	}
	.scroller {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		overflow-y: auto;
		overflow-x: hidden;
	}
	.hero {
		flex: 1 0 auto;
		min-height: 210px;
		display: flex;
		align-items: flex-end;
		padding: 0 clamp(28px, 4vw, 64px) 26px;
	}
	.headline {
		max-width: min(820px, 100%);
		min-width: 0;
		animation: rise var(--dur-slow) var(--ease-out);
	}
	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(10px);
		}
	}
	.eyebrow {
		display: flex;
		align-items: center;
		gap: 8px;
		margin: 0 0 8px;
		color: var(--text-2);
		font-size: var(--text-sm);
		text-shadow: 0 1px 8px rgb(0 0 0 / 0.6);
	}
	.running {
		color: var(--running);
		font-weight: 600;
	}
	.sep {
		color: var(--text-3);
	}
	.update {
		color: var(--update);
		font-weight: 600;
	}
	.link.warn {
		color: var(--update);
	}
	.more.stop {
		color: var(--danger);
		border-color: color-mix(in srgb, var(--danger) 35%, transparent);
	}
	.more.stop:disabled {
		opacity: 0.6;
	}
	h1 {
		margin: 0;
		font-family: var(--font-display);
		font-size: clamp(34px, 4.4vw, 68px);
		font-weight: 620;
		font-variation-settings: 'SOFT' 60;
		line-height: 1.02;
		letter-spacing: -0.02em;
		color: var(--text-on-art);
		text-shadow:
			0 2px 24px rgb(0 0 0 / 0.55),
			0 1px 2px rgb(0 0 0 / 0.4);
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
		overflow-wrap: anywhere;
		padding-bottom: 0.08em;
	}
	.actions {
		display: flex;
		align-items: center;
		gap: 10px;
		margin-top: 22px;
	}
	.more {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 46px;
		padding: 0 20px;
		border-radius: 11px;
		border: 1px solid rgb(255 255 255 / 0.14);
		background: rgb(10 13 28 / 0.62);
		backdrop-filter: blur(14px);
		color: var(--text-1);
		font-size: 15px;
		font-weight: 550;
		transition: background var(--dur-fast);
	}
	.more:hover,
	.more[aria-expanded='true'] {
		background: rgb(30 34 66 / 0.8);
	}

	.info {
		flex: none;
		display: grid;
		grid-template-columns: minmax(260px, 380px) minmax(0, 1fr);
		gap: 20px clamp(28px, 4vw, 64px);
		padding: 22px clamp(28px, 4vw, 64px) 32px;
		border-top: 1px solid var(--line);
	}
	h2 {
		margin: 0 0 12px;
		color: var(--text-3);
		font-size: var(--text-xs);
		font-weight: 650;
		text-transform: uppercase;
		letter-spacing: 0.1em;
	}
	dl {
		display: grid;
		grid-template-columns: 112px minmax(0, 1fr);
		gap: 9px 14px;
		margin: 0;
	}
	dt {
		color: var(--text-3);
	}
	dd {
		margin: 0;
		min-width: 0;
		color: var(--text-1);
		font-variant-numeric: tabular-nums;
	}
	.muted {
		color: var(--text-3);
	}
	.block {
		display: block;
	}
	.link {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		max-width: 100%;
		padding: 0;
		border: 0;
		background: transparent;
		color: var(--accent-text);
		text-align: left;
		border-radius: 3px;
	}
	.link:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	.link :global(svg) {
		flex: none;
	}
	.launch p {
		margin: 0 0 10px;
		color: var(--text-2);
		max-width: 60ch;
	}
	.launch code {
		display: block;
		max-width: 100%;
		padding: 8px 10px;
		border-radius: var(--r-sm);
		background: rgb(0 0 0 / 0.32);
		border: 1px solid var(--line);
		color: var(--text-2);
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.launch .uninstall {
		margin-top: 12px;
		color: var(--text-3);
		font-size: var(--text-sm);
	}
</style>
