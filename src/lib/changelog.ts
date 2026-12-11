// What changed in each version, written for the person using Gleam.
//
// House style (modelled on Glint's "What's new"):
// - Newest version first. One `summary` line per version: what it gives you,
//   in a sentence, because that is all a collapsed version shows.
// - Group entries under New, Changed and Fixed, in that order.
// - An entry says what you can now do or what stopped going wrong, in plain
//   words. No internal names, no code terms. A new feature gets a short bold
//   `lead` naming it; a fix is usually just the sentence.
// - Add a `link` only when there is a place in Gleam to go and try it.
//
// Add an entry here in the same change that bumps the version.

/** Places a changelog entry can send you. */
export type ChangeLink = 'addGames' | 'settings' | 'checkUpdates' | 'epicPlaytime' | 'bugReport' | 'rateApp';

export interface ChangeItem {
	/** Short bold name of the feature; leave out for plain fixes. */
	lead?: string;
	text: string;
	link?: { label: string; to: ChangeLink };
}

export type ChangeKind = 'new' | 'changed' | 'fixed';

export interface Release {
	version: string;
	/** ISO date, e.g. 2026-12-11. */
	date: string;
	/** One line shown while the version is collapsed. */
	summary: string;
	groups: Array<{ kind: ChangeKind; items: ChangeItem[] }>;
}

export const GROUP_LABELS: Record<ChangeKind, string> = { new: 'New', changed: 'Changed', fixed: 'Fixed' };

export const RELEASES: Release[] = [
	{
		version: '0.1.5',
		date: '2026-12-11',
		summary: 'Game logos over the splash art, placed where Steam puts them.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'Game logos',
						text: 'A game’s page now shows its logo over the splash art. Steam games use the logo Steam already has on this PC, in the position and size Steam uses for it.'
					},
					{
						lead: 'Your own logo',
						text: 'On a game’s Artwork tab you can pick your own logo, move it to one of five places and change its size. Right-clicking the splash art gets you there too.'
					}
				]
			}
		]
	},
	{
		version: '0.1.4',
		date: '2026-12-11',
		summary: 'A What’s new list, and the same fonts as Glint.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'What’s new',
						text: 'Click the Gleam mark at the top left, or the link at the bottom of Settings, to see what changed in each version.',
						link: { label: 'Open settings', to: 'settings' }
					}
				]
			},
			{
				kind: 'changed',
				items: [{ text: 'Gleam’s text now uses the same fonts as Glint, so the two apps look alike side by side.' }]
			}
		]
	},
	{
		version: '0.1.3',
		date: '2026-12-11',
		summary: 'A new look, an Update button, and covers for Epic, Riot and Xbox games.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'Cover grid',
						text: 'Your library opens as a wall of covers. The two buttons at the top right switch between the grid and a list.'
					},
					{
						lead: 'New game page',
						text: 'Each game has Play, Details, Artwork and Manage tabs, with the play button and your playtime along the bottom.'
					},
					{
						lead: 'Update button',
						text: 'When Steam or Battle.net says a game needs an update, the main button reads Update. Steam games update in one click without starting.'
					},
					{
						lead: 'Covers for more games',
						text: 'Epic, Riot and Xbox games get their official cover and splash art. You can also pick your own cover on a game’s Artwork tab.'
					},
					{
						lead: 'Cancel a launch',
						text: 'A launch that is going nowhere can be cancelled with the button beside “Starting…”.'
					},
					{
						lead: 'Top bar',
						text: 'Report a bug, rate Gleam, polls, check for updates and search (Ctrl+K) sit at the top left. Sending reports isn’t switched on yet, so the text can only be copied for now.',
						link: { label: 'Open the bug report', to: 'bugReport' }
					}
				]
			},
			{
				kind: 'changed',
				items: [
					{
						lead: 'Riot games',
						text: 'Riot no longer lets other apps start its games. Gleam now opens the Riot Client on the game once and tells you to press Play there, instead of pulling its window forward again and again.'
					},
					{
						lead: 'Epic playtime import',
						text: 'It recognises more games, and lists anything Epic sent back that isn’t in your library.',
						link: { label: 'Open the import', to: 'epicPlaytime' }
					}
				]
			}
		]
	},
	{
		version: '0.1.2',
		date: '2026-11-16',
		summary: 'Bring in the playtime Epic already has for your games.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'Epic playtime import',
						text: 'Sign in on Epic’s own website, paste the code it shows, and Gleam raises each game’s playtime to match. Gleam never sees your password and keeps nothing from the sign-in.',
						link: { label: 'Open the import', to: 'epicPlaytime' }
					}
				]
			}
		]
	},
	{
		version: '0.1.1',
		date: '2026-11-16',
		summary: 'Updates from inside Gleam, Stop game, four more launchers and Steam accounts.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'Check for updates',
						text: 'Gleam downloads and installs its own updates, then restarts.',
						link: { label: 'Check now', to: 'checkUpdates' }
					},
					{
						lead: 'Stop game',
						text: 'Closes a running game. Gleam asks it to close first, and only ends it if it is still open after 10 seconds.'
					},
					{
						lead: 'More launchers',
						text: 'Ubisoft Connect, GOG, Rockstar Games and the Xbox app join the import.',
						link: { label: 'Import from launchers', to: 'addGames' }
					},
					{
						lead: 'Steam accounts',
						text: 'Each Steam game shows the account it is installed under. Before starting it, Gleam checks who is signed in and can switch Steam for you without a password.'
					},
					{ lead: 'Needs update', text: 'Steam and Battle.net games that need an update are marked.' },
					{
						lead: 'Launcher out of the way',
						text: 'The store client is minimised once your game is running.',
						link: { label: 'Open settings', to: 'settings' }
					}
				]
			},
			{
				kind: 'fixed',
				items: [
					{ text: 'Battle.net games start even when Battle.net is closed.' },
					{ text: 'Artwork no longer fails to appear the very first time Gleam runs.' }
				]
			}
		]
	},
	{
		version: '0.1.0',
		date: '2026-11-15',
		summary: 'The first release: one library for all your games.',
		groups: [
			{
				kind: 'new',
				items: [
					{
						lead: 'One library',
						text: 'Steam, Epic Games, Battle.net and Riot Games in one place, plus any game you add yourself. Gleam only reads and launches your games; it never moves or edits their files.',
						link: { label: 'Add games', to: 'addGames' }
					},
					{
						lead: 'Playtime and last played',
						text: 'Counted while Gleam is open, with your existing Steam playtime brought in.'
					},
					{
						lead: 'Right-click a game',
						text: 'Open its files, change its splash art or executable, rename it, uninstall it or remove it from Gleam.'
					}
				]
			}
		]
	}
];
