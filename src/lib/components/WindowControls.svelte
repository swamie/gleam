<!-- Minimise / maximise-restore / close for the frameless window. Only rendered inside the app. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import Minus from '@lucide/svelte/icons/minus';
	import Square from '@lucide/svelte/icons/square';
	import Copy from '@lucide/svelte/icons/copy';
	import X from '@lucide/svelte/icons/x';
	import { ui } from '$lib/state/ui.svelte';

	const win = getCurrentWindow();
	let maximized = $state(false);

	async function sync() {
		try {
			maximized = await win.isMaximized();
		} catch {
			/* not permitted: keep the last known state */
		}
	}

	onMount(() => {
		void sync();
		let unlisten: (() => void) | undefined;
		let disposed = false;
		win
			.onResized(() => void sync())
			.then((u) => (disposed ? u() : (unlisten = u)))
			.catch(() => {});
		return () => {
			disposed = true;
			unlisten?.();
		};
	});

	function run(op: () => Promise<void>) {
		op().catch((e) => ui.error(e));
	}
</script>

<div class="controls">
	<button type="button" aria-label="Minimise" title="Minimise" onclick={() => run(() => win.minimize())}>
		<Minus size={16} aria-hidden="true" />
	</button>
	<button
		type="button"
		aria-label={maximized ? 'Restore' : 'Maximise'}
		title={maximized ? 'Restore' : 'Maximise'}
		onclick={() => run(() => win.toggleMaximize())}
	>
		{#if maximized}
			<Copy size={13} aria-hidden="true" />
		{:else}
			<Square size={13} aria-hidden="true" />
		{/if}
	</button>
	<button type="button" class="close" aria-label="Close" title="Close" onclick={() => run(() => win.close())}>
		<X size={17} aria-hidden="true" />
	</button>
</div>

<style>
	.controls {
		display: flex;
		align-self: stretch;
	}
	button {
		display: grid;
		place-items: center;
		width: 46px;
		height: 100%;
		border: 0;
		background: transparent;
		color: var(--mute);
		transition: background var(--dur-fast);
	}
	button:hover {
		background: var(--raise);
		color: var(--text);
	}
	.close:hover {
		background: #c42b3c;
		color: #fff;
	}
	button:focus-visible {
		outline: 2px solid var(--focus);
		outline-offset: -2px;
	}
</style>
