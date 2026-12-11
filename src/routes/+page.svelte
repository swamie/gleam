<script lang="ts">
	import { onMount } from 'svelte';
	import { api, inApp } from '$lib/api';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import TitleBar from '$lib/components/TitleBar.svelte';
	import FilterBar from '$lib/components/FilterBar.svelte';
	import LibraryGrid from '$lib/components/LibraryGrid.svelte';
	import Sidebar from '$lib/components/Sidebar.svelte';
	import GamePage from '$lib/components/GamePage.svelte';
	import EmptyLibrary from '$lib/components/EmptyLibrary.svelte';
	import NoResults from '$lib/components/NoResults.svelte';
	import Menu from '$lib/components/Menu.svelte';
	import Dialogs from '$lib/components/Dialogs.svelte';
	import Toasts from '$lib/components/Toasts.svelte';

	onMount(() => {
		const dispose = library.init();
		// Quietly look for a newer release once per start (the real app only).
		if (inApp) {
			api.checkUpdate().then(
				(update) => {
					if (update) {
						ui.toast(`Gleam ${update.version} is available. Use the update button at the top left.`, 'info', 10_000);
					}
				},
				() => {}
			);
		}
		return dispose;
	});

	// Keep a valid selection as the list is filtered or changes.
	$effect(() => {
		void library.visible;
		library.reconcileSelection();
	});

	const empty = $derived(library.loaded && library.games.length === 0);
	const selected = $derived(library.selected);
	/** The game whose full-window page is open (grid view). */
	const pageGame = $derived(
		ui.view === 'grid' && ui.pageId ? (library.games.find((g) => g.id === ui.pageId) ?? null) : null
	);

	// A page whose game was removed closes.
	$effect(() => {
		if (ui.pageId && library.loaded && !library.games.some((g) => g.id === ui.pageId)) ui.pageId = null;
	});

	function busy(): boolean {
		return ui.dialog !== null || ui.menu !== null;
	}

	function onkeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && !e.altKey && (e.key.toLowerCase() === 'k' || e.key.toLowerCase() === 'f')) {
			e.preventDefault();
			if (ui.dialog || empty) return;
			ui.menu = null;
			ui.searchFocus++;
			return;
		}
		if (!pageGame || busy() || e.defaultPrevented) return;
		const t = e.target as HTMLElement | null;
		const inField = !!t?.closest('input, textarea, select');
		if ((e.key === 'Escape' && !inField) || (e.key === 'ArrowLeft' && e.altKey) || e.key === 'BrowserBack') {
			e.preventDefault();
			ui.closePage();
		}
	}

	// The mouse's back button leaves the game page.
	function onmouseup(e: MouseEvent) {
		if (e.button === 3 && pageGame && !busy()) {
			e.preventDefault();
			ui.closePage();
		}
	}

	// No browser context menu (Reload, Inspect…) except in text fields.
	function oncontextmenu(e: MouseEvent) {
		const t = e.target as HTMLElement | null;
		if (t?.closest('input, textarea, .selectable')) return;
		e.preventDefault();
	}
</script>

<svelte:window {onkeydown} {onmouseup} {oncontextmenu} />

<div class="app">
	<TitleBar {empty} />

	{#if library.loaded && !empty}
		<div class="filters" inert={pageGame !== null}>
			<FilterBar collapsed={!ui.filtersShown} />
		</div>
	{/if}

	<div class="body">
		{#if !library.loaded}
			<p class="loading" role="status">Loading your library…</p>
		{:else if empty}
			<EmptyLibrary />
		{:else if ui.view === 'grid'}
			{#if library.visible.length}
				<LibraryGrid inert={pageGame !== null} />
			{:else}
				<NoResults />
			{/if}
		{:else}
			<Sidebar />
			<main class="main">
				{#if selected}
					{#key selected.id}
						<GamePage game={selected} />
					{/key}
				{:else}
					<NoResults />
				{/if}
			</main>
		{/if}
	</div>

	{#if pageGame}
		<main class="page-layer">
			{#key pageGame.id}
				<GamePage game={pageGame} onback={() => ui.closePage()} />
			{/key}
		</main>
	{/if}

	<Menu />
	<Dialogs />
	<Toasts />
</div>

<style>
	.app {
		position: relative;
		display: flex;
		flex-direction: column;
		height: 100vh;
		width: 100vw;
		min-width: 940px;
		min-height: 560px;
		overflow: hidden;
		background: var(--bg);
	}
	.filters {
		flex: none;
		display: flex;
		flex-direction: column;
	}
	.body {
		position: relative;
		flex: 1;
		min-height: 0;
		display: flex;
	}
	.main {
		flex: 1;
		min-width: 0;
		display: flex;
	}
	.page-layer {
		position: absolute;
		z-index: 6;
		inset: var(--titlebar-h) 0 0 0;
		display: flex;
	}
	.loading {
		margin: auto;
		color: var(--dim);
	}
</style>
