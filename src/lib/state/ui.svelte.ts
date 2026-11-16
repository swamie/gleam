// Transient UI state: toasts, the open menu, the open dialog and the
// collapsible bars. Kept separate from library data.

import type { LucideIcon } from '@lucide/svelte';
import type { Game, LaunchOutcome } from '$lib/types';
import { errorText } from '$lib/format';

export interface Toast {
	id: number;
	kind: 'info' | 'error';
	text: string;
}

export interface MenuItem {
	kind?: 'item';
	label: string;
	icon?: LucideIcon;
	/** Shown under the label; used to explain a disabled item. */
	hint?: string;
	disabled?: boolean;
	danger?: boolean;
	onSelect: () => void;
}
export interface MenuSeparator {
	kind: 'separator';
}
export type MenuEntry = MenuItem | MenuSeparator;

export interface MenuState {
	x: number;
	y: number;
	label: string;
	items: MenuEntry[];
	/** Where focus goes back to when the menu closes. */
	opener: HTMLElement | null;
}

export type AddTab = 'import' | 'manual' | 'scan';

export type DialogState =
	| { kind: 'add'; tab: AddTab }
	| { kind: 'settings' }
	| { kind: 'rename'; game: Game }
	| { kind: 'uninstall'; game: Game }
	| { kind: 'remove'; game: Game }
	| { kind: 'stop'; game: Game }
	| { kind: 'account'; game: Game; outcome: Extract<LaunchOutcome, { kind: 'accountMismatch' }> }
	| { kind: 'pickAccount'; game: Game }
	| { kind: 'update' }
	| { kind: 'epicPlaytime' };

class UiStore {
	toasts = $state<Toast[]>([]);
	menu = $state<MenuState | null>(null);
	dialog = $state<DialogState | null>(null);
	searchOpen = $state(false);
	filterOpen = $state(false);
	#nextToast = 1;

	/** `ms` overrides how long the toast stays (longer text needs longer). */
	toast(text: string, kind: Toast['kind'] = 'info', ms?: number) {
		const id = this.#nextToast++;
		this.toasts.push({ id, kind, text });
		setTimeout(() => this.dismiss(id), ms ?? (kind === 'error' ? 7000 : 4000));
	}

	error(e: unknown) {
		this.toast(errorText(e), 'error');
	}

	dismiss(id: number) {
		this.toasts = this.toasts.filter((t) => t.id !== id);
	}

	openMenu(menu: MenuState) {
		this.menu = menu;
	}

	/** Closes the menu; by default puts focus back on whatever opened it. */
	closeMenu(restoreFocus = true) {
		const opener = this.menu?.opener;
		this.menu = null;
		if (restoreFocus && opener?.isConnected) opener.focus({ preventScroll: true });
	}

	openDialog(d: DialogState) {
		this.menu = null;
		this.dialog = d;
	}

	closeDialog() {
		this.dialog = null;
	}
}

export const ui = new UiStore();
