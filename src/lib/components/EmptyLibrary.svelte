<!-- First run: nothing in the library yet. -->
<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import FilePlus from '@lucide/svelte/icons/file-plus';
	import FolderSearch from '@lucide/svelte/icons/folder-search';
	import { ui } from '$lib/state/ui.svelte';
	import Logo from './Logo.svelte';
</script>

<section class="empty" aria-labelledby="welcome-h">
	<div class="card">
		<Logo size={40} />
		<h1 id="welcome-h">Your library is empty</h1>
		<p>Import the games your launchers have installed, or add one yourself.</p>
		<div class="actions">
			<button
				type="button"
				class="btn btn-primary big"
				onclick={() => ui.openDialog({ kind: 'add', tab: 'import' })}
			>
				<Download size={15} aria-hidden="true" />Import from launchers
			</button>
			<button type="button" class="btn big" onclick={() => ui.openDialog({ kind: 'add', tab: 'manual' })}>
				<FilePlus size={15} aria-hidden="true" />Add a game
			</button>
			<button type="button" class="btn big" onclick={() => ui.openDialog({ kind: 'add', tab: 'scan' })}>
				<FolderSearch size={15} aria-hidden="true" />Scan folders
			</button>
		</div>
	</div>
</section>

<style>
	.empty {
		flex: 1;
		display: grid;
		place-items: center;
		padding: 32px;
		overflow-y: auto;
	}
	.card {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		max-width: 560px;
	}
	h1 {
		margin: 18px 0 6px;
		font-family: var(--font-serif);
		font-size: 24px;
		font-weight: 400;
		letter-spacing: -0.015em;
	}
	p {
		margin: 0 0 22px;
		color: var(--mute);
	}
	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 8px;
	}
	.big {
		height: 36px;
		padding: 0 16px;
	}
</style>
