// The launcher accounts on this PC (Steam only for now), used to show which
// account a game belongs to. Never holds a password: the backend doesn't
// have one either.

import { api } from '$lib/api';
import type { LauncherAccount } from '$lib/types';

class AccountsStore {
	steam = $state<LauncherAccount[]>([]);
	loaded = $state(false);

	/** Reloads quietly: account info is a nicety, never worth an error toast. */
	async load(): Promise<void> {
		try {
			this.steam = await api.listAccounts('steam');
		} catch {
			/* keep what we had */
		} finally {
			this.loaded = true;
		}
	}

	find(id: string | null | undefined): LauncherAccount | null {
		if (!id) return null;
		return this.steam.find((a) => a.id === id) ?? null;
	}

	get active(): LauncherAccount | null {
		return this.steam.find((a) => a.active) ?? null;
	}
}

export const accounts = new AccountsStore();

/**
 * "Profile name (sign-in name)", or just one of them when they match.
 * A profile name is shown exactly as Steam has it, even when it is made of
 * invisible characters (a deliberately blank name stays blank).
 */
export function accountLabel(a: LauncherAccount): string {
	if (!a.displayName || a.displayName.toLowerCase() === a.login.toLowerCase()) return a.login;
	return `${a.displayName} (${a.login})`;
}
