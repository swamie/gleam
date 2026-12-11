<!-- Add games: import from launchers, add one executable, or scan folders. -->
<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import FilePlus from '@lucide/svelte/icons/file-plus';
	import FolderSearch from '@lucide/svelte/icons/folder-search';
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
		{ id: 'manual', label: 'Add a game', icon: FilePlus },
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
	.tabs {
		display: flex;
		gap: 22px;
		border-bottom: 1px solid var(--line);
	}
	[role='tab'] {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		padding: 6px 0 9px;
		border: 0;
		border-bottom: 3px solid transparent;
		margin-bottom: -1px;
		background: transparent;
		color: var(--mute);
		font-weight: 600;
		white-space: nowrap;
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
		padding-top: 16px;
		min-height: 260px;
	}
</style>
