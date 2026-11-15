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
					: document.querySelector<HTMLElement>('[role="option"][aria-selected="true"]');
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
				<X size={17} aria-hidden="true" />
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
		border-radius: 16px;
		background: transparent;
		color: var(--text-1);
		overflow: visible;
	}
	dialog::backdrop {
		background: rgb(4 6 14 / 0.62);
		backdrop-filter: blur(3px);
	}
	dialog[open] {
		animation: pop var(--dur-med) var(--ease-out);
	}
	dialog[open]::backdrop {
		animation: fade var(--dur-med) ease-out;
	}
	@keyframes pop {
		from {
			opacity: 0;
			transform: translateY(8px) scale(0.985);
		}
	}
	@keyframes fade {
		from {
			opacity: 0;
		}
	}
	.panel {
		display: flex;
		flex-direction: column;
		max-height: calc(100vh - 48px);
		border-radius: 16px;
		background:
			radial-gradient(ellipse 70% 60% at 100% 0%, rgb(255 160 100 / 0.07), transparent 60%),
			linear-gradient(180deg, var(--bg-2), var(--bg-1));
		box-shadow: var(--shadow-pop);
		overflow: hidden;
	}
	header {
		display: flex;
		align-items: flex-start;
		gap: var(--sp-3);
		padding: 18px 16px 6px 22px;
	}
	.titles {
		flex: 1;
		min-width: 0;
	}
	h2 {
		margin: 0;
		font-family: var(--font-display);
		font-size: 22px;
		font-weight: 600;
		line-height: 1.25;
		letter-spacing: -0.01em;
		overflow-wrap: anywhere;
	}
	.sub {
		margin: 4px 0 0;
		color: var(--text-2);
		font-size: var(--text-md);
	}
	.body {
		padding: 10px 22px 18px;
		overflow-y: auto;
		min-height: 0;
	}
	footer {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		gap: var(--sp-2);
		padding: 14px 22px;
		border-top: 1px solid var(--line);
		background: rgb(0 0 0 / 0.15);
	}
</style>
