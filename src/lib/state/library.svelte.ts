// The game library: data from the backend plus search, filters, sort and
// selection. Components read from `library` and call its methods.

import { SvelteSet } from 'svelte/reactivity';
import { api, canUpdate } from '$lib/api';
import type { Game, LaunchStatus, Source } from '$lib/types';
import { accounts } from './accounts.svelte';
import { ui } from './ui.svelte';

export type SortKey = 'name' | 'lastPlayed' | 'playtime' | 'added';

export const SORT_LABELS: Record<SortKey, string> = {
	name: 'Name',
	lastPlayed: 'Last played',
	playtime: 'Most played',
	added: 'Recently added'
};

export const SOURCE_ORDER: Source[] = [
	'steam',
	'epic',
	'battlenet',
	'riot',
	'ubisoft',
	'gog',
	'rockstar',
	'xbox',
	'standalone'
];

const SELECTED_KEY = 'gleam.selectedGame';
const SORT_KEY = 'gleam.sort';
/**
 * How long "Starting…" may show before we give up waiting for `running`.
 * While the backend is still seeing a launch through (starting a client,
 * waiting for a sign-in) it can legitimately take minutes; once the backend
 * says it is done, the game should appear soon.
 */
const STARTING_TIMEOUT_MS = 5 * 60_000;
const STARTING_AFTER_DONE_MS = 90_000;

function readStorage(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

function writeStorage(key: string, value: string | null) {
	try {
		if (value == null) localStorage.removeItem(key);
		else localStorage.setItem(key, value);
	} catch {
		/* storage unavailable: selection just isn't remembered */
	}
}

/** The launcher has an update pending for the game, or is installing one. */
export function needsUpdate(g: Game): boolean {
	return g.updateState === 'available' || g.updateState === 'updating';
}

const collator = new Intl.Collator(undefined, { sensitivity: 'base', numeric: true });

function fold(s: string): string {
	return s
		.normalize('NFD')
		.replace(/[̀-ͯ]/g, '')
		.toLowerCase();
}

function compare(sort: SortKey): (a: Game, b: Game) => number {
	const byName = (a: Game, b: Game) => collator.compare(a.name, b.name);
	switch (sort) {
		case 'lastPlayed':
			return (a, b) => (b.lastPlayed ?? -1) - (a.lastPlayed ?? -1) || byName(a, b);
		case 'playtime':
			return (a, b) => b.playtimeSecs - a.playtimeSecs || byName(a, b);
		case 'added':
			return (a, b) => b.addedAt - a.addedAt || byName(a, b);
		default:
			return byName;
	}
}

class LibraryStore {
	games = $state<Game[]>([]);
	loaded = $state(false);
	loadError = $state<string | null>(null);
	selectedId = $state<string | null>(readStorage(SELECTED_KEY));
	query = $state('');
	sources = new SvelteSet<Source>();
	/** Show only games that need an update. */
	updatesOnly = $state(false);
	sort = $state<SortKey>((readStorage(SORT_KEY) as SortKey | null) ?? 'name');
	/** Games whose launch was requested and which are not running yet. */
	starting = new SvelteSet<string>();
	/** Games being closed right now. */
	stopping = new SvelteSet<string>();
	/** Games whose update request is in flight. */
	requestingUpdate = new SvelteSet<string>();
	/** Ticks once a minute so "Today"/"Yesterday" stay correct. */
	now = $state(Date.now());

	counts = $derived.by(() => {
		const c: Record<Source, number> = {
			steam: 0,
			epic: 0,
			battlenet: 0,
			riot: 0,
			ubisoft: 0,
			gog: 0,
			rockstar: 0,
			xbox: 0,
			standalone: 0
		};
		for (const g of this.games) c[g.source]++;
		return c;
	});

	/** Games whose launcher reports a pending or running update. */
	updateCount = $derived(this.games.filter(needsUpdate).length);

	/** Launcher chips or "Needs update" are narrowing the list (search not counted). */
	chipFiltering = $derived(this.sources.size > 0 || this.updatesOnly);

	filtering = $derived(this.chipFiltering || this.query.trim() !== '');

	visible = $derived.by(() => {
		const q = fold(this.query.trim());
		const sources = this.sources;
		const updatesOnly = this.updatesOnly;
		const list = this.games.filter(
			(g) =>
				(sources.size === 0 || sources.has(g.source)) &&
				(!updatesOnly || needsUpdate(g)) &&
				(q === '' || fold(g.name).includes(q))
		);
		return list.sort(compare(this.sort));
	});

	/** The five most recently played games, for the list view. */
	recent = $derived(
		this.games
			.filter((g) => g.lastPlayed != null)
			.sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))
			.slice(0, 5)
	);

	selected = $derived(this.visible.find((g) => g.id === this.selectedId) ?? null);

	#startTimers = new Map<string, ReturnType<typeof setTimeout>>();

	select(id: string | null) {
		this.selectedId = id;
		writeStorage(SELECTED_KEY, id);
	}

	setSort(sort: SortKey) {
		this.sort = sort;
		writeStorage(SORT_KEY, sort);
	}

	toggleSource(source: Source) {
		if (this.sources.has(source)) this.sources.delete(source);
		else this.sources.add(source);
	}

	showOnly(source: Source) {
		this.sources.clear();
		this.updatesOnly = false;
		this.sources.add(source);
	}

	/** Clears the launcher chips and "Needs update" (not the search). */
	showAll() {
		this.sources.clear();
		this.updatesOnly = false;
	}

	clearFilters() {
		this.showAll();
		this.query = '';
	}

	/** Keeps a valid selection when the visible list changes. */
	reconcileSelection() {
		const vis = this.visible;
		if (vis.length === 0) return;
		if (!vis.some((g) => g.id === this.selectedId)) this.select(vis[0].id);
	}

	/** Replaces the whole list; if the selected game vanished, selects its neighbour. */
	setGames(next: Game[]) {
		const before = this.visible;
		const idx = before.findIndex((g) => g.id === this.selectedId);
		this.games = next;
		if (this.selectedId && next.some((g) => g.id === this.selectedId)) return;
		const after = this.visible;
		if (after.length === 0) return;
		const pick = after[Math.min(Math.max(idx, 0), after.length - 1)];
		this.select(pick.id);
	}

	/** Replaces one game in place. */
	updateGame(game: Game) {
		const i = this.games.findIndex((g) => g.id === game.id);
		if (i >= 0) this.games[i] = game;
		if (game.running) this.#clearStarting(game.id);
	}

	async refresh(): Promise<void> {
		try {
			this.setGames(await api.getGames());
			this.loadError = null;
		} catch (e) {
			this.loadError = typeof e === 'string' ? e : 'Could not load the library';
			ui.error(e);
		} finally {
			this.loaded = true;
		}
	}

	/** Loads the library and subscribes to backend events. Returns a cleanup. */
	init(): () => void {
		let disposed = false;
		const unsubs: Array<() => void> = [];
		const keep = (p: Promise<() => void>) =>
			p.then((u) => (disposed ? u() : unsubs.push(u))).catch((e) => ui.error(e));
		keep(api.onGamesChanged(() => void this.refresh()));
		keep(api.onGameUpdated((g) => this.updateGame(g)));
		keep(api.onLaunchStatus((s) => this.#onLaunchStatus(s)));
		void this.refresh();
		void accounts.load();
		const tick = setInterval(() => (this.now = Date.now()), 60_000);
		return () => {
			disposed = true;
			clearInterval(tick);
			unsubs.forEach((u) => u());
		};
	}

	#clearStarting(id: string) {
		this.starting.delete(id);
		const t = this.#startTimers.get(id);
		if (t) clearTimeout(t);
		this.#startTimers.delete(id);
	}

	#armStartTimer(id: string, ms: number) {
		const old = this.#startTimers.get(id);
		if (old) clearTimeout(old);
		this.#startTimers.set(
			id,
			setTimeout(() => this.#clearStarting(id), ms)
		);
	}

	#onLaunchStatus(status: LaunchStatus) {
		switch (status.state) {
			case 'starting':
				if (status.message) ui.toast(status.message);
				break;
			case 'waiting':
				if (status.message) ui.toast(status.message, 'info', 12_000);
				break;
			case 'failed':
				this.#clearStarting(status.id);
				ui.toast(status.message ?? 'The game could not be started', 'error', 10_000);
				break;
			case 'done':
				// The launch command went through; the game should show up soon.
				if (this.starting.has(status.id)) this.#armStartTimer(status.id, STARTING_AFTER_DONE_MS);
				break;
			case 'cancelled':
				this.#clearStarting(status.id);
				break;
		}
	}

	/**
	 * Starts a game. When its launcher is signed in to the wrong account the
	 * game is not started and a dialog asks what to do; `force` skips that check.
	 */
	async play(game: Game, force = false): Promise<void> {
		if (game.running || this.starting.has(game.id)) return;
		this.starting.add(game.id);
		try {
			const outcome = await api.launchGame(game.id, force);
			if (outcome.kind === 'accountMismatch') {
				this.#clearStarting(game.id);
				ui.openDialog({ kind: 'account', game, outcome });
				return;
			}
			// Wait for the backend to report the game running, but never forever.
			this.#armStartTimer(game.id, STARTING_TIMEOUT_MS);
		} catch (e) {
			this.#clearStarting(game.id);
			ui.error(e);
		}
	}

	/**
	 * Gives up on a launch that hasn't produced a running game. The button
	 * goes back to Play at once; the backend stops waiting and nudging.
	 */
	async cancelLaunch(game: Game): Promise<void> {
		if (!this.starting.has(game.id)) return;
		this.#clearStarting(game.id);
		try {
			await api.cancelLaunch(game.id);
		} catch (e) {
			ui.error(e);
		}
	}

	/** Switches the launcher to the game's account, then starts the game. */
	async switchAndPlay(game: Game): Promise<boolean> {
		if (this.starting.has(game.id)) return false;
		this.starting.add(game.id);
		try {
			await api.switchAccountAndLaunch(game.id);
			this.#armStartTimer(game.id, STARTING_TIMEOUT_MS);
			void accounts.load();
			return true;
		} catch (e) {
			this.#clearStarting(game.id);
			ui.error(e);
			return false;
		}
	}

	/** Asks the launcher to update a game. The game's updateState follows through onGameUpdated. */
	async update(game: Game): Promise<void> {
		if (this.requestingUpdate.has(game.id)) return;
		this.requestingUpdate.add(game.id);
		try {
			await api.updateGame(game.id);
		} catch (e) {
			ui.error(e);
		} finally {
			this.requestingUpdate.delete(game.id);
		}
	}

	/** What the primary button does for a game: play, update, or nothing (busy). */
	primaryAction(game: Game): 'play' | 'update' | 'updating' | 'starting' | 'running' {
		if (game.running) return 'running';
		if (this.starting.has(game.id)) return 'starting';
		if (game.updateState === 'updating' || this.requestingUpdate.has(game.id)) return 'updating';
		if (game.updateState === 'available' && canUpdate(game)) return 'update';
		return 'play';
	}

	/** Enter / double-click: update when that's what the game needs, otherwise play. */
	playOrUpdate(game: Game): void {
		const a = this.primaryAction(game);
		if (a === 'update') void this.update(game);
		else if (a === 'play') void this.play(game);
	}

	/** Closes a running game. Resolves true when the request went through. */
	async stop(game: Game): Promise<boolean> {
		if (this.stopping.has(game.id)) return false;
		this.stopping.add(game.id);
		try {
			const outcome = await api.stopGame(game.id);
			if (outcome === 'forced') ui.toast(`${game.name} didn't close by itself, so Gleam ended it`);
			else if (outcome === 'closed') ui.toast(`Closed ${game.name}`);
			return true;
		} catch (e) {
			ui.error(e);
			return false;
		} finally {
			this.stopping.delete(game.id);
		}
	}
}

export const library = new LibraryStore();
