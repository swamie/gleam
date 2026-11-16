<script lang="ts">
	import { onMount } from 'svelte';
	import { api, inApp } from '$lib/api';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import Backdrop from '$lib/components/Backdrop.svelte';
	import TitleBar from '$lib/components/TitleBar.svelte';
	import FilterBar from '$lib/components/FilterBar.svelte';
	import Sidebar from '$lib/components/Sidebar.svelte';
	import GamePage from '$lib/components/GamePage.svelte';
	import EmptyLibrary from '$lib/components/EmptyLibrary.svelte';
	import NoResults from '$lib/components/NoResults.svelte';
	import Menu from '$lib/components/Menu.svelte';
	import Dialogs from '$lib/components/Dialogs.svelte';
	import Toasts from '$lib/components/Toasts.svelte';

	let searchRequest = $state(0);

	onMount(() => {
		const dispose = library.init();
		// Quietly look for a newer release once per start (the real app only).
		if (inApp) {
			api.checkUpdate().then(
				(update) => {
					if (update) {
						ui.toast(`Gleam ${update.version} is available. Open the … menu and choose Check for updates.`, 'info', 10_000);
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

	function onkeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'f') {
			e.preventDefault();
			if (ui.dialog || empty) return;
			ui.menu = null;
			searchRequest++;
		}
	}

	// No browser context menu (Reload, Inspect…) except in text fields.
	function oncontextmenu(e: MouseEvent) {
		const t = e.target as HTMLElement | null;
		if (t?.closest('input, textarea, .selectable')) return;
		e.preventDefault();
	}
</script>

<svelte:window {onkeydown} {oncontextmenu} />

<div class="app">
	<Backdrop game={empty ? null : selected} />

	<TitleBar {searchRequest} {empty} />
	{#if ui.filterOpen && !empty}
		<FilterBar />
	{/if}

	<div class="body">
		{#if !library.loaded}
			<p class="loading" role="status">Loading your library…</p>
		{:else if empty}
			<EmptyLibrary />
		{:else}
			<Sidebar />
			<main class="main">
				{#if selected}
					{#key selected.id}
						<GamePage game={selected} />
					{/key}
				{:else if library.filtering}
					<NoResults />
				{/if}
			</main>
		{/if}
	</div>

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
	}
	.body {
		position: relative;
		flex: 1;
		min-height: 0;
		display: flex;
	}
	.main {
		position: relative;
		flex: 1;
		min-width: 0;
		display: flex;
	}
	.loading {
		position: relative;
		z-index: 1;
		margin: auto;
		color: var(--text-3);
	}
</style>
