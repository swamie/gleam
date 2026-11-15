<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import Check from '@lucide/svelte/icons/check';
	import { api } from '$lib/api';
	import type { ImportResult, Source, SourceStatus } from '$lib/types';
	import { LIBRARY_SOURCES, SOURCE_NAMES } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import { errorText, plural } from '$lib/format';
	import SourceMark from '../SourceMark.svelte';

	let { onclose }: { onclose: () => void } = $props();

	let phase = $state<'detecting' | 'choose' | 'importing' | 'done'>('detecting');
	let statuses = $state<SourceStatus[]>([]);
	let detectError = $state<string | null>(null);
	let results = $state<ImportResult[]>([]);
	const chosen = new SvelteSet<Source>();

	async function detect() {
		phase = 'detecting';
		detectError = null;
		try {
			const list = await api.detectSources();
			statuses = LIBRARY_SOURCES.map(
				(s) => list.find((x) => x.source === s) ?? { source: s, installed: false, clientPath: null, detail: null }
			);
			chosen.clear();
			for (const s of statuses) if (s.installed) chosen.add(s.source);
		} catch (e) {
			detectError = errorText(e);
		}
		phase = 'choose';
	}

	onMount(() => void detect());

	async function runImport() {
		if (chosen.size === 0) return;
		phase = 'importing';
		try {
			results = await api.importSources(LIBRARY_SOURCES.filter((s) => chosen.has(s)));
			phase = 'done';
			await library.refresh();
		} catch (e) {
			ui.error(e);
			phase = 'choose';
		}
	}

	const totalAdded = $derived(results.reduce((n, r) => n + r.added, 0));
</script>

{#if phase === 'detecting'}
	<p class="status" role="status"><LoaderCircle size={16} class="spin" aria-hidden="true" />Looking for launchers on this PC…</p>
{:else if phase === 'done'}
	<h3 class="lead">
		{totalAdded > 0 ? `Added ${plural(totalAdded, 'game')} to your library` : 'No new games found'}
	</h3>
	<ul class="list" aria-label="Import results">
		{#each results as r (r.source)}
			<li class="row">
				<span aria-hidden="true"><SourceMark source={r.source} /></span>
				<span class="name">{SOURCE_NAMES[r.source]}</span>
				{#if r.error}
					<span class="result error"><CircleAlert size={14} aria-hidden="true" />{r.error}</span>
				{:else}
					<span class="result">
						{plural(r.found, 'game')} found ·
						<strong class:new={r.added > 0}>{r.added > 0 ? `${r.added} new` : 'none new'}</strong>
					</span>
				{/if}
			</li>
		{/each}
	</ul>
	<div class="actions">
		<button type="button" class="btn btn-ghost" onclick={detect}>Import again</button>
		<button type="button" class="btn btn-primary" onclick={onclose}>Done</button>
	</div>
{:else}
	<p class="intro">
		Gleam reads each launcher’s list of installed games and adds them to your library, including the playtime the
		launcher already knows about where available.
	</p>
	{#if detectError}
		<p class="result error"><CircleAlert size={14} aria-hidden="true" />Couldn’t check for launchers: {detectError}</p>
	{/if}
	<fieldset class="list" disabled={phase === 'importing'}>
		<legend class="sr-only">Launchers to import from</legend>
		{#each statuses as s (s.source)}
			<label class="row check" class:off={!s.installed}>
				<input
					type="checkbox"
					checked={chosen.has(s.source)}
					disabled={!s.installed}
					onchange={(e) => (e.currentTarget.checked ? chosen.add(s.source) : chosen.delete(s.source))}
				/>
				<span class="box" aria-hidden="true"><Check size={13} strokeWidth={3} /></span>
				<span aria-hidden="true"><SourceMark source={s.source} /></span>
				<span class="name-col">
					<span class="name">{SOURCE_NAMES[s.source]}</span>
					{#if s.detail}
						<span class="detail">{s.detail}</span>
					{:else if s.clientPath}
						<span class="detail truncate" title={s.clientPath}>{s.clientPath}</span>
					{/if}
				</span>
				<span class="pill" class:yes={s.installed}>{s.installed ? 'Installed' : 'Not installed'}</span>
			</label>
		{/each}
	</fieldset>
	<div class="actions">
		<button
			type="button"
			class="btn btn-primary"
			disabled={chosen.size === 0 || phase === 'importing'}
			aria-busy={phase === 'importing'}
			onclick={runImport}
		>
			{#if phase === 'importing'}
				<LoaderCircle size={15} class="spin" aria-hidden="true" />Importing…
			{:else}
				Import from {plural(chosen.size, 'launcher')}
			{/if}
		</button>
	</div>
{/if}

<style>
	.status {
		display: flex;
		align-items: center;
		gap: 10px;
		color: var(--text-2);
		margin: 24px 0;
	}
	.intro {
		margin: 0 0 12px;
		color: var(--text-2);
	}
	.lead {
		margin: 0 0 12px;
		font-size: var(--text-lg);
		font-weight: 600;
	}
	.list {
		margin: 0;
		padding: 0;
		border: 1px solid var(--line);
		border-radius: var(--r-md);
		background: rgb(0 0 0 / 0.18);
		list-style: none;
		min-width: 0;
	}
	.row {
		display: flex;
		align-items: center;
		gap: 12px;
		min-height: 52px;
		padding: 8px 14px;
	}
	.row + .row {
		border-top: 1px solid var(--line);
	}
	.check:not(.off):hover {
		background: rgb(255 255 255 / 0.03);
	}
	.check input {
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
	.check input:checked + .box {
		background: var(--gleam);
		border-color: transparent;
		color: var(--accent-ink);
	}
	.check input:focus-visible + .box {
		box-shadow: var(--focus-ring);
	}
	.off {
		opacity: 0.55;
	}
	.name-col {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
	}
	.name {
		font-weight: 500;
	}
	.row > .name {
		flex: none;
		width: 110px;
	}
	.detail {
		font-size: var(--text-xs);
		color: var(--text-3);
	}
	.pill {
		flex: none;
		padding: 2px 9px;
		border-radius: var(--r-pill);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-3);
		background: rgb(255 255 255 / 0.05);
	}
	.pill.yes {
		color: var(--ok);
		background: rgb(127 220 176 / 0.1);
	}
	.result {
		flex: 1;
		min-width: 0;
		color: var(--text-2);
		font-size: var(--text-sm);
	}
	.result strong {
		font-weight: 600;
		color: var(--text-2);
	}
	.result strong.new {
		color: var(--accent-text);
	}
	.result.error {
		display: flex;
		align-items: flex-start;
		gap: 6px;
		color: var(--danger);
	}
	.result.error :global(svg) {
		flex: none;
		margin-top: 2px;
	}
	.actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--sp-2);
		margin-top: 16px;
	}
</style>
