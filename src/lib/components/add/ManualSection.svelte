<script lang="ts">
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import FilePlus from '@lucide/svelte/icons/file-plus';
	import { api } from '$lib/api';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';

	let { onclose }: { onclose: () => void } = $props();
	let busy = $state(false);

	async function choose() {
		busy = true;
		try {
			const path = await api.pickExecutable();
			if (!path) return;
			const game = await api.addStandalone(path);
			await library.refresh();
			library.clearFilters();
			library.select(game.id);
			ui.toast(`Added ${game.name}`);
			onclose();
		} catch (e) {
			ui.error(e);
		} finally {
			busy = false;
		}
	}
</script>

<div class="manual">
	<p>
		Pick the program that starts the game, usually an <code>.exe</code> in the game’s folder. A shortcut
		(<code>.lnk</code>) or a <code>.bat</code> file works too.
	</p>
	<p class="muted">
		Gleam names the game after its folder; you can rename it afterwards. It shows up under Standalone.
	</p>
	<button type="button" class="btn btn-primary big" onclick={choose} disabled={busy} aria-busy={busy}>
		{#if busy}
			<LoaderCircle size={16} class="spin" aria-hidden="true" />Waiting for a file…
		{:else}
			<FilePlus size={16} aria-hidden="true" />Choose an executable…
		{/if}
	</button>
</div>

<style>
	.manual {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 4px;
		color: var(--text-2);
	}
	p {
		margin: 0 0 8px;
		max-width: 52ch;
	}
	.muted {
		color: var(--text-3);
		font-size: var(--text-sm);
	}
	code {
		font-family: var(--font-mono);
		font-size: 0.92em;
		padding: 1px 5px;
		border-radius: 4px;
		background: rgb(255 255 255 / 0.07);
		color: var(--text-1);
	}
	.big {
		margin-top: 12px;
		height: 40px;
		padding: 0 18px;
	}
</style>
