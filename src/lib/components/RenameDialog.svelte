<script lang="ts">
	import { onMount } from 'svelte';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Game } from '$lib/types';
	import { renameGame } from '$lib/actions';
	import Modal from './Modal.svelte';

	let { game, onclose }: { game: Game; onclose: () => void } = $props();

	// The dialog edits a snapshot of the name taken when it opened.
	const original = (() => game.name)();
	let name = $state(original);
	let busy = $state(false);
	let input: HTMLInputElement;
	const uid = $props.id();

	const trimmed = $derived(name.trim());
	const canSave = $derived(trimmed.length > 0 && trimmed !== original && !busy);

	onMount(() => input.select());

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!canSave) return;
		busy = true;
		const ok = await renameGame(game, trimmed);
		busy = false;
		if (ok) onclose();
	}
</script>

<Modal title="Rename game" width={460} onclose={() => !busy && onclose()}>
	<form id="{uid}-form" onsubmit={save}>
		<label for="{uid}-name">Name shown in Gleam</label>
		<input
			id="{uid}-name"
			bind:this={input}
			bind:value={name}
			data-autofocus
			maxlength="200"
			spellcheck="false"
			autocomplete="off"
		/>
		<p class="note">Only Gleam uses this name. The game and its launcher are not changed.</p>
	</form>
	{#snippet footer()}
		<button type="button" class="btn btn-ghost" onclick={onclose} disabled={busy}>Cancel</button>
		<button type="submit" form="{uid}-form" class="btn btn-primary" disabled={!canSave}>
			{#if busy}<LoaderCircle size={15} class="spin" aria-hidden="true" />Saving…{:else}Save{/if}
		</button>
	{/snippet}
</Modal>

<style>
	label {
		display: block;
		margin-bottom: 6px;
		color: var(--text-2);
		font-size: var(--text-sm);
	}
	input {
		width: 100%;
		height: 38px;
		padding: 0 12px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-strong);
		background: var(--bg-0);
		color: var(--text-1);
		font-size: var(--text-lg);
	}
	input:focus-visible {
		border-color: var(--focus);
		box-shadow: 0 0 0 3px rgb(255 210 122 / 0.2);
	}
	.note {
		margin: 10px 0 0;
		font-size: var(--text-sm);
		color: var(--text-3);
	}
</style>
