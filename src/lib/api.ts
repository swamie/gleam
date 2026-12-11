// The single doorway between the UI and the Rust backend.
//
// Inside the Tauri webview every call goes to a command in
// src-tauri/src/commands.rs. In a plain browser (vite dev without Tauri) the
// same interface is served by ./mock so the UI can be developed and previewed.

import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { mockApi } from './mock';
import type {
	Candidate,
	DetectedGame,
	EpicImport,
	Game,
	ImportResult,
	LauncherAccount,
	LaunchOutcome,
	LaunchStatus,
	Settings,
	Source,
	SourceStatus,
	StopOutcome,
	UpdateInfo,
	UpdateProgress,
	LogoLayout
} from './types';

export interface Api {
	getGames(): Promise<Game[]>;
	/** Which launchers are installed on this PC. */
	detectSources(): Promise<SourceStatus[]>;
	/** Imports every installed game of the given launchers into the library. */
	importSources(sources: Source[]): Promise<ImportResult[]>;
	/** Lists standalone games found directly under a folder, without adding them. */
	scanFolder(path: string): Promise<Candidate[]>;
	/** Adds games returned by scanFolder. */
	addDetected(games: DetectedGame[]): Promise<Game[]>;
	/** Adds one executable picked by hand. */
	addStandalone(exePath: string): Promise<Game>;
	/**
	 * Starts a game. Resolves at once; progress follows through onLaunchStatus
	 * and the game's `running` flag. Unless `force` is true, a game whose
	 * launcher is signed in to the wrong account is NOT started and the
	 * mismatch is returned instead.
	 */
	launchGame(id: string, force?: boolean): Promise<LaunchOutcome>;
	/**
	 * Gives up on a launch that hasn't produced a running game: Gleam stops
	 * waiting and stops nudging the launcher. Nothing already opened is closed.
	 */
	cancelLaunch(id: string): Promise<void>;
	/**
	 * Asks the game's launcher to update it, without starting the game.
	 * Steam starts the update by itself; other launchers are opened on the
	 * game, where their own Update button is. Resolves once the request is
	 * sent; the game's `updateState` then moves to `updating` and finally
	 * `current` through onGameUpdated / onGamesChanged. Rejects for launchers
	 * Gleam cannot ask (see `canUpdate`).
	 */
	updateGame(id: string): Promise<void>;
	/** Switches Steam to the game's account (no password involved), then starts the game. */
	switchAccountAndLaunch(id: string): Promise<void>;
	/** Switches a launcher to another remembered account and starts it again. */
	switchAccount(source: Source, accountId: string): Promise<void>;
	/** The accounts a launcher has on this PC (empty when it keeps no readable list). */
	listAccounts(source: Source): Promise<LauncherAccount[]>;
	/** Sets the account a game should be played on; null follows the launcher's record again. */
	setGameAccount(id: string, accountId: string | null): Promise<Game>;
	/** Closes a running game: asks it to close, then ends it after ten seconds. */
	stopGame(id: string): Promise<StopOutcome>;
	/** Re-reads the launchers' records (pending updates, accounts) now. */
	refreshLibrary(): Promise<void>;
	/** Opens Epic's sign-in page in the user's own browser. */
	openEpicSignIn(): Promise<void>;
	/**
	 * One-time import of the playtime Epic has on record. `pasted` is the
	 * single-use code (or the whole text) Epic showed after signing in.
	 * Nothing about the sign-in is stored.
	 */
	importEpicPlaytime(pasted: string): Promise<EpicImport>;
	/** Opens the game's install folder in Explorer. */
	openGameFolder(id: string): Promise<void>;
	/** Runs the game's own uninstaller. Rejects if none is known. */
	uninstallGame(id: string): Promise<void>;
	/** Uses a copy of the image at imagePath as the game's splash art. */
	setCustomArt(id: string, imagePath: string): Promise<Game>;
	/** Goes back to the automatic splash art. */
	resetArt(id: string): Promise<Game>;
	/** Uses a copy of the image at imagePath as the game's cover (the portrait tile in the grid). */
	setCustomCover(id: string, imagePath: string): Promise<Game>;
	/** Goes back to the automatic cover. */
	resetCover(id: string): Promise<Game>;
	/** Uses a copy of the image at imagePath as the logo drawn over the splash art. */
	setCustomLogo(id: string, imagePath: string): Promise<Game>;
	/** Goes back to the logo Gleam found (or none). */
	resetLogo(id: string): Promise<Game>;
	/** Sets where the logo sits and how large it may be; null goes back to the launcher's own position. */
	setLogoLayout(id: string, layout: LogoLayout | null): Promise<Game>;
	/**
	 * Looks for the game's artwork again (launcher files first, then official
	 * online sources if allowed). Resolves at once; anything found arrives
	 * through onGameUpdated.
	 */
	refetchArt(id: string): Promise<void>;
	renameGame(id: string, name: string): Promise<Game>;
	setExecutable(id: string, exePath: string): Promise<Game>;
	/** Removes the entry from Gleam only; the game's files are not touched. */
	removeGame(id: string): Promise<void>;
	getSettings(): Promise<Settings>;
	setSettings(settings: Settings): Promise<Settings>;

	appVersion(): Promise<string>;
	/** Asks GitHub for a newer Gleam release. Null means up to date. */
	checkUpdate(): Promise<UpdateInfo | null>;
	/** Downloads, verifies and installs the newest release; Gleam then restarts. */
	installUpdate(): Promise<void>;

	/** Fires when games were added or removed: refetch with getGames(). */
	onGamesChanged(handler: () => void): Promise<() => void>;
	/** Fires when one game changed (art, playtime, running state). */
	onGameUpdated(handler: (game: Game) => void): Promise<() => void>;
	/** Fires while a launch is being seen through (client starting, waiting, failed). */
	onLaunchStatus(handler: (status: LaunchStatus) => void): Promise<() => void>;
	/** Fires while an update downloads. */
	onUpdateProgress(handler: (progress: UpdateProgress) => void): Promise<() => void>;

	/** Native file pickers. Resolve to null when the user cancels. */
	pickExecutable(): Promise<string | null>;
	pickImage(): Promise<string | null>;
	pickFolder(): Promise<string | null>;
}

const tauriApi: Api = {
	getGames: () => invoke('get_games'),
	detectSources: () => invoke('detect_sources'),
	importSources: (sources) => invoke('import_sources', { sources }),
	scanFolder: (path) => invoke('scan_folder', { path }),
	addDetected: (games) => invoke('add_detected', { games }),
	addStandalone: (exePath) => invoke('add_standalone', { exePath }),
	launchGame: (id, force) => invoke('launch_game', { id, force: force ?? false }),
	cancelLaunch: (id) => invoke('cancel_launch', { id }),
	updateGame: (id) => invoke('update_game', { id }),
	switchAccountAndLaunch: (id) => invoke('switch_account_and_launch', { id }),
	switchAccount: (source, accountId) => invoke('switch_account', { source, accountId }),
	listAccounts: (source) => invoke('list_accounts', { source }),
	setGameAccount: (id, accountId) => invoke('set_game_account', { id, accountId }),
	stopGame: (id) => invoke('stop_game', { id }),
	refreshLibrary: () => invoke('refresh_library'),
	openEpicSignIn: () => invoke('open_epic_sign_in'),
	importEpicPlaytime: (pasted) => invoke('import_epic_playtime', { pasted }),
	openGameFolder: (id) => invoke('open_game_folder', { id }),
	uninstallGame: (id) => invoke('uninstall_game', { id }),
	setCustomArt: (id, imagePath) => invoke('set_custom_art', { id, imagePath }),
	resetArt: (id) => invoke('reset_art', { id }),
	setCustomCover: (id, imagePath) => invoke('set_custom_cover', { id, imagePath }),
	resetCover: (id) => invoke('reset_cover', { id }),
	setCustomLogo: (id, imagePath) => invoke('set_custom_logo', { id, imagePath }),
	resetLogo: (id) => invoke('reset_logo', { id }),
	setLogoLayout: (id, layout) => invoke('set_logo_layout', { id, layout }),
	refetchArt: (id) => invoke('refetch_art', { id }),
	renameGame: (id, name) => invoke('rename_game', { id, name }),
	setExecutable: (id, exePath) => invoke('set_executable', { id, exePath }),
	removeGame: (id) => invoke('remove_game', { id }),
	getSettings: () => invoke('get_settings'),
	setSettings: (settings) => invoke('set_settings', { settings }),
	appVersion: () => invoke('app_version'),
	checkUpdate: () => invoke('check_update'),
	installUpdate: () => invoke('install_update'),

	onGamesChanged: (handler) => listen('games-changed', () => handler()),
	onGameUpdated: (handler) => listen<Game>('game-updated', (event) => handler(event.payload)),
	onLaunchStatus: (handler) => listen<LaunchStatus>('launch-status', (event) => handler(event.payload)),
	onUpdateProgress: (handler) => listen<UpdateProgress>('update-progress', (event) => handler(event.payload)),

	pickExecutable: async () => {
		const picked = await open({
			title: 'Choose a game executable',
			multiple: false,
			filters: [{ name: 'Programs', extensions: ['exe', 'bat', 'cmd', 'lnk'] }]
		});
		return typeof picked === 'string' ? picked : null;
	},
	pickImage: async () => {
		const picked = await open({
			title: 'Choose splash art',
			multiple: false,
			filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp', 'avif'] }]
		});
		return typeof picked === 'string' ? picked : null;
	},
	pickFolder: async () => {
		const picked = await open({ title: 'Choose a folder', directory: true, multiple: false });
		return typeof picked === 'string' ? picked : null;
	}
};

/** True when running inside the Gleam desktop app rather than a browser tab. */
export const inApp = isTauri();

export const api: Api = inApp ? tauriApi : mockApi;

/** Launchers Gleam can ask to update a game (see Api.updateGame). */
export function canUpdate(game: Game): boolean {
	return game.source === 'steam' || game.source === 'battlenet';
}

/**
 * Turns an art path from a Game into something an <img> can load.
 * Backend paths are absolute file paths; the mock uses ordinary URLs.
 */
export function artUrl(path: string | null | undefined): string | null {
	if (!path) return null;
	if (/^(https?:|data:|blob:|\/)/.test(path)) return path;
	return inApp ? convertFileSrc(path) : null;
}
