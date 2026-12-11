<!--
  The custom title bar. Left: the mark, then report a bug, rate Gleam, polls,
  check for updates and search. Right: the view toggle, the filter-row
  toggle, Add games, the settings menu and window controls.
  Empty areas carry data-tauri-drag-region so the window can be dragged and
  double-click maximises.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import Plus from '@lucide/svelte/icons/plus';
	import Bug from '@lucide/svelte/icons/bug';
	import Heart from '@lucide/svelte/icons/heart';
	import ChartColumn from '@lucide/svelte/icons/chart-column';
	import Download from '@lucide/svelte/icons/download';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import X from '@lucide/svelte/icons/x';
	import Settings from '@lucide/svelte/icons/settings';
	import Clock from '@lucide/svelte/icons/clock';
	import ListFilter from '@lucide/svelte/icons/list-filter';
	import { api, inApp } from '$lib/api';
	import { library } from '$lib/state/library.svelte';
	import { ui, type ViewMode } from '$lib/state/ui.svelte';
	import Logo from './Logo.svelte';
	import SearchBox from './SearchBox.svelte';
	import WindowControls from './WindowControls.svelte';

	let { empty = false }: { empty?: boolean } = $props();

	let gearBtn = $state<HTMLButtonElement | null>(null);
	const gearOpen = $derived(ui.menu !== null && ui.menu.opener === gearBtn);
	const pageOpen = $derived(ui.pageId !== null);
	const activeChips = $derived(library.sources.size + (library.updatesOnly ? 1 : 0));

	let version = $state('');
	onMount(() => {
		api.appVersion().then(
			(v) => (version = v),
			() => {}
		);
	});

	let checking = $state(false);
	let pollsOpen = $state(false);
	let pollsBtn = $state<HTMLButtonElement | null>(null);
	let pollsPanel = $state<HTMLDivElement | null>(null);

	/** Asks GitHub for a newer release: a quiet "up to date" note, or the update dialog. */
	async function checkForUpdates() {
		if (checking) return;
		checking = true;
		try {
			const [version, update] = await Promise.all([api.appVersion(), api.checkUpdate()]);
			if (update) ui.openDialog({ kind: 'update' });
			else ui.toast(`Gleam is up to date (version ${version})`);
		} catch (e) {
			ui.error(e);
		} finally {
			checking = false;
		}
	}

	function closePolls(refocus = false) {
		pollsOpen = false;
		if (refocus) pollsBtn?.focus();
	}

	function onWindowPointerDown(e: PointerEvent) {
		if (!pollsOpen) return;
		const t = e.target as Node;
		if (pollsPanel?.contains(t) || pollsBtn?.contains(t)) return;
		closePolls();
	}

	function onWindowKeyDown(e: KeyboardEvent) {
		if (pollsOpen && e.key === 'Escape') {
			e.preventDefault();
			closePolls(true);
		}
	}

	function openSettingsMenu() {
		if (!gearBtn) return;
		if (gearOpen) return ui.closeMenu(true);
		const r = gearBtn.getBoundingClientRect();
		ui.openMenu({
			x: r.right - 220,
			y: r.bottom + 6,
			label: 'Gleam menu',
			opener: gearBtn,
			items: [
				{ label: 'Settings', icon: Settings, onSelect: () => ui.openDialog({ kind: 'settings' }) },
				{ kind: 'separator' },
				{ label: 'Import Epic playtime', icon: Clock, onSelect: () => ui.openDialog({ kind: 'epicPlaytime' }) }
			]
		});
	}

	const VIEWS: Array<{ id: ViewMode; label: string }> = [
		{ id: 'grid', label: 'Grid view' },
		{ id: 'list', label: 'List view' }
	];
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onWindowKeyDown} />

<header class="bar" data-tauri-drag-region>
	<button
		type="button"
		class="brand"
		aria-label="What’s new in Gleam"
		title={version ? `Gleam v${version}\nWhat’s new` : 'What’s new in Gleam'}
		onclick={() => ui.openDialog({ kind: 'whatsNew' })}
	>
		<Logo size={18} />
	</button>

	<div class="quick">
		<button type="button" class="icon-btn" aria-label="Report a bug" title="Report a bug" onclick={() => ui.openDialog({ kind: 'bugReport' })}>
			<Bug size={16} aria-hidden="true" />
		</button>
		<button type="button" class="icon-btn" aria-label="How do you like Gleam?" title="How do you like Gleam?" onclick={() => ui.openDialog({ kind: 'rateApp' })}>
			<Heart size={16} aria-hidden="true" />
		</button>
		<div class="polls">
			<button
				bind:this={pollsBtn}
				type="button"
				class="icon-btn"
				aria-label="Polls from the developer"
				title="Polls from the developer"
				aria-haspopup="dialog"
				aria-expanded={pollsOpen}
				onclick={() => (pollsOpen = !pollsOpen)}
			>
				<ChartColumn size={16} aria-hidden="true" />
			</button>
			{#if pollsOpen}
				<div bind:this={pollsPanel} class="pop" role="dialog" aria-label="Polls from the developer">
					<div class="pop-head">
						<strong>Polls from the developer</strong>
						<button type="button" class="icon-btn" aria-label="Close" onclick={() => closePolls(true)}>
							<X size={14} aria-hidden="true" />
						</button>
					</div>
					<p>No polls right now.</p>
				</div>
			{/if}
		</div>
		<button
			type="button"
			class="icon-btn"
			aria-label="Check for updates"
			title="Check for updates"
			aria-busy={checking}
			disabled={checking}
			onclick={checkForUpdates}
		>
			{#if checking}
				<LoaderCircle size={16} class="spin" aria-hidden="true" />
			{:else}
				<Download size={16} aria-hidden="true" />
			{/if}
		</button>
		<SearchBox disabled={empty} />
	</div>

	<div class="drag" data-tauri-drag-region></div>

	<div class="tools">
		{#if !empty && !pageOpen}
			<div class="seg" role="group" aria-label="Layout">
				{#each VIEWS as v (v.id)}
					<button
						type="button"
						aria-pressed={ui.view === v.id}
						aria-label={v.label}
						title={v.label}
						onclick={() => ui.setView(v.id)}
					>
						{#if v.id === 'grid'}
							<svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"
								><rect x="3" y="3" width="8" height="8" rx="1.5" /><rect x="13" y="3" width="8" height="8" rx="1.5" /><rect
									x="3"
									y="13"
									width="8"
									height="8"
									rx="1.5"
								/><rect x="13" y="13" width="8" height="8" rx="1.5" /></svg
							>
						{:else}
							<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"
								><path d="M4 6h16M4 12h16M4 18h16" /></svg
							>
						{/if}
					</button>
				{/each}
			</div>
			<button
				type="button"
				class="icon-btn filter"
				aria-pressed={ui.filtersShown}
				aria-controls="filter-row"
				aria-label={activeChips ? `Filters, ${activeChips} active` : 'Filters'}
				title={ui.filtersShown ? 'Hide filters' : 'Show filters'}
				onclick={() => ui.setFiltersShown(!ui.filtersShown)}
			>
				<ListFilter size={16} aria-hidden="true" />
				{#if activeChips}<span class="badge" aria-hidden="true">{activeChips}</span>{/if}
			</button>
		{/if}
		<button type="button" class="btn add" onclick={() => ui.openDialog({ kind: 'add', tab: 'import' })}>
			<Plus size={14} strokeWidth={2.6} aria-hidden="true" />Add games
		</button>
		<button
			bind:this={gearBtn}
			type="button"
			class="icon-btn"
			aria-label="Settings and updates"
			title="Settings and updates"
			aria-haspopup="menu"
			aria-expanded={gearOpen}
			onclick={openSettingsMenu}
		>
			<Settings size={16} aria-hidden="true" />
		</button>
	</div>

	{#if inApp}
		<WindowControls />
	{:else}
		<span class="end" data-tauri-drag-region></span>
	{/if}
</header>

<style>
	.bar {
		position: relative;
		z-index: 5;
		display: flex;
		align-items: center;
		gap: 14px;
		height: var(--titlebar-h);
		flex: none;
		padding-left: 14px;
		background: var(--panel);
		border-bottom: 1px solid var(--line);
	}
	.brand {
		display: grid;
		place-items: center;
		width: 28px;
		height: 28px;
		margin-right: 2px;
		padding: 0;
		flex: none;
		border: 0;
		border-radius: var(--r-md);
		background: transparent;
		transition: background var(--dur-fast);
	}
	.brand:hover {
		background: var(--raise);
	}
	.quick {
		display: flex;
		align-items: center;
		gap: 4px;
		flex: none;
	}
	.polls {
		position: relative;
		display: flex;
	}
	.pop {
		position: absolute;
		z-index: 20;
		top: calc(100% + 8px);
		left: 0;
		width: 290px;
		padding: 10px 12px 12px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-2);
		background: var(--raise);
		box-shadow: 0 12px 30px rgb(0 0 0 / 0.45);
	}
	.pop-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}
	.pop p {
		margin: 6px 0 0;
		color: var(--mute);
	}
	.drag {
		flex: 1;
		align-self: stretch;
		min-width: 12px;
	}
	.tools {
		display: flex;
		align-items: center;
		gap: 8px;
		flex: none;
	}
	.seg {
		display: inline-flex;
		border: 1px solid var(--line-2);
		border-radius: var(--r-md);
		overflow: hidden;
	}
	.seg button {
		display: grid;
		place-items: center;
		width: 32px;
		height: 26px;
		border: 0;
		background: transparent;
		color: var(--dim);
		transition:
			background var(--dur-fast),
			color var(--dur-fast);
	}
	.seg button + button {
		border-left: 1px solid var(--line-2);
	}
	.seg button:hover {
		color: var(--text);
		background: var(--raise);
	}
	.seg button[aria-pressed='true'] {
		background: var(--accent);
		color: var(--accent-ink);
	}
	.seg button:focus-visible {
		outline-offset: -2px;
	}
	.filter {
		position: relative;
	}
	.badge {
		position: absolute;
		top: 1px;
		right: 0;
		min-width: 14px;
		height: 14px;
		padding: 0 3px;
		border-radius: 3px;
		background: var(--accent);
		color: var(--accent-ink);
		font-size: 10px;
		font-weight: 800;
		line-height: 14px;
		text-align: center;
	}
	.add {
		height: 28px;
	}
	.end {
		width: 8px;
		align-self: stretch;
	}
</style>
