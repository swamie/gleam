<!--
  A game's page: name and tabs on top; the Play tab fills the rest with the
  splash art and puts the play bar along the bottom. Used full-window from
  the grid (with a back link) and as the right-hand pane in list view.
-->
<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { accounts, accountLabel } from '$lib/state/accounts.svelte';
	import { ui, type PageTab } from '$lib/state/ui.svelte';
	import { artMenu } from '$lib/actions';
	import Splash from './Splash.svelte';
	import PlayBar from './PlayBar.svelte';
	import GameDetails from './GameDetails.svelte';
	import GameArtwork from './GameArtwork.svelte';
	import GameManage from './GameManage.svelte';

	let { game, onback }: { game: Game; onback?: () => void } = $props();

	const uid = $props.id();
	const sourceName = $derived(SOURCE_NAMES[game.source]);

	const TABS: Array<{ id: PageTab; label: string }> = [
		{ id: 'play', label: 'Play' },
		{ id: 'details', label: 'Details' },
		{ id: 'artwork', label: 'Artwork' },
		{ id: 'manage', label: 'Manage' }
	];
	const tab = $derived(ui.pageTab);

	function onTabKey(e: KeyboardEvent) {
		const i = TABS.findIndex((t) => t.id === tab);
		let next = i;
		if (e.key === 'ArrowRight') next = (i + 1) % TABS.length;
		else if (e.key === 'ArrowLeft') next = (i - 1 + TABS.length) % TABS.length;
		else if (e.key === 'Home') next = 0;
		else if (e.key === 'End') next = TABS.length - 1;
		else return;
		e.preventDefault();
		ui.pageTab = TABS[next].id;
		document.getElementById(`${uid}-tab-${TABS[next].id}`)?.focus();
	}

	/** Right-click on the splash art: change the art or the logo, as in Steam. */
	function onArtMenu(e: MouseEvent) {
		e.preventDefault();
		ui.openMenu({
			x: e.clientX,
			y: e.clientY,
			label: `Artwork for ${game.name}`,
			items: artMenu(game),
			opener: e.currentTarget as HTMLElement
		});
	}

	/** At most one notice: wrong account, then update, then Riot. */
	const notice = $derived.by((): { title: string; text: string } | null => {
		const account = accounts.find(game.accountId);
		const active = accounts.active;
		if (game.source === 'steam' && account && active && active.id !== account.id) {
			return {
				title: 'Different Steam account',
				text: `Steam is signed in as ${accountLabel(active)}, but ${game.name} is on ${accountLabel(account)}.`
			};
		}
		if (game.updateState === 'available') {
			return { title: 'Update required', text: `Update ${game.name} before you play.` };
		}
		if (game.updateState === 'updating') {
			return { title: 'Updating', text: `${sourceName} is updating ${game.name}. Play appears here when it’s done.` };
		}
		if (game.source === 'riot') {
			return { title: 'Starts in the Riot Client', text: 'The Riot Client opens on this game: press Play there.' };
		}
		return null;
	});
</script>

<section class="page" aria-labelledby="{uid}-name">
	<header class="head">
		<div class="top">
			{#if onback}
				<button type="button" class="back" onclick={onback} title="Back to the library (Esc)">
					<ChevronLeft size={15} strokeWidth={2.4} aria-hidden="true" />Library
				</button>
			{/if}
			<h1 id="{uid}-name" class="name truncate" title={game.name}>{game.name}</h1>
			<span class="src">{sourceName}</span>
			{#if game.running}<span class="running">Running</span>{/if}
		</div>
		<div class="tabs" role="tablist" aria-label="Game page" tabindex="-1" onkeydown={onTabKey}>
			{#each TABS as t (t.id)}
				<button
					type="button"
					role="tab"
					id="{uid}-tab-{t.id}"
					aria-selected={tab === t.id}
					aria-controls="{uid}-panel"
					tabindex={tab === t.id ? 0 : -1}
					onclick={() => (ui.pageTab = t.id)}
				>
					{t.label}
				</button>
			{/each}
		</div>
	</header>

	<div class="panel" class:play={tab === 'play'} role="tabpanel" id="{uid}-panel" aria-labelledby="{uid}-tab-{tab}">
		{#if tab === 'play'}
			<div class="art" role="presentation" oncontextmenu={onArtMenu}>
				<Splash {game} />
				{#if notice}
					<aside class="note" aria-label="Notice">
						<b>{notice.title}</b>
						<span>{notice.text}</span>
					</aside>
				{/if}
			</div>
			<PlayBar {game} />
		{:else}
			<div class="scroll">
				{#if tab === 'details'}
					<GameDetails {game} />
				{:else if tab === 'artwork'}
					<GameArtwork {game} />
				{:else}
					<GameManage {game} />
				{/if}
			</div>
		{/if}
	</div>
</section>

<style>
	.page {
		flex: 1;
		min-width: 0;
		min-height: 0;
		display: flex;
		flex-direction: column;
		background: var(--bg);
		container-type: inline-size;
	}
	.head {
		flex: none;
		padding: 12px 22px 0;
		background: var(--panel);
		border-bottom: 1px solid var(--line);
	}
	.top {
		display: flex;
		align-items: center;
		gap: 12px;
		min-width: 0;
		height: 22px;
	}
	.back {
		flex: none;
		display: inline-flex;
		align-items: center;
		gap: 4px;
		margin-left: -6px;
		padding: 2px 8px 2px 4px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--mute);
		font-weight: 600;
	}
	.back:hover {
		background: var(--raise);
		color: var(--text);
	}
	.name {
		margin: 0;
		font-size: 12px;
		font-weight: 800;
		letter-spacing: 0.09em;
		text-transform: uppercase;
	}
	.src {
		flex: none;
		color: var(--dim);
		font-weight: 600;
	}
	.running {
		flex: none;
		color: var(--ok);
		font-weight: 600;
	}
	.tabs {
		display: flex;
		gap: 26px;
		margin-top: 8px;
	}
	[role='tab'] {
		padding: 6px 0 10px;
		border: 0;
		border-bottom: 3px solid transparent;
		background: transparent;
		color: var(--mute);
		font-size: var(--text-lg);
		font-weight: 600;
		transition: color var(--dur-fast);
	}
	[role='tab']:hover {
		color: var(--text);
	}
	[role='tab'][aria-selected='true'] {
		color: var(--text);
		border-bottom-color: var(--accent);
	}
	[role='tab']:focus-visible {
		outline-offset: 0;
	}
	.panel {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column;
	}
	.panel:focus-visible {
		outline-offset: -2px;
	}
	.art {
		position: relative;
		flex: 1;
		min-height: 0;
		background: var(--art-bg);
		overflow: hidden;
	}
	.art::after {
		content: '';
		position: absolute;
		inset: auto 0 0 0;
		height: 90px;
		background: linear-gradient(to top, rgb(11 10 21 / 0.75), transparent);
		pointer-events: none;
	}
	.note {
		position: absolute;
		z-index: 2;
		right: 0;
		top: 18px;
		max-width: min(330px, 70%);
		padding: 14px 18px;
		background: var(--overlay);
		border-left: 3px solid var(--accent);
	}
	.note b {
		display: block;
		margin-bottom: 2px;
		font-size: var(--text-lg);
		font-weight: 650;
	}
	.note span {
		color: var(--mute);
	}
	.scroll {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
	}
</style>
