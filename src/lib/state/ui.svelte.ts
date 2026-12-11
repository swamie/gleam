// Transient UI state: toasts, the open menu, the open dialog, the view mode,
// the open game page and the filter row. Kept separate from library data.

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
	/** Set for a choice in a group (rendered as menuitemradio). */
	checked?: boolean;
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
	/** Top of the anchoring element: the menu opens above it when it doesn't fit below. */
	anchorTop?: number;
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
	| { kind: 'epicPlaytime' }
	| { kind: 'bugReport' }
	| { kind: 'rateApp' }
	| { kind: 'whatsNew' };

export type ViewMode = 'grid' | 'list';
export type PageTab = 'play' | 'details' | 'artwork' | 'manage';

const VIEW_KEY = 'gleam.view';
const FILTERS_KEY = 'gleam.filtersShown';

function readStorage(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

function writeStorage(key: string, value: string) {
	try {
		localStorage.setItem(key, value);
	} catch {
		/* storage unavailable: the choice just isn't remembered */
	}
}

class UiStore {
	toasts = $state<Toast[]>([]);
	menu = $state<MenuState | null>(null);
	dialog = $state<DialogState | null>(null);
	/** Grid of covers or the list with the game page beside it. */
	view = $state<ViewMode>(readStorage(VIEW_KEY) === 'list' ? 'list' : 'grid');
	/** Whether the filter row under the top bar is shown. */
	filtersShown = $state(readStorage(FILTERS_KEY) !== '0');
	/** The game whose full-window page is open (grid view), or null. */
	pageId = $state<string | null>(null);
	/** The tab shown on game pages. */
	pageTab = $state<PageTab>('play');
	/** Bumped to ask the search field to take focus. */
	searchFocus = $state(0);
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

	setView(view: ViewMode) {
		this.view = view;
		this.pageId = null;
		writeStorage(VIEW_KEY, view);
	}

	setFiltersShown(shown: boolean) {
		this.filtersShown = shown;
		writeStorage(FILTERS_KEY, shown ? '1' : '0');
	}

	/** Opens a game's full-window page (grid view). */
	openPage(id: string) {
		this.menu = null;
		this.pageTab = 'play';
		this.pageId = id;
	}

	/** Closes the full-window page; focus goes back to the game's tile. */
	closePage() {
		const id = this.pageId;
		this.pageId = null;
		if (!id) return;
		queueMicrotask(() =>
			requestAnimationFrame(() => {
				document.querySelector<HTMLElement>(`[data-tile="${CSS.escape(id)}"]`)?.focus({ preventScroll: false });
			})
		);
	}
}

export const ui = new UiStore();
