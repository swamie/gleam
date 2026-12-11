<!--
  The bar along the bottom of the Play tab: the account / launcher box on
  the left, PLAY (with Cancel or Stop beside it) in the centre, playtime and
  the game menu on the right.
-->
<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
	import Square from '@lucide/svelte/icons/square';
	import X from '@lucide/svelte/icons/x';
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { accounts } from '$lib/state/accounts.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { openGameMenuAt } from '$lib/actions';
	import { formatPlaytime, lastPlayedPhrase } from '$lib/format';
	import Cover from './Cover.svelte';
	import PlayButton from './PlayButton.svelte';

	let { game }: { game: Game } = $props();

	const sourceName = $derived(SOURCE_NAMES[game.source]);
	const starting = $derived(!game.running && library.starting.has(game.id));
	const stopping = $derived(library.stopping.has(game.id));
	const account = $derived(accounts.find(game.accountId));
	const active = $derived(accounts.active);

	const accountName = $derived(
		account
			? account.displayName || account.login
			: game.accountId
				? 'Other account'
				: active
					? `${active.displayName || active.login}`
					: 'Automatic'
	);
	const accountState = $derived(
		account
			? account.active
				? 'signed in'
				: 'not signed in'
			: game.accountId
				? 'not on this PC'
				: active
					? 'signed in'
					: 'account not set'
	);
	const launcherState = $derived(
		game.running
			? 'Running'
			: starting
				? 'Starting'
				: game.updateState === 'updating'
					? 'Updating'
					: game.updateState === 'available'
						? 'Update required'
						: game.updateState === 'current'
							? 'Up to date'
							: 'Installed'
	);

	let moreBtn = $state<HTMLButtonElement | null>(null);
	const moreOpen = $derived(ui.menu !== null && ui.menu.opener === moreBtn);

	function toggleMore() {
		if (!moreBtn) return;
		if (moreOpen) ui.closeMenu(true);
		else openGameMenuAt(game, moreBtn, 'right');
	}
</script>

<div class="bar">
	<div class="left">
		{#if game.source === 'steam'}
			<button
				type="button"
				class="pick"
				aria-haspopup="dialog"
				aria-label="Steam account: {accountName}, {accountState}. Change"
				title="Choose which Steam account this game uses"
				onclick={() => ui.openDialog({ kind: 'pickAccount', game })}
			>
				<span class="thumb"><Cover {game} variant="thumb" /></span>
				<span class="txt">
					<b class="truncate">{accountName}</b>
					<span class="sub truncate" class:warn={accountState !== 'signed in'}>Steam · {accountState}</span>
				</span>
				<ChevronDown size={14} strokeWidth={2.6} aria-hidden="true" />
			</button>
		{:else}
			<div class="pick static">
				<span class="thumb"><Cover {game} variant="thumb" /></span>
				<span class="txt">
					<b class="truncate">{sourceName}</b>
					<span class="sub truncate" class:warn={game.updateState === 'available'}>{launcherState}</span>
				</span>
			</div>
		{/if}
	</div>

	<div class="center">
		<PlayButton {game} />
		{#if starting}
			<button
				type="button"
				class="btn side"
				title="Stop waiting for {game.name} to start. Anything already opened stays open."
				onclick={() => library.cancelLaunch(game)}
			>
				<X size={14} aria-hidden="true" />Cancel
			</button>
		{:else if game.running}
			<button
				type="button"
				class="btn side stop"
				disabled={stopping}
				onclick={() => ui.openDialog({ kind: 'stop', game })}
			>
				<Square size={12} fill="currentColor" aria-hidden="true" />{stopping ? 'Closing…' : 'Stop'}
			</button>
		{/if}
	</div>

	<div class="right">
		<div class="info">
			<b class="truncate">{game.playtimeSecs > 0 ? `${formatPlaytime(game.playtimeSecs)} played` : 'Not played yet'}</b>
			<span class="sub truncate">{lastPlayedPhrase(game.lastPlayed, library.now)}</span>
		</div>
		<button
			bind:this={moreBtn}
			type="button"
			class="icon-btn more"
			aria-label="More actions for {game.name}"
			title="More actions"
			aria-haspopup="menu"
			aria-expanded={moreOpen}
			onclick={toggleMore}
		>
			<EllipsisVertical size={18} aria-hidden="true" />
		</button>
	</div>
</div>

<style>
	.bar {
		flex: none;
		height: 78px;
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
		align-items: center;
		gap: 16px;
		padding: 0 14px 0 20px;
		background: var(--panel);
		border-top: 1px solid var(--line);
	}
	.left {
		min-width: 0;
		display: flex;
	}
	.pick {
		display: flex;
		align-items: center;
		gap: 12px;
		width: 280px;
		max-width: 100%;
		min-width: 0;
		height: 50px;
		padding: 0 12px 0 10px;
		border: 1px solid var(--line-2);
		border-radius: var(--r-sm);
		background: var(--bg);
		color: var(--text);
		text-align: left;
		transition: border-color var(--dur-fast);
	}
	button.pick:hover {
		border-color: var(--mute);
	}
	.pick :global(svg) {
		flex: none;
		color: var(--mute);
	}
	.thumb {
		position: relative;
		flex: none;
		width: 30px;
		height: 40px;
		border-radius: 2px;
		overflow: hidden;
	}
	.txt,
	.info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	b {
		font-weight: 650;
	}
	.sub {
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.sub.warn {
		color: var(--accent);
	}
	.center {
		position: relative;
		top: -14px;
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.side {
		position: relative;
		top: 14px;
		height: 34px;
	}
	.stop {
		color: var(--danger);
	}
	.right {
		min-width: 0;
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 14px;
		text-align: right;
	}
	.info b {
		font-size: var(--text-lg);
	}
	.more {
		flex: none;
		width: 36px;
		height: 36px;
	}

	/* Narrow page (list view at the minimum window size); the game page is the container. */
	@container (max-width: 760px) {
		.bar {
			gap: 10px;
			padding-left: 14px;
			--play-w: 200px;
		}
		.pick {
			gap: 9px;
			padding: 0 8px;
		}
	}
	@container (max-width: 620px) {
		.bar {
			--play-w: 168px;
		}
		.thumb,
		.info .sub {
			display: none;
		}
		.info b {
			font-size: var(--text-md);
		}
	}
</style>
