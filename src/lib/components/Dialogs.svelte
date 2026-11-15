<!-- Renders whichever dialog ui.dialog names. -->
<script lang="ts">
	import { ui } from '$lib/state/ui.svelte';
	import { SOURCE_NAMES } from '$lib/types';
	import { removeGame, uninstallGame } from '$lib/actions';
	import ConfirmDialog from './ConfirmDialog.svelte';
	import RenameDialog from './RenameDialog.svelte';
	import AddGamesDialog from './AddGamesDialog.svelte';
	import SettingsDialog from './SettingsDialog.svelte';

	const d = $derived(ui.dialog);
	const close = () => ui.closeDialog();
</script>

{#if d?.kind === 'add'}
	<AddGamesDialog initialTab={d.tab} onclose={close} />
{:else if d?.kind === 'settings'}
	<SettingsDialog onclose={close} />
{:else if d?.kind === 'rename'}
	{#key d.game.id}
		<RenameDialog game={d.game} onclose={close} />
	{/key}
{:else if d?.kind === 'uninstall'}
	{@const game = d.game}
	<ConfirmDialog
		title="Uninstall {game.name}?"
		confirmLabel="Uninstall"
		busyLabel="Starting…"
		danger
		onconfirm={() => uninstallGame(game)}
		onclose={close}
	>
		{#if game.uninstall?.kind === 'url'}
			<p>
				This opens <strong>{SOURCE_NAMES[game.source]}</strong>’s uninstall flow for
				<strong>{game.name}</strong>. Finish uninstalling there; {SOURCE_NAMES[game.source]} removes the
				game’s files from this PC.
			</p>
		{:else}
			<p>
				This runs <strong>{game.name}</strong>’s own uninstaller, which removes the game’s files from this PC.
				Follow its steps to finish.
			</p>
		{/if}
		<p>Gleam doesn’t delete anything itself.</p>
	</ConfirmDialog>
{:else if d?.kind === 'remove'}
	{@const game = d.game}
	<ConfirmDialog
		title="Remove {game.name} from Gleam?"
		confirmLabel="Remove from Gleam"
		busyLabel="Removing…"
		onconfirm={() => removeGame(game)}
		onclose={close}
	>
		<p>
			<strong>{game.name}</strong> disappears from your Gleam library. The game stays installed and its
			files are not touched.
		</p>
		{#if game.source !== 'standalone'}
			<p>Importing from {SOURCE_NAMES[game.source]} again may bring it back.</p>
		{/if}
	</ConfirmDialog>
{/if}
