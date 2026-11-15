// App settings, shared by the Settings dialog and the folder-scan section.

import { api } from '$lib/api';
import type { Settings } from '$lib/types';
import { ui } from './ui.svelte';

class SettingsStore {
	value = $state<Settings | null>(null);
	saving = $state(false);

	async load(): Promise<void> {
		try {
			this.value = await api.getSettings();
		} catch (e) {
			ui.error(e);
		}
	}

	/** Saves a change; the UI shows the backend's answer. Returns false on failure. */
	async update(patch: Partial<Settings>): Promise<boolean> {
		if (!this.value) await this.load();
		if (!this.value) return false;
		const next: Settings = { ...this.value, ...patch, scanFolders: [...(patch.scanFolders ?? this.value.scanFolders)] };
		this.saving = true;
		try {
			this.value = await api.setSettings(next);
			return true;
		} catch (e) {
			ui.error(e);
			return false;
		} finally {
			this.saving = false;
		}
	}

	async addFolder(): Promise<string | null> {
		let picked: string | null;
		try {
			picked = await api.pickFolder();
		} catch (e) {
			ui.error(e);
			return null;
		}
		if (!picked || !this.value) return null;
		const norm = (p: string) => p.replace(/[\\/]+$/, '').toLowerCase();
		if (this.value.scanFolders.some((f) => norm(f) === norm(picked))) {
			ui.toast('That folder is already in the list');
			return null;
		}
		const ok = await this.update({ scanFolders: [...this.value.scanFolders, picked] });
		return ok ? picked : null;
	}

	async removeFolder(path: string): Promise<void> {
		if (!this.value) return;
		await this.update({ scanFolders: this.value.scanFolders.filter((f) => f !== path) });
	}
}

export const settings = new SettingsStore();
