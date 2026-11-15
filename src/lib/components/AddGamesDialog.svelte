<!-- Add games: import from launchers, add one executable, or scan folders. -->
<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import FilePlus from '@lucide/svelte/icons/file-plus';
	import FolderSearch from '@lucide/svelte/icons/folder-search';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import type { AddTab } from '$lib/state/ui.svelte';
	import Modal from './Modal.svelte';
	import ImportSection from './add/ImportSection.svelte';
	import ManualSection from './add/ManualSection.svelte';
	import ScanSection from './add/ScanSection.svelte';

	let { initialTab, onclose }: { initialTab: AddTab; onclose: () => void } = $props();

	let tab = $state<AddTab>((() => initialTab)());
	const uid = $props.id();

	const TABS: { id: AddTab; label: string; icon: typeof Download }[] = [
		{ id: 'import', label: 'Import from launchers', icon: Download },
		{ id: 'manual', label: 'Add a game manually', icon: FilePlus },
		{ id: 'scan', label: 'Scan folders', icon: FolderSearch }
	];

	function onTabKey(e: KeyboardEvent) {
		const i = TABS.findIndex((t) => t.id === tab);
		let next = i;
		if (e.key === 'ArrowRight') next = (i + 1) % TABS.length;
		else if (e.key === 'ArrowLeft') next = (i - 1 + TABS.length) % TABS.length;
		else if (e.key === 'Home') next = 0;
		else if (e.key === 'End') next = TABS.length - 1;
		else return;
		e.preventDefault();
		tab = TABS[next].id;
		document.getElementById(`${uid}-tab-${tab}`)?.focus();
	}
</script>

<Modal title="Add games" width={660} {onclose}>
	<p class="promise">
		<ShieldCheck size={16} aria-hidden="true" />
		<span>Gleam only reads and launches your games. It never moves, edits or deletes their files.</span>
	</p>

	<div class="tabs" role="tablist" aria-label="Ways to add games" tabindex="-1" onkeydown={onTabKey}>
		{#each TABS as t (t.id)}
			{@const Icon = t.icon}
			<button
				type="button"
				role="tab"
				id="{uid}-tab-{t.id}"
				aria-selected={tab === t.id}
				aria-controls="{uid}-panel"
				tabindex={tab === t.id ? 0 : -1}
				data-autofocus={tab === t.id ? '' : undefined}
				onclick={() => (tab = t.id)}
			>
				<Icon size={15} aria-hidden="true" />{t.label}
			</button>
		{/each}
	</div>

	<div class="panel" role="tabpanel" id="{uid}-panel" aria-labelledby="{uid}-tab-{tab}">
		{#if tab === 'import'}
			<ImportSection {onclose} />
		{:else if tab === 'manual'}
			<ManualSection {onclose} />
		{:else}
			<ScanSection {onclose} />
		{/if}
	</div>
</Modal>

<style>
	.promise {
		display: flex;
		align-items: center;
		gap: 9px;
		margin: 0 0 14px;
		padding: 9px 12px;
		border-radius: var(--r-md);
		background: rgb(127 220 176 / 0.08);
		color: #bfeedd;
		font-size: var(--text-sm);
	}
	.promise :global(svg) {
		flex: none;
		color: var(--ok);
	}
	.tabs {
		display: flex;
		gap: 4px;
		padding: 4px;
		border-radius: 11px;
		background: rgb(0 0 0 / 0.25);
		border: 1px solid var(--line);
	}
	[role='tab'] {
		flex: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		height: 34px;
		padding: 0 10px;
		border: 0;
		border-radius: 8px;
		background: transparent;
		color: var(--text-2);
		font-size: var(--text-md);
		font-weight: 500;
		white-space: nowrap;
	}
	[role='tab']:hover {
		color: var(--text-1);
		background: rgb(255 255 255 / 0.05);
	}
	[role='tab'][aria-selected='true'] {
		background: var(--bg-4);
		color: var(--text-1);
		box-shadow: inset 0 0 0 1px var(--line-strong);
	}
	.panel {
		padding-top: 16px;
		min-height: 260px;
	}
</style>
