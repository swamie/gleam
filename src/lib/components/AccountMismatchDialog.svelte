<!--
  Shown instead of launching when the launcher is signed in to a different
  account than the one the game belongs to.
-->
<script lang="ts">
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Game, LaunchOutcome } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { accountLabel } from '$lib/state/accounts.svelte';
	import Modal from './Modal.svelte';

	let {
		game,
		outcome,
		onclose
	}: {
		game: Game;
		outcome: Extract<LaunchOutcome, { kind: 'accountMismatch' }>;
		onclose: () => void;
	} = $props();

	let busy = $state(false);
	const client = $derived(SOURCE_NAMES[game.source]);
	const expected = $derived(outcome.expected);

	async function switchAndPlay() {
		if (busy) return;
		busy = true;
		const ok = await library.switchAndPlay(game);
		busy = false;
		if (ok) onclose();
	}

	function playAnyway() {
		onclose();
		void library.play(game, true);
	}
</script>

<Modal title="Wrong {client} account" width={500} onclose={() => !busy && onclose()}>
	<div class="copy">
		<p>
			<strong>{game.name}</strong> is set to play on
			{#if expected}<strong>{accountLabel(expected)}</strong>{:else}an account {client} no longer lists on this PC{/if},
			but {client} is signed in as <strong>{accountLabel(outcome.active)}</strong>.
		</p>
		{#if outcome.canSwitch && expected}
			<p>
				Gleam can close {client} and reopen it signed in as {expected.displayName || expected.login}, using the
				sign-in {client} already remembers. No password is stored or typed.
			</p>
		{:else if expected}
			<p>
				{client} has no remembered sign-in for that account, so Gleam can’t switch for you. Switch accounts in
				{client}, then press Play again.
			</p>
		{/if}
		<p>
			<button type="button" class="link" disabled={busy} onclick={() => ui.openDialog({ kind: 'pickAccount', game })}>
				Change which account this game uses
			</button>
		</p>
	</div>
	{#snippet footer()}
		<button type="button" class="btn btn-ghost" onclick={onclose} disabled={busy}>Cancel</button>
		<button type="button" class="btn btn-ghost" onclick={playAnyway} disabled={busy}>Play anyway</button>
		{#if outcome.canSwitch}
			<button type="button" class="btn btn-primary" onclick={switchAndPlay} disabled={busy} aria-busy={busy} data-autofocus>
				{#if busy}<LoaderCircle size={15} class="spin" aria-hidden="true" />Switching…{:else}Switch and play{/if}
			</button>
		{/if}
	{/snippet}
</Modal>

<style>
	.copy {
		color: var(--text-2);
		font-size: var(--text-lg);
		line-height: 1.55;
	}
	.copy p {
		margin: 0 0 10px;
	}
	.copy p:last-child {
		margin-bottom: 0;
	}
	.copy strong {
		color: var(--text-1);
		font-weight: 600;
	}
	.link {
		padding: 0;
		border: 0;
		background: none;
		color: var(--accent, #ffb37a);
		font-size: var(--text-sm);
		text-decoration: underline;
		text-underline-offset: 3px;
	}
</style>
