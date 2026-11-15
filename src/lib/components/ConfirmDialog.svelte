<!-- A yes/no dialog for consequential actions. The action runs while the dialog shows its progress. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Modal from './Modal.svelte';

	let {
		title,
		confirmLabel,
		busyLabel,
		danger = false,
		onconfirm,
		onclose,
		children
	}: {
		title: string;
		confirmLabel: string;
		busyLabel: string;
		danger?: boolean;
		/** Resolves true when the dialog may close. */
		onconfirm: () => Promise<boolean>;
		onclose: () => void;
		children: Snippet;
	} = $props();

	let busy = $state(false);

	async function confirm() {
		if (busy) return;
		busy = true;
		try {
			if (await onconfirm()) onclose();
		} finally {
			busy = false;
		}
	}
</script>

<Modal {title} width={460} onclose={() => !busy && onclose()}>
	<div class="copy">{@render children()}</div>
	{#snippet footer()}
		<button type="button" class="btn btn-ghost" onclick={onclose} disabled={busy} data-autofocus>
			Cancel
		</button>
		<button
			type="button"
			class="btn {danger ? 'btn-danger' : 'btn-primary'}"
			onclick={confirm}
			disabled={busy}
			aria-busy={busy}
		>
			{#if busy}<LoaderCircle size={15} class="spin" aria-hidden="true" />{busyLabel}{:else}{confirmLabel}{/if}
		</button>
	{/snippet}
</Modal>

<style>
	.copy {
		color: var(--text-2);
		font-size: var(--text-lg);
		line-height: 1.55;
	}
	.copy :global(p) {
		margin: 0 0 10px;
	}
	.copy :global(p:last-child) {
		margin-bottom: 0;
	}
	.copy :global(strong) {
		color: var(--text-1);
		font-weight: 600;
	}
</style>
