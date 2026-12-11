<!-- The Manage tab: one row per change, each with a line of explanation and a button. -->
<script lang="ts">
	import type { Game } from '$lib/types';
	import { SOURCE_NAMES } from '$lib/types';
	import { accounts, accountLabel } from '$lib/state/accounts.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { changeExecutable } from '$lib/actions';
	import { fileName } from '$lib/format';

	let { game }: { game: Game } = $props();

	const sourceName = $derived(SOURCE_NAMES[game.source]);
	const account = $derived(accounts.find(game.accountId));
	const active = $derived(accounts.active);

	const accountLine = $derived.by(() => {
		if (account) {
			const signed = account.active ? 'Steam is signed in to it now.' : active ? `Steam is signed in as ${accountLabel(active)}.` : '';
			return `Plays on ${accountLabel(account)}. ${signed}`.trim();
		}
		if (game.accountId) return 'Plays on an account Steam no longer lists on this PC.';
		return 'Uses whichever account Steam recorded for this install.';
	});
	const exeLine = $derived(
		game.exePath ? `Currently ${fileName(game.exePath)}.` : 'Not known yet. Gleam uses it to tell when the game is running.'
	);
	const uninstallLine = $derived(
		!game.uninstall
			? 'Gleam doesn’t know an uninstaller for this game.'
			: game.uninstall.kind === 'url'
				? `Opens ${sourceName}’s uninstall flow.`
				: 'Runs the game’s own uninstaller.'
	);
</script>

<div class="manage">
	<ul>
		{#if game.source === 'steam'}
			<li>
				<div class="text">
					<b>Steam account</b>
					<span>{accountLine}</span>
				</div>
				<button type="button" class="btn" onclick={() => ui.openDialog({ kind: 'pickAccount', game })}>Change…</button>
			</li>
		{/if}
		<li>
			<div class="text">
				<b>Executable</b>
				<span>{exeLine}</span>
			</div>
			<button type="button" class="btn" onclick={() => changeExecutable(game)}>Change…</button>
		</li>
		<li>
			<div class="text">
				<b>Name</b>
				<span>Shown as “{game.name}”. Only Gleam uses this name.</span>
			</div>
			<button type="button" class="btn" onclick={() => ui.openDialog({ kind: 'rename', game })}>Rename…</button>
		</li>
		<li>
			<div class="text">
				<b>Uninstall</b>
				<span>{uninstallLine}</span>
			</div>
			<button
				type="button"
				class="btn danger"
				disabled={!game.uninstall}
				onclick={() => ui.openDialog({ kind: 'uninstall', game })}>Uninstall…</button
			>
		</li>
		<li>
			<div class="text">
				<b>Remove from Gleam</b>
				<span>Takes the game off this list. Its files stay where they are.</span>
			</div>
			<button type="button" class="btn" onclick={() => ui.openDialog({ kind: 'remove', game })}>Remove…</button>
		</li>
	</ul>
</div>

<style>
	.manage {
		padding: 14px 28px 28px;
		max-width: 820px;
	}
	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}
	li {
		display: flex;
		align-items: center;
		gap: 20px;
		padding: 14px 0;
		border-bottom: 1px solid var(--line);
	}
	.text {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	b {
		font-weight: 600;
	}
	.text span {
		color: var(--dim);
		overflow-wrap: anywhere;
	}
	.btn {
		flex: none;
		min-width: 96px;
	}
	.danger:not(:disabled) {
		color: var(--danger);
	}
	@container (max-width: 760px) {
		.manage {
			padding: 10px 20px 24px;
		}
	}
</style>
