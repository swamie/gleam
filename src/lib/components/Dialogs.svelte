<!-- Renders whichever dialog ui.dialog names. -->
<script lang="ts">
	import { ui } from '$lib/state/ui.svelte';
	import { SOURCE_NAMES } from '$lib/types';
	import { removeGame, uninstallGame } from '$lib/actions';
	import ConfirmDialog from './ConfirmDialog.svelte';
	import RenameDialog from './RenameDialog.svelte';
	import AddGamesDialog from './AddGamesDialog.svelte';
	import SettingsDialog from './SettingsDialog.svelte';
	import AccountMismatchDialog from './AccountMismatchDialog.svelte';
	import AccountPickerDialog from './AccountPickerDialog.svelte';
	import UpdateDialog from './UpdateDialog.svelte';
	import EpicPlaytimeDialog from './EpicPlaytimeDialog.svelte';
	import ReportDialog from './ReportDialog.svelte';
	import WhatsNewDialog from './WhatsNewDialog.svelte';
	import { library } from '$lib/state/library.svelte';

	const d = $derived(ui.dialog);
	const close = () => ui.closeDialog();
</script>

{#if d?.kind === 'add'}
	<AddGamesDialog initialTab={d.tab} onclose={close} />
{:else if d?.kind === 'settings'}
	<SettingsDialog onclose={close} />
{:else if d?.kind === 'whatsNew'}
	<WhatsNewDialog onclose={close} />
{:else if d?.kind === 'bugReport'}
	<ReportDialog mode="bug" onclose={close} />
{:else if d?.kind === 'rateApp'}
	<ReportDialog mode="rate" onclose={close} />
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
{:else if d?.kind === 'update'}
	<UpdateDialog onclose={close} />
{:else if d?.kind === 'epicPlaytime'}
	<EpicPlaytimeDialog onclose={close} />
{:else if d?.kind === 'account'}
	{#key d.game.id}
		<AccountMismatchDialog game={d.game} outcome={d.outcome} onclose={close} />
	{/key}
{:else if d?.kind === 'pickAccount'}
	{#key d.game.id}
		<AccountPickerDialog game={d.game} onclose={close} />
	{/key}
{:else if d?.kind === 'stop'}
	{@const game = d.game}
	<ConfirmDialog
		title="Stop {game.name}?"
		confirmLabel="Stop game"
		busyLabel="Closing…"
		danger
		onconfirm={() => library.stop(game)}
		onclose={close}
	>
		<p>
			Gleam asks <strong>{game.name}</strong> to close, the same as clicking its X. If it is still open after
			10 seconds, Gleam ends it.
		</p>
		<p>Progress the game hasn’t saved may be lost.</p>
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
