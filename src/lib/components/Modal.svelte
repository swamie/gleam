<!--
  Modal dialog shell built on <dialog>.showModal(): focus is trapped by the
  browser, Esc and a click outside close it, and focus returns to whatever
  had it before. An element marked data-autofocus inside gets initial focus.
-->
<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import X from '@lucide/svelte/icons/x';

	let {
		title,
		subtitle,
		width = 520,
		onclose,
		children,
		footer
	}: {
		title: string;
		subtitle?: string;
		width?: number;
		onclose: () => void;
		children: Snippet;
		footer?: Snippet;
	} = $props();

	const uid = $props.id();
	let dlg: HTMLDialogElement;
	let downOnBackdrop = false;

	onMount(() => {
		const returnTo = document.activeElement as HTMLElement | null;
		dlg.showModal();
		dlg.querySelector<HTMLElement>('[data-autofocus]')?.focus();
		return () => {
			if (dlg.open) dlg.close();
			const target =
				returnTo && returnTo.isConnected && returnTo !== document.body
					? returnTo
					: document.querySelector<HTMLElement>('[role="option"][aria-selected="true"], [data-tile][tabindex="0"]');
			target?.focus({ preventScroll: true });
		};
	});
</script>

<dialog
	bind:this={dlg}
	aria-labelledby="{uid}-title"
	aria-describedby={subtitle ? `${uid}-sub` : undefined}
	style="--w:{width}px"
	oncancel={(e) => {
		e.preventDefault();
		onclose();
	}}
	onpointerdown={(e) => (downOnBackdrop = e.target === dlg)}
	onclick={(e) => {
		if (downOnBackdrop && e.target === dlg) onclose();
		downOnBackdrop = false;
	}}
>
	<div class="panel">
		<header>
			<div class="titles">
				<h2 id="{uid}-title">{title}</h2>
				{#if subtitle}<p id="{uid}-sub" class="sub">{subtitle}</p>{/if}
			</div>
			<button type="button" class="icon-btn" aria-label="Close" onclick={onclose}>
				<X size={16} aria-hidden="true" />
			</button>
		</header>
		<div class="body">
			{@render children()}
		</div>
		{#if footer}
			<footer>{@render footer()}</footer>
		{/if}
	</div>
</dialog>

<style>
	dialog {
		/* Tailwind's preflight zeroes margins; restore the native centring. */
		margin: auto;
		width: min(var(--w), calc(100vw - 48px));
		max-height: calc(100vh - 48px);
		padding: 0;
		border: 0;
		border-radius: var(--r-lg);
		background: transparent;
		color: var(--text);
		overflow: visible;
	}
	dialog::backdrop {
		background: rgb(6 5 12 / 0.66);
	}
	dialog[open] {
		animation: pop var(--dur-med) var(--ease-out);
	}
	@keyframes pop {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
	}
	.panel {
		display: flex;
		flex-direction: column;
		max-height: calc(100vh - 48px);
		border-radius: var(--r-lg);
		border: 1px solid var(--line-2);
		background: var(--panel);
		box-shadow: var(--shadow-pop);
		overflow: hidden;
	}
	header {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 14px 12px 4px 20px;
	}
	.titles {
		flex: 1;
		min-width: 0;
		padding-top: 4px;
	}
	h2 {
		margin: 0;
		font-family: var(--font-display);
		font-size: 17px;
		font-weight: 650;
		line-height: 1.3;
		overflow-wrap: anywhere;
	}
	.sub {
		margin: 3px 0 0;
		color: var(--mute);
	}
	.body {
		padding: 10px 20px 18px;
		overflow-y: auto;
		min-height: 0;
	}
	footer {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		gap: 8px;
		padding: 12px 20px;
		border-top: 1px solid var(--line);
		background: var(--bg);
	}
</style>
