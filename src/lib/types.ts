// Mirrors src-tauri/crates/gleam-core/src/lib.rs and the command payloads in
// src-tauri/src/commands.rs. Keep the two in sync.

export type Source =
	| 'steam'
	| 'epic'
	| 'battlenet'
	| 'riot'
	| 'ubisoft'
	| 'gog'
	| 'rockstar'
	| 'xbox'
	| 'standalone';

/** Sources that have an importable library. */
export const LIBRARY_SOURCES: Source[] = ['steam', 'epic', 'battlenet', 'riot', 'ubisoft', 'gog', 'rockstar', 'xbox'];

export const SOURCE_NAMES: Record<Source, string> = {
	steam: 'Steam',
	epic: 'Epic Games',
	battlenet: 'Battle.net',
	riot: 'Riot Games',
	ubisoft: 'Ubisoft Connect',
	gog: 'GOG',
	rockstar: 'Rockstar Games',
	xbox: 'Xbox',
	standalone: 'Standalone'
};

/**
 * Whether the installed copy is current, according to the launcher's own
 * local records. `unknown` when the launcher keeps no readable record.
 */
export type UpdateState = 'unknown' | 'current' | 'available' | 'updating';

/** An account a launcher knows about on this PC. Never includes a password. */
export interface LauncherAccount {
	source: Source;
	/** Stable id within the launcher (Steam: the 64-bit SteamID). */
	id: string;
	/** Sign-in name. */
	login: string;
	/** Profile name. */
	displayName: string;
	/** The launcher holds a remembered session, so Gleam can switch to it. */
	remembered: boolean;
	/** Signed in now (or the one the launcher signs in as when it starts). */
	active: boolean;
}

/** Result of asking to play a game. */
export type LaunchOutcome =
	| { kind: 'started' }
	| {
			kind: 'accountMismatch';
			/** The account the game belongs to; null if the launcher no longer lists it. */
			expected: LauncherAccount | null;
			active: LauncherAccount;
			/** Gleam can switch to `expected` without a password. */
			canSwitch: boolean;
	  };

/** Progress of a launch that Gleam is seeing through. */
export interface LaunchStatus {
	id: string;
	state: 'starting' | 'waiting' | 'failed' | 'done' | 'cancelled';
	message: string | null;
}

/** How a stop request ended. */
export type StopOutcome = 'notrunning' | 'closed' | 'forced';

/** What an Epic playtime import changed. */
export interface EpicImport {
	/** Games Epic has playtime for on the account, installed or not. */
	onAccount: number;
	/** Library games that were matched. */
	games: Array<{
		id: string;
		name: string;
		/** Total playtime Epic has on record, in seconds. */
		epicSecs: number;
		/** How much of that was new to Gleam (0 when Gleam already had more). */
		addedSecs: number;
	}>;
	/** Entries Epic returned that match no game in the library, longest first. */
	unmatched: Array<{
		/** Epic's own id for the game. */
		epicId: string;
		epicSecs: number;
	}>;
}

export interface UpdateInfo {
	currentVersion: string;
	version: string;
	/** Release notes (Markdown), when the release has them. */
	notes: string | null;
}

export interface UpdateProgress {
	downloaded: number;
	total: number | null;
}

export type LaunchSpec =
	| { kind: 'url'; url: string }
	| { kind: 'exe'; path: string; args: string[]; cwd: string | null };

/** Where a game's logo is pinned over its splash art (the five places Steam uses). */
export type LogoPosition = 'bottomLeft' | 'upperLeft' | 'centerCenter' | 'upperCenter' | 'bottomCenter';

/**
 * The logo sits in a box of widthPct by heightPct percent of the splash
 * region, pinned at `position`, and is fitted inside that box.
 */
export interface LogoLayout {
	position: LogoPosition;
	/** 1 to 100. */
	widthPct: number;
	/** 1 to 100. */
	heightPct: number;
}

export const DEFAULT_LOGO_LAYOUT: LogoLayout = { position: 'bottomLeft', widthPct: 50, heightPct: 50 };

export interface ArtHints {
	hero: string | null;
	cover: string | null;
	icon: string | null;
	steamAppId: number | null;
	logo?: string | null;
	logoLayout?: LogoLayout | null;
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
	updateState: UpdateState;
	accountId: string | null;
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
	/** Absolute file path of the portrait cover (2:3), custom cover already applied, or null. */
	coverArt: string | null;
	/** Absolute file path of a small square icon, or null. */
	icon: string | null;
	hasCustomArt: boolean;
	/** True when `coverArt` is an image the user picked rather than one Gleam found. */
	hasCustomCover: boolean;
	/** Absolute file path of the logo drawn over the splash art (custom logo already applied), or null. */
	logoArt: string | null;
	hasCustomLogo: boolean;
	/** Where the logo sits: the user's choice, else the launcher's, else the default. */
	logoLayout: LogoLayout;
	/** True when `logoLayout` was set by the user. */
	hasCustomLogoLayout: boolean;
	playtimeSecs: number;
	/** Unix timestamp in seconds, or null if never played. */
	lastPlayed: number | null;
	/** Unix timestamp in seconds. */
	addedAt: number;
	/** True while one of the game's processes is running. */
	running: boolean;
	updateState: UpdateState;
	/** The launcher account this game should be played on (LauncherAccount.id), if known. */
	accountId: string | null;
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
	/** Minimise the store client's windows once a game is running. */
	minimiseLaunchers: boolean;
	/** Check the signed-in launcher account before launching. */
	checkAccount: boolean;
}
