<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import Check from '@lucide/svelte/icons/check';
	import ScanSearch from '@lucide/svelte/icons/scan-search';
	import { api } from '$lib/api';
	import type { Candidate } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { errorText, plural } from '$lib/format';
	import FolderList from '../FolderList.svelte';

	let { onclose }: { onclose: () => void } = $props();

	interface FolderResult {
		folder: string;
		candidates: Candidate[];
		error: string | null;
	}

	let scanning = $state<string | null>(null);
	let results = $state<FolderResult[] | null>(null);
	let adding = $state(false);
	const chosen = new SvelteSet<string>();
	/** Candidates added during this visit, so they read as "in library". */
	const addedNow = new SvelteSet<string>();

	const folders = $derived(settings.value?.scanFolders ?? []);
	const keyOf = (c: Candidate) => c.game.sourceId || c.game.exePath || c.game.name;
	const inLibrary = (c: Candidate) => c.inLibrary || addedNow.has(keyOf(c));
	const allCandidates = $derived(results?.flatMap((r) => r.candidates) ?? []);
	const newCount = $derived(allCandidates.filter((c) => !inLibrary(c)).length);

	async function scan() {
		results = [];
		chosen.clear();
		const out: FolderResult[] = [];
		for (const folder of folders) {
			scanning = folder;
			try {
				const candidates = await api.scanFolder(folder);
				out.push({ folder, candidates, error: null });
				for (const c of candidates) if (!c.inLibrary) chosen.add(keyOf(c));
			} catch (e) {
				out.push({ folder, candidates: [], error: errorText(e) });
			}
			results = [...out];
		}
		scanning = null;
	}

	async function addSelected() {
		const picked = allCandidates.filter((c) => !inLibrary(c) && chosen.has(keyOf(c)));
		if (!picked.length) return;
		adding = true;
		try {
			const added = await api.addDetected(picked.map((c) => $state.snapshot(c.game)));
			for (const c of picked) {
				addedNow.add(keyOf(c));
				chosen.delete(keyOf(c));
			}
			await library.refresh();
			if (added[0]) {
				library.clearFilters();
				library.select(added[0].id);
			}
			ui.toast(added.length ? `Added ${plural(added.length, 'game')}` : 'Those games were already in your library');
		} catch (e) {
			ui.error(e);
		} finally {
			adding = false;
		}
	}

	function toggle(c: Candidate, on: boolean) {
		if (on) chosen.add(keyOf(c));
		else chosen.delete(keyOf(c));
	}
</script>

<p class="intro">
	Gleam looks one level inside each folder for games that didn’t come from a launcher. Nothing is added until you
	choose.
</p>

<FolderList />

<div class="scanbar">
	{#if scanning}
		<span class="status" role="status">
			<LoaderCircle size={15} class="spin" aria-hidden="true" />
			<span class="truncate">Scanning {scanning}…</span>
		</span>
	{/if}
	<button
		type="button"
		class="btn"
		onclick={scan}
		disabled={folders.length === 0 || scanning !== null || adding}
	>
		<ScanSearch size={15} aria-hidden="true" />
		{results ? 'Scan again' : folders.length > 1 ? `Scan ${folders.length} folders` : 'Scan folder'}
	</button>
</div>

{#if results && !scanning}
	{#if allCandidates.length === 0 && results.every((r) => !r.error)}
		<p class="none">No games found in {folders.length === 1 ? 'this folder' : 'these folders'}.</p>
	{/if}
	{#each results as r (r.folder)}
		{#if r.error}
			<p class="err"><CircleAlert size={14} aria-hidden="true" />{r.error}</p>
		{:else if r.candidates.length}
			<fieldset class="group" disabled={adding}>
				<legend class="truncate" title={r.folder}>{r.folder}</legend>
				{#each r.candidates as c (keyOf(c))}
					{@const done = inLibrary(c)}
					<label class="cand" class:done>
						<input
							type="checkbox"
							checked={done || chosen.has(keyOf(c))}
							disabled={done}
							onchange={(e) => toggle(c, e.currentTarget.checked)}
						/>
						<span class="box" aria-hidden="true"><Check size={13} strokeWidth={3} /></span>
						<span class="col">
							<span class="name truncate" title={c.game.name}>{c.game.name}</span>
							<span class="path truncate" title={c.game.exePath ?? c.game.installDir}
								>{c.game.exePath ?? c.game.installDir}</span
							>
						</span>
						{#if done}<span class="tag">Already added</span>{/if}
					</label>
				{/each}
			</fieldset>
		{/if}
	{/each}

	{#if allCandidates.length}
		<div class="footer">
			<span class="count">{newCount === 0 ? 'Everything found is already in your library' : `${chosen.size} of ${newCount} selected`}</span>
			<button
				type="button"
				class="btn btn-primary"
				disabled={chosen.size === 0 || adding}
				aria-busy={adding}
				onclick={addSelected}
			>
				{#if adding}<LoaderCircle size={15} class="spin" aria-hidden="true" />Adding…{:else}Add selected{/if}
			</button>
			<button type="button" class="btn btn-ghost" onclick={onclose}>Done</button>
		</div>
	{/if}
{/if}

<style>
	.intro {
		margin: 0 0 14px;
		color: var(--text-2);
	}
	.scanbar {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 12px;
		margin: 12px 0 4px;
	}
	.status {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 8px;
		color: var(--text-2);
		font-size: var(--text-sm);
	}
	.none {
		color: var(--text-3);
		margin: 12px 0 0;
	}
	.err {
		display: flex;
		align-items: flex-start;
		gap: 6px;
		margin: 12px 0 0;
		color: var(--danger);
		font-size: var(--text-sm);
	}
	.err :global(svg) {
		flex: none;
		margin-top: 2px;
	}
	.group {
		margin: 14px 0 0;
		padding: 0;
		border: 1px solid var(--line);
		border-radius: var(--r-md);
		background: rgb(0 0 0 / 0.18);
		min-width: 0;
	}
	legend {
		max-width: 100%;
		padding: 0 6px;
		margin-left: 8px;
		color: var(--text-3);
		font-size: var(--text-xs);
	}
	.cand {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 8px 14px;
		min-width: 0;
	}
	.cand + .cand {
		border-top: 1px solid var(--line);
	}
	.cand:not(.done):hover {
		background: rgb(255 255 255 / 0.03);
	}
	.cand input {
		position: absolute;
		opacity: 0;
		width: 1px;
		height: 1px;
	}
	.box {
		display: grid;
		place-items: center;
		flex: none;
		width: 18px;
		height: 18px;
		border-radius: 5px;
		border: 1.5px solid var(--text-3);
		color: transparent;
	}
	.cand input:checked + .box {
		background: var(--gleam);
		border-color: transparent;
		color: var(--accent-ink);
	}
	.cand.done input:checked + .box {
		background: var(--bg-4);
		color: var(--text-3);
	}
	.cand input:focus-visible + .box {
		box-shadow: var(--focus-ring);
	}
	.col {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.name {
		font-weight: 500;
	}
	.done .name {
		color: var(--text-3);
	}
	.path {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		color: var(--text-3);
	}
	.tag {
		flex: none;
		font-size: var(--text-xs);
		color: var(--text-3);
	}
	/* Stays visible at the bottom of the dialog while the list scrolls. */
	.footer {
		position: sticky;
		bottom: -18px;
		display: flex;
		align-items: center;
		gap: var(--sp-2);
		margin: 6px -22px -18px;
		padding: 12px 22px 18px;
		background: linear-gradient(to bottom, rgb(13 18 38 / 0.85), var(--bg-1) 40%);
		border-top: 1px solid var(--line);
	}
	.count {
		flex: 1;
		color: var(--text-3);
		font-size: var(--text-sm);
	}
</style>
