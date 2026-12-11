// Game operations shared by the context menu, the game page and dialogs.
// Every backend failure ends in a toast; nothing is left half-done.

import Download from '@lucide/svelte/icons/download';
import FolderOpen from '@lucide/svelte/icons/folder-open';
import ImageMinus from '@lucide/svelte/icons/image-minus';
import ImagePlus from '@lucide/svelte/icons/image-plus';
import Pencil from '@lucide/svelte/icons/pencil';
import Play from '@lucide/svelte/icons/play';
import Square from '@lucide/svelte/icons/square';
import X from '@lucide/svelte/icons/x';
import UserRound from '@lucide/svelte/icons/user-round';
import SquareTerminal from '@lucide/svelte/icons/square-terminal';
import Trash2 from '@lucide/svelte/icons/trash-2';
import XCircle from '@lucide/svelte/icons/circle-x';
import { api } from '$lib/api';
import type { Game } from '$lib/types';
import { SOURCE_NAMES } from '$lib/types';
import { library } from '$lib/state/library.svelte';
import { ui, type MenuEntry } from '$lib/state/ui.svelte';

export async function openFolder(game: Game) {
	try {
		await api.openGameFolder(game.id);
	} catch (e) {
		ui.error(e);
	}
}

export async function changeArt(game: Game) {
	try {
		const path = await api.pickImage();
		if (!path) return;
		library.updateGame(await api.setCustomArt(game.id, path));
		ui.toast(`New splash art set for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

export async function resetArt(game: Game) {
	try {
		library.updateGame(await api.resetArt(game.id));
		ui.toast(`Splash art reset for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

export async function changeCover(game: Game) {
	try {
		const path = await api.pickImage();
		if (!path) return;
		library.updateGame(await api.setCustomCover(game.id, path));
		ui.toast(`New cover set for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

export async function resetCover(game: Game) {
	try {
		library.updateGame(await api.resetCover(game.id));
		ui.toast(`Cover reset for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

/** Looks for the game's artwork again; anything found arrives as a game update. */
export async function refetchArt(game: Game) {
	try {
		await api.refetchArt(game.id);
		ui.toast(`Looking for artwork for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

export async function changeExecutable(game: Game) {
	try {
		const path = await api.pickExecutable();
		if (!path) return;
		library.updateGame(await api.setExecutable(game.id, path));
		ui.toast(`Executable updated for ${game.name}`);
	} catch (e) {
		ui.error(e);
	}
}

/** Resolves true on success so dialogs know whether to close. */
export async function renameGame(game: Game, name: string): Promise<boolean> {
	try {
		library.updateGame(await api.renameGame(game.id, name));
		return true;
	} catch (e) {
		ui.error(e);
		return false;
	}
}

export async function uninstallGame(game: Game): Promise<boolean> {
	try {
		await api.uninstallGame(game.id);
		ui.toast(
			game.uninstall?.kind === 'url'
				? `Opened ${SOURCE_NAMES[game.source]} to uninstall ${game.name}`
				: `Started the uninstaller for ${game.name}`
		);
		return true;
	} catch (e) {
		ui.error(e);
		return false;
	}
}

export async function removeGame(game: Game): Promise<boolean> {
	try {
		await api.removeGame(game.id);
		// The backend fires games-changed too; refreshing here keeps the UI
		// correct even if that event is late.
		await library.refresh();
		ui.toast(`Removed ${game.name} from Gleam`);
		return true;
	} catch (e) {
		ui.error(e);
		return false;
	}
}

export function gameMenu(game: Game): MenuEntry[] {
	const action = library.primaryAction(game);
	const entries: MenuEntry[] = [];
	if (action === 'update') {
		entries.push(
			{ label: 'Update', icon: Download, onSelect: () => void library.update(game) },
			{
				label: 'Play anyway',
				icon: Play,
				hint: `${SOURCE_NAMES[game.source]} updates it first, then starts it`,
				onSelect: () => void library.play(game)
			}
		);
	} else if (action === 'updating') {
		entries.push(
			{ label: 'Updating…', icon: Download, disabled: true, onSelect: () => {} },
			{ label: 'Play anyway', icon: Play, onSelect: () => void library.play(game) }
		);
	} else if (action === 'running') {
		entries.push({
			label: 'Stop game…',
			icon: Square,
			disabled: library.stopping.has(game.id),
			onSelect: () => ui.openDialog({ kind: 'stop', game })
		});
	} else if (action === 'starting') {
		entries.push({ label: 'Cancel launch', icon: X, onSelect: () => void library.cancelLaunch(game) });
	} else {
		entries.push({ label: 'Play', icon: Play, onSelect: () => void library.play(game) });
	}
	entries.push(
		{
			label: 'Open game files',
			icon: FolderOpen,
			disabled: !game.installDir,
			hint: game.installDir ? undefined : 'Install location is unknown',
			onSelect: () => void openFolder(game)
		},
		{ kind: 'separator' },
		{ label: 'Change splash art…', icon: ImagePlus, onSelect: () => void changeArt(game) }
	);
	if (game.hasCustomArt) {
		entries.push({ label: 'Reset splash art', icon: ImageMinus, onSelect: () => void resetArt(game) });
	}
	entries.push(
		{ label: 'Change executable…', icon: SquareTerminal, onSelect: () => void changeExecutable(game) },
		{ label: 'Rename…', icon: Pencil, onSelect: () => ui.openDialog({ kind: 'rename', game }) }
	);
	if (game.source === 'steam') {
		entries.push({
			label: 'Steam account…',
			icon: UserRound,
			onSelect: () => ui.openDialog({ kind: 'pickAccount', game })
		});
	}
	entries.push(
		{ kind: 'separator' },
		{
			label: 'Uninstall…',
			icon: Trash2,
			danger: true,
			disabled: !game.uninstall,
			hint: game.uninstall ? undefined : 'Gleam doesn’t know an uninstaller for this game',
			onSelect: () => ui.openDialog({ kind: 'uninstall', game })
		},
		{
			label: 'Remove from Gleam',
			icon: XCircle,
			onSelect: () => ui.openDialog({ kind: 'remove', game })
		}
	);
	return entries;
}

/** Opens the game menu under an element (keyboard / "More" button). */
export function openGameMenuAt(game: Game, anchor: HTMLElement, align: 'left' | 'right' = 'left') {
	const r = anchor.getBoundingClientRect();
	ui.openMenu({
		// Menu clamps to the window, so a large x lines it up on the right.
		x: align === 'right' ? r.right - 240 : r.left,
		y: r.bottom + 6,
		anchorTop: r.top,
		label: `Actions for ${game.name}`,
		items: gameMenu(game),
		opener: anchor
	});
}

/** Opens the game menu where the pointer is (right-click). */
export function openGameMenuAtPointer(game: Game, e: MouseEvent, opener: HTMLElement) {
	ui.openMenu({
		x: e.clientX,
		y: e.clientY,
		label: `Actions for ${game.name}`,
		items: gameMenu(game),
		opener
	});
}

/** Shift+F10 or the menu key. */
export function isMenuKey(e: KeyboardEvent): boolean {
	return (e.key === 'F10' && e.shiftKey) || e.key === 'ContextMenu';
}
