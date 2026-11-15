<!-- The folders Gleam scans for standalone games (settings.scanFolders). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Folder from '@lucide/svelte/icons/folder';
	import FolderPlus from '@lucide/svelte/icons/folder-plus';
	import X from '@lucide/svelte/icons/x';
	import { settings } from '$lib/state/settings.svelte';

	let { label = 'Folders to scan' }: { label?: string } = $props();
	const uid = $props.id();
	let adding = $state(false);

	onMount(() => {
		if (!settings.value) void settings.load();
	});

	async function add() {
		adding = true;
		try {
			await settings.addFolder();
		} finally {
			adding = false;
		}
	}
</script>

<div class="folders">
	<div class="head">
		<h3 id="{uid}-label">{label}</h3>
		<button type="button" class="btn btn-ghost small" onclick={add} disabled={adding || !settings.value}>
			<FolderPlus size={15} aria-hidden="true" />Add folder…
		</button>
	</div>
	{#if !settings.value}
		<p class="empty">Loading…</p>
	{:else if settings.value.scanFolders.length === 0}
		<p class="empty">No folders yet. Add the folders where you keep games that aren’t from a launcher, on any drive.</p>
	{:else}
		<ul aria-labelledby="{uid}-label">
			{#each settings.value.scanFolders as folder (folder)}
				<li>
					<Folder size={15} aria-hidden="true" />
					<span class="path truncate selectable" title={folder}>{folder}</span>
					<button
						type="button"
						class="icon-btn remove"
						aria-label="Remove {folder}"
						title="Remove from the list"
						disabled={settings.saving}
						onclick={() => settings.removeFolder(folder)}
					>
						<X size={14} aria-hidden="true" />
					</button>
				</li>
			{/each}
		</ul>
	{/if}
</div>

<style>
	.head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--sp-2);
		margin-bottom: 6px;
	}
	h3 {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-2);
		text-transform: uppercase;
		letter-spacing: 0.07em;
	}
	.small {
		height: 30px;
		padding: 0 10px;
		font-size: var(--text-sm);
		color: var(--accent-text);
	}
	ul {
		list-style: none;
		margin: 0;
		padding: 0;
		border: 1px solid var(--line);
		border-radius: var(--r-md);
		background: rgb(0 0 0 / 0.18);
	}
	li {
		display: flex;
		align-items: center;
		gap: 10px;
		height: 38px;
		padding: 0 6px 0 12px;
		color: var(--text-2);
	}
	li + li {
		border-top: 1px solid var(--line);
	}
	.path {
		flex: 1;
		color: var(--text-1);
		font-size: var(--text-md);
	}
	.remove {
		width: 28px;
		height: 28px;
	}
	.empty {
		margin: 0;
		padding: 12px;
		border: 1px dashed var(--line-strong);
		border-radius: var(--r-md);
		color: var(--text-3);
		font-size: var(--text-sm);
	}
</style>
