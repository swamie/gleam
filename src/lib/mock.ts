// In-browser stand-in for the Rust backend, used when the UI runs outside
// Tauri (plain `npm run dev`). It is stateful so every screen can be tried:
// launching ticks playtime, imports and scans add games, and changes fire the
// same events the real backend does.
//
// Add `?empty` to the URL to start with an empty library (first-run state).

import type { Api } from './api';
import type {
	Candidate,
	DetectedGame,
	Game,
	ImportResult,
	LauncherAccount,
	LaunchSpec,
	LaunchStatus,
	Settings,
	Source,
	SourceStatus,
	UpdateProgress,
	UpdateState,
	LogoLayout
} from './types';
import { DEFAULT_LOGO_LAYOUT } from './types';
import { hashString } from './art';
import { mockCover, mockHero, mockIcon, mockLogo } from './mockArt';

const DAY = 86_400;

/** Fake Steam accounts: two remembered, one that needs a sign-in. */
const MOCK_ACCOUNTS: LauncherAccount[] = [
	{ source: 'steam', id: '76561190000000001', login: 'main_account', displayName: 'Main', remembered: true, active: true },
	{ source: 'steam', id: '76561190000000002', login: 'second_account', displayName: 'Second', remembered: true, active: false },
	{ source: 'steam', id: '76561190000000003', login: 'old_account', displayName: 'Old one', remembered: false, active: false }
];
const nowSecs = () => Math.floor(Date.now() / 1000);
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
// JSON round-trip, like the real IPC boundary (also strips Svelte state proxies).
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

interface Seed {
	name: string;
	source: Source;
	/** Hours played */
	hours: number;
	/** Days since last played; null = never */
	lastDays: number | null;
	/** Days since added */
	addedDays: number;
	hero: boolean | 'broken';
	/** Portrait cover; defaults to true. */
	cover?: boolean | 'broken';
	icon: boolean;
	uninstall: boolean;
	/** false: only appears after "Import from launchers" */
	start?: boolean;
	exe?: string;
	/** Overrides the hash-based update state. */
	update?: UpdateState;
}

const SEEDS: Seed[] = [
	{ name: 'Hades II', source: 'steam', hours: 27.77, lastDays: 0, addedDays: 40, hero: true, icon: true, uninstall: true },
	{ name: "Baldur's Gate 3", source: 'steam', hours: 212.4, lastDays: 1, addedDays: 300, hero: true, icon: true, uninstall: true },
	{ name: 'Stardew Valley', source: 'steam', hours: 96.1, lastDays: 3, addedDays: 520, hero: true, icon: true, uninstall: true },
	{ name: 'Hollow Knight', source: 'steam', hours: 41.5, lastDays: 18, addedDays: 610, hero: true, icon: true, uninstall: true },
	{ name: 'Disco Elysium – The Final Cut', source: 'steam', hours: 33.2, lastDays: 95, addedDays: 400, hero: true, icon: false, uninstall: true },
	{ name: 'Outer Wilds', source: 'steam', hours: 0, lastDays: null, addedDays: 2, hero: true, icon: true, uninstall: true },
	{ name: 'Celeste', source: 'steam', hours: 12.9, lastDays: 220, addedDays: 700, hero: 'broken', icon: true, uninstall: true },
	{ name: 'Elden Ring', source: 'steam', hours: 154.3, lastDays: 6, addedDays: 180, hero: true, icon: true, uninstall: true, update: 'updating' },
	{ name: 'Alan Wake 2', source: 'epic', hours: 19.4, lastDays: 12, addedDays: 90, hero: true, icon: true, uninstall: true },
	{ name: 'Fortnite', source: 'epic', hours: 8.3, lastDays: 2, addedDays: 60, hero: false, cover: false, icon: true, uninstall: true },
	{ name: 'Death Stranding Director’s Cut', source: 'epic', hours: 0.4, lastDays: 31, addedDays: 31, hero: true, icon: false, uninstall: true },
	{ name: 'Control Ultimate Edition', source: 'epic', hours: 0, lastDays: null, addedDays: 14, hero: false, cover: false, icon: false, uninstall: true },
	{ name: 'Diablo IV', source: 'battlenet', hours: 64.0, lastDays: 4, addedDays: 250, hero: true, icon: true, uninstall: true },
	{ name: 'Overwatch 2', source: 'battlenet', hours: 120.7, lastDays: 0, addedDays: 330, hero: false, icon: false, uninstall: true },
	{ name: 'StarCraft II', source: 'battlenet', hours: 2.2, lastDays: 400, addedDays: 800, hero: false, cover: false, icon: true, uninstall: true },
	{ name: 'Valorant', source: 'riot', hours: 88.8, lastDays: 1, addedDays: 150, hero: false, cover: false, icon: true, uninstall: false },
	{ name: 'League of Legends', source: 'riot', hours: 503.5, lastDays: 9, addedDays: 900, hero: false, icon: false, uninstall: true },
	{ name: 'Cave Story+', source: 'standalone', hours: 6.1, lastDays: 45, addedDays: 120, hero: false, cover: false, icon: false, uninstall: false, exe: 'D:\\Games\\Cave Story+\\CaveStory+.exe' },
	{ name: 'Dwarf Fortress', source: 'standalone', hours: 71.0, lastDays: 23, addedDays: 210, hero: false, cover: 'broken', icon: false, uninstall: true, exe: 'D:\\Games\\Dwarf Fortress\\Dwarf Fortress.exe' },
	{ name: 'A Very Long Standalone Game Title That Will Certainly Need Truncating', source: 'standalone', hours: 0.05, lastDays: 60, addedDays: 61, hero: false, cover: false, icon: false, uninstall: false, exe: 'E:\\Indie\\Long Title\\game.exe' },
	// Only appear after importing:
	{ name: 'Slay the Spire', source: 'steam', hours: 140, lastDays: 70, addedDays: 0, hero: true, icon: true, uninstall: true, start: false },
	{ name: 'Terraria', source: 'steam', hours: 55, lastDays: 300, addedDays: 0, hero: true, icon: true, uninstall: true, start: false },
	{ name: 'Rocket League', source: 'epic', hours: 0, lastDays: null, addedDays: 0, hero: false, icon: false, uninstall: true, start: false },
	{ name: 'World of Warcraft', source: 'battlenet', hours: 0, lastDays: null, addedDays: 0, hero: true, icon: true, uninstall: true, start: false }
];

const STEAM_ROOT = 'C:\\Program Files (x86)\\Steam\\steamapps\\common';
const EPIC_ROOT = 'C:\\Program Files\\Epic Games';
const BNET_ROOT = 'C:\\Program Files (x86)';
const RIOT_ROOT = 'C:\\Riot Games';

function slug(name: string) {
	return name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
}
function folderName(name: string) {
	return name.replace(/[:'’]/g, '').replace(/\s+–\s+/g, ' ');
}

function detectedFromSeed(s: Seed): DetectedGame {
	const h = hashString(s.name);
	const sourceId = s.source === 'steam' ? String(200000 + (h % 1800000)) : slug(s.name);
	const dir =
		s.source === 'steam'
			? `${STEAM_ROOT}\\${folderName(s.name)}`
			: s.source === 'epic'
				? `${EPIC_ROOT}\\${folderName(s.name).replace(/\s/g, '')}`
				: s.source === 'battlenet'
					? `${BNET_ROOT}\\${folderName(s.name)}`
					: s.source === 'riot'
						? `${RIOT_ROOT}\\${folderName(s.name)}`
						: (s.exe ?? 'D:\\Games\\Game\\game.exe').replace(/\\[^\\]+$/, '');
	const exePath =
		s.source === 'standalone'
			? (s.exe ?? null)
			: s.source === 'battlenet' || s.source === 'riot' || h % 3 !== 0
				? `${dir}\\${folderName(s.name).replace(/\s/g, '')}.exe`
				: null;
	const launch: LaunchSpec =
		s.source === 'steam'
			? { kind: 'url', url: `steam://rungameid/${sourceId}` }
			: s.source === 'epic'
				? { kind: 'url', url: `com.epicgames.launcher://apps/${sourceId}?action=launch&silent=true` }
				: s.source === 'battlenet'
					? { kind: 'url', url: `battlenet://${sourceId}` }
					: s.source === 'riot'
						? { kind: 'exe', path: `${RIOT_ROOT}\\Riot Client\\RiotClientServices.exe`, args: [`--launch-product=${sourceId}`, '--launch-patchline=live'], cwd: null }
						: { kind: 'exe', path: exePath ?? '', args: [], cwd: dir };
	let uninstall: LaunchSpec | null = null;
	if (s.uninstall) {
		uninstall =
			s.source === 'steam'
				? { kind: 'url', url: `steam://uninstall/${sourceId}` }
				: s.source === 'epic'
					? { kind: 'url', url: `com.epicgames.launcher://store/uninstall/${sourceId}` }
					: { kind: 'exe', path: `${dir}\\Uninstall.exe`, args: [], cwd: dir };
	}
	return {
		source: s.source,
		sourceId,
		name: s.name,
		installDir: dir,
		exePath,
		launch,
		uninstall,
		art: {
			hero: s.hero === 'broken' ? '/mock/missing-hero.jpg' : s.hero ? mockHero(h) : null,
			cover: s.cover === 'broken' ? '/mock/missing-cover.jpg' : s.cover === false ? null : mockCover(h, s.name),
			icon: s.icon ? mockIcon(h) : null,
			steamAppId: s.source === 'steam' ? Number(sourceId) : null,
			// Steam games with splash art come with a logo, placed where Steam puts it.
			logo: s.source === 'steam' && s.hero && s.hero !== 'broken' ? mockLogo(s.name) : null,
			logoLayout:
				s.source === 'steam'
					? {
							position: (['bottomLeft', 'bottomLeft', 'centerCenter', 'bottomCenter', 'upperCenter'] as const)[h % 5],
							widthPct: 50,
							heightPct: 50 + (h % 3) * 25
						}
					: null
		},
		importedPlaytimeSecs: Math.round(s.hours * 3600),
		importedLastPlayed: s.lastDays == null ? null : nowSecs() - s.lastDays * DAY - (h % 7200),
		// A few Steam games need an update or belong to the second account.
		updateState: s.update ?? (s.source !== 'steam' ? 'unknown' : h % 4 === 0 ? 'available' : 'current'),
		accountId: s.source === 'steam' ? (h % 3 === 0 ? MOCK_ACCOUNTS[1].id : MOCK_ACCOUNTS[0].id) : null
	};
}

let nextId = 1;
const MOCK_VERSION = '0.1.1';
let mockUpdateInstalled = false;
const originalHero = new Map<string, string | null>();
const originalCover = new Map<string, string | null>();
const originalLogo = new Map<string, string | null>();
const originalLogoLayout = new Map<string, LogoLayout>();

function toGame(d: DetectedGame, addedAt = nowSecs()): Game {
	const id = `g${nextId++}`;
	originalHero.set(id, d.art.hero);
	originalCover.set(id, d.art.cover);
	originalLogo.set(id, d.art.logo ?? null);
	originalLogoLayout.set(id, d.art.logoLayout ?? DEFAULT_LOGO_LAYOUT);
	return {
		id,
		name: d.name,
		source: d.source,
		sourceId: d.sourceId,
		installDir: d.installDir || null,
		exePath: d.exePath,
		launch: d.launch,
		uninstall: d.uninstall,
		heroArt: d.art.hero,
		coverArt: d.art.cover,
		icon: d.art.icon,
		hasCustomArt: false,
		hasCustomCover: false,
		logoArt: d.art.logo ?? null,
		hasCustomLogo: false,
		logoLayout: d.art.logoLayout ?? DEFAULT_LOGO_LAYOUT,
		hasCustomLogoLayout: false,
		playtimeSecs: d.importedPlaytimeSecs ?? 0,
		lastPlayed: d.importedLastPlayed,
		addedAt,
		running: false,
		updateState: d.updateState,
		accountId: d.accountId
	};
}

const startEmpty = typeof location !== 'undefined' && new URLSearchParams(location.search).has('empty');

let games: Game[] = startEmpty
	? []
	: SEEDS.filter((s) => s.start !== false).map((s) => toGame(detectedFromSeed(s), nowSecs() - s.addedDays * DAY));
// Unknown install location for one game, to show that state.
if (!startEmpty) {
	const ow = games.find((g) => g.name === 'Fortnite');
	if (ow) ow.installDir = null;
}

let settings: Settings = { onlineArt: true, scanFolders: ['D:\\Games'], minimiseLaunchers: true, checkAccount: true };
let battlenetFailedOnce = false;

const changedHandlers = new Set<() => void>();
const updatedHandlers = new Set<(g: Game) => void>();
const fireChanged = () => changedHandlers.forEach((h) => h());
const fireUpdated = (g: Game) => updatedHandlers.forEach((h) => h(clone(g)));
const launchHandlers = new Set<(s: LaunchStatus) => void>();
const progressHandlers = new Set<(p: UpdateProgress) => void>();
const fireLaunch = (s: LaunchStatus) => launchHandlers.forEach((h) => h(clone(s)));

function find(id: string): Game {
	const g = games.find((x) => x.id === id);
	if (!g) throw 'That game is no longer in the library';
	return g;
}

function sameDetected(g: Game, d: DetectedGame) {
	return g.source === d.source && g.sourceId === d.sourceId;
}

// --- Fake file pickers -----------------------------------------------------

const EXE_PICKS = [
	'D:\\Games\\Tunic\\Tunic.exe',
	'E:\\Indie\\Balatro\\Balatro.exe',
	'D:\\Games\\Cave Story+\\CaveStory+.exe',
	'D:\\Games\\Hollow Knight Silksong\\Hollow Knight Silksong.exe',
	'F:\\Archive\\Old Games\\Quake\\quake.exe'
];
const FOLDER_PICKS = ['E:\\Indie', 'F:\\Archive\\Old Games', 'D:\\Games', 'G:\\Offline drive'];
let exePick = 0;
let folderPick = 0;
let imagePick = 0;

const SCAN_POOL: Record<string, Array<[string, string]>> = {
	'd:\\games': [
		['Cave Story+', 'CaveStory+.exe'],
		['Dwarf Fortress', 'Dwarf Fortress.exe'],
		['Tunic', 'Tunic.exe'],
		['Noita', 'noita.exe'],
		['Hollow Knight Silksong', 'Hollow Knight Silksong.exe']
	],
	'e:\\indie': [
		['Balatro', 'Balatro.exe'],
		['Inscryption', 'Inscryption.exe'],
		['Return of the Obra Dinn', 'ObraDinn.exe']
	],
	'f:\\archive\\old games': [
		['Quake', 'quake.exe'],
		['Deus Ex', 'System\\DeusEx.exe'],
		['Thief Gold', 'THIEF.EXE'],
		['Heroes of Might and Magic III', 'Heroes3.exe']
	]
};

function scanResults(path: string): Candidate[] {
	const key = path.replace(/[\\/]+$/, '').toLowerCase();
	const pool = SCAN_POOL[key] ?? [];
	return pool.map(([name, exe]) => {
		const dir = `${path.replace(/[\\/]+$/, '')}\\${name}`;
		const exePath = `${dir}\\${exe}`;
		const game: DetectedGame = {
			source: 'standalone',
			sourceId: exePath.toLowerCase(),
			name,
			installDir: dir,
			exePath,
			launch: { kind: 'exe', path: exePath, args: [], cwd: dir },
			uninstall: null,
			art: { hero: null, cover: null, icon: null, steamAppId: null },
			importedPlaytimeSecs: null,
			importedLastPlayed: null,
			updateState: 'unknown',
			accountId: null
		};
		const inLibrary = games.some(
			(g) => (g.exePath ?? '').toLowerCase() === exePath.toLowerCase() || g.name.toLowerCase() === name.toLowerCase()
		);
		return { game, inLibrary };
	});
}

// --- Running games ---------------------------------------------------------

/** Mock launches the user cancelled before the game "appeared". */
const cancelledLaunches = new Set<string>();
const RUN_MS = 40_000;
/** Timers of running mock games, so "Stop" can end them early. */
const runTimers = new Map<string, ReturnType<typeof setInterval>>();
const TICK_MS = 5_000;
/** Playtime the mock adds per tick: sped up so the minutes visibly move. */
const TICK_SECS = 60;

function runGame(id: string) {
	setTimeout(() => {
		const g = games.find((x) => x.id === id);
		if (!g) return;
		if (cancelledLaunches.delete(id)) return;
		g.running = true;
		g.lastPlayed = nowSecs();
		fireUpdated(g);
		const started = Date.now();
		const timer = setInterval(() => {
			const cur = games.find((x) => x.id === id);
			if (!cur) return clearInterval(timer);
			cur.playtimeSecs += TICK_SECS;
			cur.lastPlayed = nowSecs();
			if (Date.now() - started >= RUN_MS) {
				cur.running = false;
				clearInterval(timer);
				runTimers.delete(id);
			}
			fireUpdated(cur);
		}, TICK_MS);
		runTimers.set(id, timer);
	}, 1400);
}

// --- The API ---------------------------------------------------------------

export const mockApi: Api = {
	getGames: async () => {
		await wait(games.length ? 120 : 60);
		return clone(games);
	},

	detectSources: async () => {
		await wait(500);
		const list: SourceStatus[] = [
			{ source: 'steam', installed: true, clientPath: 'C:\\Program Files (x86)\\Steam\\steam.exe', detail: null },
			{ source: 'epic', installed: true, clientPath: 'C:\\Program Files (x86)\\Epic Games\\Launcher\\Portal\\Binaries\\Win64\\EpicGamesLauncher.exe', detail: null },
			{ source: 'battlenet', installed: true, clientPath: 'C:\\Program Files (x86)\\Battle.net\\Battle.net Launcher.exe', detail: null },
			{ source: 'riot', installed: false, clientPath: null, detail: 'Riot Client not found in C:\\Riot Games or the registry' }
		];
		return list;
	},

	importSources: async (sources) => {
		await wait(900);
		const results: ImportResult[] = [];
		let changed = false;
		for (const source of sources) {
			if (source === 'riot') {
				results.push({ source, found: 0, added: 0, error: 'Riot Client is not installed' });
				continue;
			}
			if (source === 'battlenet' && !battlenetFailedOnce) {
				battlenetFailedOnce = true;
				results.push({
					source,
					found: 0,
					added: 0,
					error: 'Couldn’t read Battle.net’s product database because it is locked. Close Battle.net and try again.'
				});
				continue;
			}
			const seeds = SEEDS.filter((s) => s.source === source);
			let added = 0;
			for (const s of seeds) {
				const d = detectedFromSeed(s);
				if (!games.some((g) => sameDetected(g, d))) {
					games.push(toGame(d));
					added++;
				}
			}
			if (added) changed = true;
			results.push({ source, found: seeds.length, added, error: null });
		}
		if (changed) fireChanged();
		return results;
	},

	scanFolder: async (path) => {
		await wait(700);
		if (/offline/i.test(path)) throw `Couldn’t open ${path}: the drive is not connected`;
		return scanResults(path);
	},

	addDetected: async (list) => {
		await wait(300);
		const added: Game[] = [];
		for (const d of clone(list)) {
			if (games.some((g) => sameDetected(g, d))) continue;
			const g = toGame(d);
			games.push(g);
			added.push(g);
		}
		if (added.length) fireChanged();
		return clone(added);
	},

	addStandalone: async (exePath) => {
		await wait(250);
		if (games.some((g) => (g.exePath ?? '').toLowerCase() === exePath.toLowerCase())) {
			throw 'That executable is already in your library';
		}
		const parts = exePath.split('\\');
		const dir = parts.slice(0, -1).join('\\');
		const name = parts[parts.length - 2] ?? parts[parts.length - 1].replace(/\.exe$/i, '');
		const g = toGame({
			source: 'standalone',
			sourceId: exePath.toLowerCase(),
			name,
			installDir: dir,
			exePath,
			launch: { kind: 'exe', path: exePath, args: [], cwd: dir },
			uninstall: null,
			art: { hero: null, cover: null, icon: null, steamAppId: null },
			importedPlaytimeSecs: null,
			importedLastPlayed: null,
			updateState: 'unknown',
			accountId: null
		});
		games.push(g);
		fireChanged();
		return clone(g);
	},

	launchGame: async (id, force) => {
		await wait(200);
		const g = find(id);
		if (g.running) throw `${g.name} is already running`;
		const active = MOCK_ACCOUNTS.find((a) => a.active)!;
		if (!force && settings.checkAccount && g.source === 'steam' && g.accountId && g.accountId !== active.id) {
			const expected = MOCK_ACCOUNTS.find((a) => a.id === g.accountId) ?? null;
			return clone({ kind: 'accountMismatch' as const, expected, active, canSwitch: !!expected?.remembered });
		}
		cancelledLaunches.delete(id);
		fireLaunch({ id, state: 'starting', message: null });
		if (g.source === 'riot') {
			// Riot: the client opens on the game's page and waits for the user,
			// so the mock never starts it by itself: a launch to cancel.
			setTimeout(() => {
				if (!cancelledLaunches.has(id)) {
					fireLaunch({ id, state: 'waiting', message: `Riot Games is open on ${g.name}: press Play there. Riot no longer lets other apps start its games, but Gleam will track ${g.name} as soon as it is running.` });
					fireLaunch({ id, state: 'done', message: null });
				}
			}, 2500);
		} else {
			runGame(id);
		}
		return { kind: 'started' as const };
	},

	updateGame: async (id) => {
		await wait(400);
		const g = find(id);
		if (g.source !== 'steam' && g.source !== 'battlenet') throw `Gleam can't ask ${g.source} to update a game`;
		g.updateState = 'updating';
		fireUpdated(g);
		// The mock "update" takes a few seconds.
		setTimeout(() => {
			g.updateState = 'current';
			fireUpdated(g);
		}, 8000);
	},

	cancelLaunch: async (id) => {
		cancelledLaunches.add(id);
		fireLaunch({ id, state: 'cancelled', message: null });
	},

	switchAccountAndLaunch: async (id) => {
		await wait(1500);
		const g = find(id);
		const target = MOCK_ACCOUNTS.find((a) => a.id === g.accountId);
		if (!target?.remembered) throw 'Steam has no remembered sign-in for that account. Sign in to it once in Steam with "Remember me" ticked.';
		MOCK_ACCOUNTS.forEach((a) => (a.active = a.id === target.id));
		fireLaunch({ id, state: 'starting', message: null });
		runGame(id);
	},

	switchAccount: async (_source, accountId) => {
		await wait(1500);
		const target = MOCK_ACCOUNTS.find((a) => a.id === accountId);
		if (!target?.remembered) throw 'Steam has no remembered sign-in for that account.';
		MOCK_ACCOUNTS.forEach((a) => (a.active = a.id === accountId));
	},

	listAccounts: async (source) => {
		await wait(150);
		return source === 'steam' ? clone(MOCK_ACCOUNTS) : [];
	},

	setGameAccount: async (id, accountId) => {
		await wait(150);
		const g = find(id);
		g.accountId = accountId ?? (g.source === 'steam' ? MOCK_ACCOUNTS[0].id : null);
		fireUpdated(g);
		return clone(g);
	},

	stopGame: async (id) => {
		const g = find(id);
		if (!g.running) return 'notrunning';
		await wait(1200);
		const timer = runTimers.get(id);
		if (timer) clearInterval(timer);
		runTimers.delete(id);
		g.running = false;
		fireUpdated(g);
		return 'closed';
	},

	refreshLibrary: async () => {
		await wait(400);
	},

	openEpicSignIn: async () => {
		console.info('[mock] would open the Epic sign-in page in the browser');
	},
	importEpicPlaytime: async (pasted) => {
		await wait(1400);
		if (!/[a-z0-9]{16,}/i.test(pasted)) {
			throw 'That doesn\'t contain a sign-in code. After signing in, Epic shows a line like "authorizationCode": "…"; copy that page\'s text and paste it here.';
		}
		const epic = games.filter((g) => g.source === 'epic');
		const result = epic.map((g, i) => {
			const epicSecs = g.playtimeSecs + (i % 2 === 0 ? 7200 * (i + 1) : 0);
			const addedSecs = epicSecs - g.playtimeSecs;
			g.playtimeSecs = epicSecs;
			fireUpdated(g);
			return { id: g.id, name: g.name, epicSecs, addedSecs };
		});
		const unmatched = [
			{ epicId: 'Sugar', epicSecs: 412_000 },
			{ epicId: '9d2d0eb64d5c44529cece33fe2a46482', epicSecs: 96_300 },
			{ epicId: 'Jaguar', epicSecs: 5400 }
		];
		return { onAccount: result.length + unmatched.length, games: result, unmatched };
	},

	openGameFolder: async (id) => {
		const g = find(id);
		if (!g.installDir) throw `Gleam doesn’t know where ${g.name} is installed`;
		console.info('[mock] open folder', g.installDir);
	},

	uninstallGame: async (id) => {
		await wait(300);
		const g = find(id);
		if (!g.uninstall) throw `No uninstaller is known for ${g.name}`;
		// Pretend the uninstaller finishes a few seconds later.
		setTimeout(() => {
			games = games.filter((x) => x.id !== id);
			fireChanged();
		}, 4000);
	},

	setCustomArt: async (id, imagePath) => {
		await wait(300);
		const g = find(id);
		g.heroArt = mockHero(hashString(imagePath + id));
		g.hasCustomArt = true;
		fireUpdated(g);
		return clone(g);
	},

	resetArt: async (id) => {
		await wait(200);
		const g = find(id);
		g.heroArt = originalHero.get(id) ?? null;
		g.hasCustomArt = false;
		fireUpdated(g);
		return clone(g);
	},

	setCustomCover: async (id, imagePath) => {
		await wait(300);
		const g = find(id);
		g.coverArt = mockCover(hashString(imagePath + id + 'cover'), g.name);
		g.hasCustomCover = true;
		fireUpdated(g);
		return clone(g);
	},

	resetCover: async (id) => {
		await wait(200);
		const g = find(id);
		g.coverArt = originalCover.get(id) ?? null;
		g.hasCustomCover = false;
		fireUpdated(g);
		return clone(g);
	},

	setCustomLogo: async (id, imagePath) => {
		await wait(300);
		const g = find(id);
		g.logoArt = mockLogo(imagePath.split(/[\\/]/).pop()?.replace(/\.[a-z]+$/i, '') || g.name);
		g.hasCustomLogo = true;
		fireUpdated(g);
		return clone(g);
	},

	resetLogo: async (id) => {
		await wait(200);
		const g = find(id);
		g.logoArt = originalLogo.get(id) ?? null;
		g.hasCustomLogo = false;
		fireUpdated(g);
		return clone(g);
	},

	setLogoLayout: async (id, layout) => {
		await wait(80);
		const g = find(id);
		g.logoLayout = layout ? { ...layout } : (originalLogoLayout.get(id) ?? DEFAULT_LOGO_LAYOUT);
		g.hasCustomLogoLayout = layout !== null;
		fireUpdated(g);
		return clone(g);
	},

	refetchArt: async (id) => {
		const g = find(id);
		// Pretend a lookup finds a splash for a game that had none.
		setTimeout(() => {
			if (!g.heroArt) {
				g.heroArt = mockHero(hashString(g.name));
				fireUpdated(g);
			}
		}, 1500);
	},

	renameGame: async (id, name) => {
		await wait(150);
		const trimmed = name.trim();
		if (!trimmed) throw 'The name can’t be empty';
		const g = find(id);
		g.name = trimmed;
		fireUpdated(g);
		return clone(g);
	},

	setExecutable: async (id, exePath) => {
		await wait(150);
		const g = find(id);
		g.exePath = exePath;
		if (g.launch.kind === 'exe') g.launch = { ...g.launch, path: exePath };
		fireUpdated(g);
		return clone(g);
	},

	removeGame: async (id) => {
		await wait(150);
		find(id);
		games = games.filter((g) => g.id !== id);
		fireChanged();
	},

	getSettings: async () => clone(settings),
	setSettings: async (next) => {
		await wait(120);
		settings = clone(next);
		return clone(settings);
	},

	appVersion: async () => MOCK_VERSION,
	checkUpdate: async () => {
		await wait(900);
		if (mockUpdateInstalled) return null;
		return {
			currentVersion: MOCK_VERSION,
			version: '0.2.0',
			notes: 'A redesigned library view.\n\n- Grid view with cover art\n- Faster startup\n- Fixes for Battle.net launches'
		};
	},
	installUpdate: async () => {
		const total = 3_600_000;
		for (let done = 0; done <= total; done += 400_000) {
			await wait(250);
			progressHandlers.forEach((h) => h({ downloaded: Math.min(done, total), total }));
		}
		await wait(600);
		mockUpdateInstalled = true;
		throw 'This is the browser preview: the real app would now install the update and restart.';
	},

	onGamesChanged: async (handler) => {
		changedHandlers.add(handler);
		return () => changedHandlers.delete(handler);
	},
	onGameUpdated: async (handler) => {
		updatedHandlers.add(handler);
		return () => updatedHandlers.delete(handler);
	},
	onLaunchStatus: async (handler) => {
		launchHandlers.add(handler);
		return () => launchHandlers.delete(handler);
	},
	onUpdateProgress: async (handler) => {
		progressHandlers.add(handler);
		return () => progressHandlers.delete(handler);
	},

	pickExecutable: async () => {
		await wait(200);
		return EXE_PICKS[exePick++ % EXE_PICKS.length];
	},
	pickImage: async () => {
		await wait(200);
		return `C:\\Users\\Player\\Pictures\\Wallpapers\\splash-${++imagePick}.png`;
	},
	pickFolder: async () => {
		await wait(200);
		return FOLDER_PICKS[folderPick++ % FOLDER_PICKS.length];
	}
};
