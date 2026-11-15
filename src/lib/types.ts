// Mirrors src-tauri/crates/gleam-core/src/lib.rs and the command payloads in
// src-tauri/src/commands.rs. Keep the two in sync.

export type Source = 'steam' | 'epic' | 'battlenet' | 'riot' | 'standalone';

/** Sources that have an importable library. */
export const LIBRARY_SOURCES: Source[] = ['steam', 'epic', 'battlenet', 'riot'];

export const SOURCE_NAMES: Record<Source, string> = {
	steam: 'Steam',
	epic: 'Epic Games',
	battlenet: 'Battle.net',
	riot: 'Riot Games',
	standalone: 'Standalone'
};

export type LaunchSpec =
	| { kind: 'url'; url: string }
	| { kind: 'exe'; path: string; args: string[]; cwd: string | null };

export interface ArtHints {
	hero: string | null;
	cover: string | null;
	icon: string | null;
	steamAppId: number | null;
}

/** A game found by a scan that is not (necessarily) in the library yet. */
export interface DetectedGame {
	source: Source;
	sourceId: string;
	name: string;
	installDir: string;
	exePath: string | null;
	launch: LaunchSpec;
	uninstall: LaunchSpec | null;
	art: ArtHints;
	importedPlaytimeSecs: number | null;
	importedLastPlayed: number | null;
}

/** A game in the library. */
export interface Game {
	id: string;
	name: string;
	source: Source;
	sourceId: string;
	installDir: string | null;
	exePath: string | null;
	launch: LaunchSpec;
	/** Null when Gleam knows no uninstaller for the game. */
	uninstall: LaunchSpec | null;
	/** Absolute file path of the splash art (custom art already applied), or null. */
	heroArt: string | null;
	coverArt: string | null;
	/** Absolute file path of a small square icon, or null. */
	icon: string | null;
	hasCustomArt: boolean;
	playtimeSecs: number;
	/** Unix timestamp in seconds, or null if never played. */
	lastPlayed: number | null;
	/** Unix timestamp in seconds. */
	addedAt: number;
	/** True while one of the game's processes is running. */
	running: boolean;
}

export interface SourceStatus {
	source: Source;
	installed: boolean;
	clientPath: string | null;
	detail: string | null;
}

export interface ImportResult {
	source: Source;
	/** Games the launcher reports as installed. */
	found: number;
	/** How many of those were new to the library. */
	added: number;
	error: string | null;
}

export interface Candidate {
	game: DetectedGame;
	inLibrary: boolean;
}

export interface Settings {
	/** Allow downloading artwork from Steam's public CDN / store search. */
	onlineArt: boolean;
	/** Folders, on any drive, that are scanned for standalone games. */
	scanFolders: string[];
}
