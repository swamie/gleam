<!-- Chooses which launcher account a game should be played on. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import { api } from '$lib/api';
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { accounts, accountLabel } from '$lib/state/accounts.svelte';
	import Modal from './Modal.svelte';

	let { game, onclose }: { game: Game; onclose: () => void } = $props();
	const uid = $props.id();

	const AUTO = '';
	// The dialog is keyed by game, so starting from the game's current account is intended.
	// svelte-ignore state_referenced_locally
	let choice = $state<string>(game.accountId ?? AUTO);
	let busy = $state(false);
	const client = $derived(SOURCE_NAMES[game.source]);

	onMount(() => void accounts.load());

	async function save() {
		if (busy) return;
		busy = true;
		try {
			library.updateGame(await api.setGameAccount(game.id, choice === AUTO ? null : choice));
			onclose();
		} catch (e) {
			ui.error(e);
		} finally {
			busy = false;
		}
	}
</script>

<Modal title="{client} account for {game.name}" width={500} onclose={() => !busy && onclose()}>
	<p class="lead">
		Before starting this game, Gleam checks that {client} is signed in to the account you pick here.
	</p>
	<div class="list" role="radiogroup" aria-label="{client} account">
		<label class="option">
			<input type="radio" name="{uid}-acct" value={AUTO} bind:group={choice} />
			<span class="text">
				<span class="name">Automatic</span>
				<span class="desc">Use the account {client} recorded for this install.</span>
			</span>
		</label>
		{#each accounts.steam as account (account.id)}
			<label class="option">
				<input type="radio" name="{uid}-acct" value={account.id} bind:group={choice} />
				<span class="text">
					<span class="name">{accountLabel(account)}</span>
					<span class="desc">
						{#if account.active}Signed in now ·{/if}
						{account.remembered ? 'Gleam can switch to it' : 'No remembered sign-in: switch in ' + client}
					</span>
				</span>
			</label>
		{/each}
		{#if accounts.loaded && accounts.steam.length === 0}
			<p class="empty">{client} lists no accounts on this PC.</p>
		{/if}
	</div>
	{#snippet footer()}
		<button type="button" class="btn btn-ghost" onclick={onclose} disabled={busy}>Cancel</button>
		<button type="button" class="btn btn-primary" onclick={save} disabled={busy} aria-busy={busy} data-autofocus>
			{#if busy}<LoaderCircle size={15} class="spin" aria-hidden="true" />Saving…{:else}Save{/if}
		</button>
	{/snippet}
</Modal>

<style>
	.lead {
		margin: 0 0 12px;
		color: var(--mute);
	}
	.list {
		display: flex;
		flex-direction: column;
		gap: 2px;
		max-height: 300px;
		overflow-y: auto;
	}
	.option {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 9px 10px;
		border-radius: var(--r-md);
		cursor: pointer;
	}
	.option:hover {
		background: rgb(255 255 255 / 0.05);
	}
	.option input {
		margin-top: 4px;
		accent-color: var(--accent);
	}
	.text {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}
	.name {
		font-weight: 500;
		overflow-wrap: anywhere;
	}
	.desc,
	.empty {
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.empty {
		margin: 8px 10px;
	}
</style>
