<!--
  One-time import of the playtime Epic Games has on record. The user signs in
  on Epic's own site in their browser and pastes the single-use code here;
  Gleam never sees the password and keeps nothing from the sign-in.
-->
<script lang="ts">
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import { api } from '$lib/api';
	import type { EpicImport } from '$lib/types';
	import { errorText, formatPlaytime } from '$lib/format';
	import Modal from './Modal.svelte';

	let { onclose }: { onclose: () => void } = $props();
	const uid = $props.id();

	let pasted = $state('');
	let busy = $state(false);
	let opened = $state(false);
	let error = $state('');
	let result = $state<EpicImport | null>(null);

	const gained = $derived(result ? result.games.filter((g) => g.addedSecs > 0) : []);

	async function openSignIn() {
		error = '';
		try {
			await api.openEpicSignIn();
			opened = true;
		} catch (e) {
			error = errorText(e);
		}
	}

	async function runImport() {
		if (busy || !pasted.trim()) return;
		busy = true;
		error = '';
		try {
			result = await api.importEpicPlaytime(pasted);
			// The code is used up; don't keep it on screen.
			pasted = '';
		} catch (e) {
			error = errorText(e);
		} finally {
			busy = false;
		}
	}
</script>

<Modal title="Import Epic playtime" width={540} onclose={() => !busy && onclose()}>
	{#if result}
		<div class="done" aria-live="polite">
			{#if result.games.length === 0}
				<p class="lead">
					{#if result.onAccount === 0}
						<strong>Nothing to import.</strong> Epic has no playtime on record for that account. If you play on
						a different Epic account, sign in to that one on Epic’s page and try again.
					{:else}
						<strong>Nothing to import.</strong> Epic has playtime for {result.onAccount}
						{result.onAccount === 1 ? 'entry' : 'entries'} on that account, but none of them matches a game in
						your Gleam library. They are listed below.
					{/if}
				</p>
			{:else if gained.length === 0}
				<p class="lead">
					<strong>Already up to date.</strong> Gleam has at least as much playtime as Epic for
					{result.games.length === 1 ? 'your Epic game' : `all ${result.games.length} of your Epic games`}.
				</p>
			{:else}
				<p class="lead">
					<strong>Updated {gained.length} {gained.length === 1 ? 'game' : 'games'}.</strong>
				</p>
			{/if}
			{#if result.games.length > 0}
				<ul class="games">
					{#each result.games as game (game.id)}
						<li>
							<span class="name truncate" title={game.name}>{game.name}</span>
							<span class="time">{formatPlaytime(game.epicSecs)}</span>
							<span class="delta" class:none={game.addedSecs === 0}>
								{game.addedSecs > 0 ? `+${formatPlaytime(game.addedSecs)}` : 'no change'}
							</span>
						</li>
					{/each}
				</ul>
			{/if}
			{#if result.unmatched.length > 0}
				<details class="unmatched" open={result.games.length === 0}>
					<summary>
						Epic also has playtime for {result.unmatched.length}
						{result.unmatched.length === 1 ? 'entry' : 'entries'} that match nothing in your library
					</summary>
					<p class="note">
						These are games that aren’t installed, or that Epic files under an id Gleam doesn’t recognise. Epic
						reports ids, not names.
					</p>
					<ul class="games">
						{#each result.unmatched as entry (entry.epicId)}
							<li>
								<span class="name truncate selectable" title={entry.epicId}>{entry.epicId}</span>
								<span class="time">{formatPlaytime(entry.epicSecs)}</span>
								<span class="delta none">not in library</span>
							</li>
						{/each}
					</ul>
				</details>
			{/if}
			<p class="note">The sign-in used for this import has been ended. Gleam kept nothing from it.</p>
		</div>
	{:else}
		<p class="lead">
			Epic only keeps playtime on its servers, so reading it needs a sign-in. You sign in on Epic’s own website;
			Gleam never sees your password and keeps nothing afterwards.
		</p>
		<ol class="steps">
			<li>
				<span class="step-text">Open Epic’s sign-in page in your browser and sign in.</span>
				<button type="button" class="btn btn-ghost open" onclick={openSignIn} disabled={busy} data-autofocus>
					<ExternalLink size={14} aria-hidden="true" />{opened ? 'Open it again' : 'Open Epic sign-in'}
				</button>
			</li>
			<li>
				<span class="step-text">
					Epic then shows a page of plain text. Copy all of it (or just the value after
					<code>authorizationCode</code>) and paste it here.
				</span>
				<label class="sr-only" for="{uid}-code">Text from Epic’s page</label>
				<textarea
					id="{uid}-code"
					bind:value={pasted}
					rows="3"
					spellcheck="false"
					autocomplete="off"
					placeholder={'{"authorizationCode":"…"}'}
					disabled={busy}
				></textarea>
			</li>
		</ol>
		<p class="note">
			The code works once and expires within minutes. This uses the same sign-in the Epic launcher uses; it is
			not an official public service, so it may stop working if Epic changes it.
		</p>
		{#if error}
			<p class="error selectable" role="alert">{error}</p>
		{/if}
	{/if}
	{#snippet footer()}
		{#if result}
			<button type="button" class="btn btn-primary" onclick={onclose} data-autofocus>Done</button>
		{:else}
			<button type="button" class="btn btn-ghost" onclick={onclose} disabled={busy}>Cancel</button>
			<button type="button" class="btn btn-primary" onclick={runImport} disabled={busy || !pasted.trim()} aria-busy={busy}>
				{#if busy}<LoaderCircle size={15} class="spin" aria-hidden="true" />Importing…{:else}Import playtime{/if}
			</button>
		{/if}
	{/snippet}
</Modal>

<style>
	.lead {
		margin: 0 0 14px;
		color: var(--mute);
		line-height: 1.55;
	}
	.lead strong {
		color: var(--text);
		font-weight: 600;
	}
	.steps {
		list-style: decimal;
		margin: 0 0 12px;
		padding: 0 0 0 20px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.steps li {
		padding-left: 4px;
	}
	.step-text {
		display: block;
		margin-bottom: 8px;
	}
	.open {
		gap: 7px;
	}
	code {
		padding: 1px 5px;
		border-radius: 5px;
		background: rgb(255 255 255 / 0.08);
		font-size: 0.92em;
	}
	textarea {
		display: block;
		width: 100%;
		resize: vertical;
		min-height: 64px;
		max-height: 160px;
		padding: 9px 11px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-2);
		background: rgb(0 0 0 / 0.28);
		color: var(--text);
		font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
		font-size: var(--text-sm);
		line-height: 1.45;
		overflow-wrap: anywhere;
	}
	textarea:focus-visible {
		outline: 2px solid var(--accent);
		outline-offset: 1px;
	}
	.note {
		margin: 0;
		color: var(--dim);
		font-size: var(--text-sm);
		line-height: 1.5;
	}
	.error {
		margin: 12px 0 0;
		color: var(--danger);
		font-size: var(--text-sm);
		line-height: 1.5;
		overflow-wrap: anywhere;
	}
	.games {
		list-style: none;
		margin: 0 0 14px;
		padding: 0;
		max-height: 240px;
		overflow-y: auto;
		border: 1px solid var(--line);
		border-radius: var(--r-md);
	}
	.games li {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto 92px;
		align-items: center;
		gap: 14px;
		padding: 9px 12px;
	}
	.unmatched {
		margin: 0 0 14px;
	}
	.unmatched summary {
		cursor: pointer;
		color: var(--mute);
		font-size: var(--text-sm);
		margin-bottom: 8px;
	}
	.unmatched .note {
		margin-bottom: 8px;
	}
	.unmatched .games {
		margin-bottom: 0;
		max-height: 180px;
	}
	.games li + li {
		border-top: 1px solid var(--line);
	}
	.name {
		font-weight: 500;
	}
	.time {
		color: var(--mute);
		font-variant-numeric: tabular-nums;
	}
	.delta {
		text-align: right;
		color: var(--ok);
		font-weight: 600;
		font-variant-numeric: tabular-nums;
	}
	.delta.none {
		color: var(--dim);
		font-weight: 400;
	}
</style>
