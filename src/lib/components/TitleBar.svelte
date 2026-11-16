<!--
  The custom title bar: logo, search, "…" menu, filter toggle, then a drag
  region and window controls. Empty areas carry data-tauri-drag-region so the
  window can be dragged and double-click maximises.
-->
<script lang="ts">
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import ListFilter from '@lucide/svelte/icons/list-filter';
	import Download from '@lucide/svelte/icons/download';
	import FilePlus from '@lucide/svelte/icons/file-plus';
	import FolderSearch from '@lucide/svelte/icons/folder-search';
	import Settings from '@lucide/svelte/icons/settings';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Clock from '@lucide/svelte/icons/clock';
	import { inApp } from '$lib/api';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import SearchBox from './SearchBox.svelte';
	import WindowControls from './WindowControls.svelte';

	let { searchRequest, empty = false }: { searchRequest: number; empty?: boolean } = $props();

	let moreBtn = $state<HTMLButtonElement | null>(null);
	const moreOpen = $derived(ui.menu?.opener === moreBtn && moreBtn !== null);
	const activeSources = $derived(library.sources.size);

	function openMore() {
		if (!moreBtn) return;
		if (moreOpen) return ui.closeMenu(true);
		const r = moreBtn.getBoundingClientRect();
		ui.openMenu({
			x: r.left,
			y: r.bottom + 6,
			label: 'Gleam menu',
			opener: moreBtn,
			items: [
				{ label: 'Import from launchers', icon: Download, onSelect: () => ui.openDialog({ kind: 'add', tab: 'import' }) },
				{ label: 'Add a game manually', icon: FilePlus, onSelect: () => ui.openDialog({ kind: 'add', tab: 'manual' }) },
				{ label: 'Scan folders', icon: FolderSearch, onSelect: () => ui.openDialog({ kind: 'add', tab: 'scan' }) },
				{ label: 'Import Epic playtime', icon: Clock, onSelect: () => ui.openDialog({ kind: 'epicPlaytime' }) },
				{ kind: 'separator' },
				{ label: 'Settings', icon: Settings, onSelect: () => ui.openDialog({ kind: 'settings' }) },
				{ label: 'Check for updates', icon: RefreshCw, onSelect: () => ui.openDialog({ kind: 'update' }) }
			]
		});
	}
</script>

<header class="bar" data-tauri-drag-region>
	<div class="brand" data-tauri-drag-region>
		<img src="/gleam.svg" alt="" width="22" height="22" draggable="false" data-tauri-drag-region />
		<span class="word" data-tauri-drag-region>Gleam</span>
	</div>

	<div class="tools">
		{#if !empty}<SearchBox focusRequest={searchRequest} />{/if}
		<button
			bind:this={moreBtn}
			type="button"
			class="icon-btn"
			aria-label="Add games and settings"
			title="Add games and settings"
			aria-haspopup="menu"
			aria-expanded={moreOpen}
			onclick={openMore}
		>
			<Ellipsis size={18} aria-hidden="true" />
		</button>
		{#if !empty}<button
			type="button"
			class="icon-btn filter"
			aria-label={activeSources ? `Filters, ${activeSources} active` : 'Filters'}
			title="Filter and sort"
			aria-expanded={ui.filterOpen}
			aria-controls="filter-bar"
			class:active={activeSources > 0}
			onclick={() => (ui.filterOpen = !ui.filterOpen)}
		>
			<ListFilter size={17} aria-hidden="true" />
			{#if activeSources}<span class="badge" aria-hidden="true">{activeSources}</span>{/if}
		</button>{/if}
	</div>

	<div class="drag" data-tauri-drag-region></div>

	{#if inApp}
		<WindowControls />
	{/if}
</header>

<style>
	.bar {
		position: relative;
		z-index: 5;
		display: flex;
		align-items: center;
		height: var(--titlebar-h);
		flex: none;
		padding-left: 14px;
		background: linear-gradient(to bottom, rgb(8 11 24 / 0.7), rgb(8 11 24 / 0.35));
		border-bottom: 1px solid var(--line);
	}
	.brand {
		display: flex;
		align-items: center;
		gap: 9px;
		height: 100%;
		width: calc(var(--sidebar-w) - 14px - 96px);
		min-width: 0;
		flex: none;
	}
	.brand img {
		flex: none;
		filter: drop-shadow(0 0 10px rgb(255 160 100 / 0.25));
	}
	.word {
		font-family: var(--font-display);
		font-size: 17px;
		font-weight: 600;
		letter-spacing: 0.005em;
		color: var(--text-1);
	}
	.tools {
		display: flex;
		align-items: center;
		gap: 4px;
	}
	.filter {
		position: relative;
	}
	.filter.active {
		color: var(--accent);
	}
	.badge {
		position: absolute;
		top: 2px;
		right: 1px;
		min-width: 15px;
		height: 15px;
		padding: 0 4px;
		border-radius: var(--r-pill);
		background: var(--gleam);
		color: var(--accent-ink);
		font-size: 10px;
		font-weight: 700;
		line-height: 15px;
		text-align: center;
	}
	.drag {
		flex: 1;
		align-self: stretch;
	}
</style>
