// The single doorway between the UI and the Rust backend.
//
// Inside the Tauri webview every call goes to a command in
// src-tauri/src/commands.rs. In a plain browser (vite dev without Tauri) the
// same interface is served by ./mock so the UI can be developed and previewed.

import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { mockApi } from './mock';
import type { Candidate, DetectedGame, Game, ImportResult, Settings, Source, SourceStatus } from './types';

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
	launchGame(id: string): Promise<void>;
	/** Opens the game's install folder in Explorer. */
	openGameFolder(id: string): Promise<void>;
	/** Runs the game's own uninstaller. Rejects if none is known. */
	uninstallGame(id: string): Promise<void>;
	/** Uses a copy of the image at imagePath as the game's splash art. */
	setCustomArt(id: string, imagePath: string): Promise<Game>;
	/** Goes back to the automatic splash art. */
	resetArt(id: string): Promise<Game>;
	renameGame(id: string, name: string): Promise<Game>;
	setExecutable(id: string, exePath: string): Promise<Game>;
	/** Removes the entry from Gleam only; the game's files are not touched. */
	removeGame(id: string): Promise<void>;
	getSettings(): Promise<Settings>;
	setSettings(settings: Settings): Promise<Settings>;

	/** Fires when games were added or removed: refetch with getGames(). */
	onGamesChanged(handler: () => void): Promise<() => void>;
	/** Fires when one game changed (art, playtime, running state). */
	onGameUpdated(handler: (game: Game) => void): Promise<() => void>;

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
	launchGame: (id) => invoke('launch_game', { id }),
	openGameFolder: (id) => invoke('open_game_folder', { id }),
	uninstallGame: (id) => invoke('uninstall_game', { id }),
	setCustomArt: (id, imagePath) => invoke('set_custom_art', { id, imagePath }),
	resetArt: (id) => invoke('reset_art', { id }),
	renameGame: (id, name) => invoke('rename_game', { id, name }),
	setExecutable: (id, exePath) => invoke('set_executable', { id, exePath }),
	removeGame: (id) => invoke('remove_game', { id }),
	getSettings: () => invoke('get_settings'),
	setSettings: (settings) => invoke('set_settings', { settings }),

	onGamesChanged: (handler) => listen('games-changed', () => handler()),
	onGameUpdated: (handler) => listen<Game>('game-updated', (event) => handler(event.payload)),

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

/**
 * Turns an art path from a Game into something an <img> can load.
 * Backend paths are absolute file paths; the mock uses ordinary URLs.
 */
export function artUrl(path: string | null | undefined): string | null {
	if (!path) return null;
	if (/^(https?:|data:|blob:|\/)/.test(path)) return path;
	return inApp ? convertFileSrc(path) : null;
}
