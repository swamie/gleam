<!--
  Toast stack. It is a manual popover so it sits in the top layer, above an
  open modal dialog; each new toast re-raises it above the latest dialog.
-->
<script lang="ts">
	import { fly } from 'svelte/transition';
	import { prefersReducedMotion } from 'svelte/motion';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import Info from '@lucide/svelte/icons/info';
	import X from '@lucide/svelte/icons/x';
	import { ui } from '$lib/state/ui.svelte';

	let el = $state<HTMLDivElement | null>(null);

	$effect(() => {
		const count = ui.toasts.length;
		void ui.dialog;
		if (!el || typeof el.showPopover !== 'function') return;
		try {
			if (el.matches(':popover-open')) el.hidePopover();
			if (count > 0) el.showPopover();
		} catch {
			/* popover unsupported: the stack still renders in place */
		}
	});
</script>

<div bind:this={el} class="toasts" popover="manual" role="region" aria-label="Notifications">
	<div class="stack">
		{#each ui.toasts as t (t.id)}
			<div
				class="toast {t.kind}"
				role={t.kind === 'error' ? 'alert' : 'status'}
				transition:fly={{ y: 12, duration: prefersReducedMotion.current ? 0 : 200 }}
			>
				{#if t.kind === 'error'}
					<CircleAlert size={16} aria-hidden="true" />
				{:else}
					<Info size={16} aria-hidden="true" />
				{/if}
				<span class="text">{t.text}</span>
				<button type="button" class="x" aria-label="Dismiss" onclick={() => ui.dismiss(t.id)}>
					<X size={14} aria-hidden="true" />
				</button>
			</div>
		{/each}
	</div>
</div>

<style>
	.toasts {
		position: fixed;
		inset: auto 16px 16px auto;
		z-index: 60;
		margin: 0;
		padding: 0;
		border: 0;
		background: transparent;
		color: inherit;
		overflow: visible;
		pointer-events: none;
	}
	.stack {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 8px;
	}
	.toast {
		pointer-events: auto;
		display: flex;
		align-items: flex-start;
		gap: 10px;
		width: max-content;
		max-width: min(380px, calc(100vw - 32px));
		padding: 10px 8px 10px 12px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-2);
		border-left: 3px solid var(--accent);
		background: var(--panel);
		box-shadow: var(--shadow-pop);
		color: var(--text);
		font-size: var(--text-md);
	}
	.toast :global(svg) {
		flex: none;
		margin-top: 1px;
	}
	.toast.info :global(svg:first-child) {
		color: var(--accent);
	}
	.toast.error {
		border-left-color: var(--danger);
	}
	.toast.error :global(svg:first-child) {
		color: var(--danger);
	}
	.text {
		flex: 1;
		min-width: 0;
		overflow-wrap: anywhere;
	}
	.x {
		display: grid;
		place-items: center;
		width: 22px;
		height: 22px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--dim);
	}
	.x:hover {
		background: var(--raise);
		color: var(--text);
	}
</style>
