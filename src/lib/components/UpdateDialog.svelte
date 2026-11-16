<!-- Checks GitHub for a newer Gleam and, on request, installs it and restarts. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import { api } from '$lib/api';
	import type { UpdateInfo } from '$lib/types';
	import { errorText } from '$lib/format';
	import Modal from './Modal.svelte';

	let { onclose }: { onclose: () => void } = $props();

	type Phase = 'checking' | 'current' | 'available' | 'installing' | 'error';
	let phase = $state<Phase>('checking');
	let update = $state<UpdateInfo | null>(null);
	let version = $state('');
	let error = $state('');
	let downloaded = $state(0);
	let total = $state<number | null>(null);

	const percent = $derived(total ? Math.min(100, Math.round((downloaded / total) * 100)) : null);
	const mb = (n: number) => (n / 1_048_576).toFixed(1);

	async function check() {
		phase = 'checking';
		error = '';
		try {
			version = await api.appVersion();
			update = await api.checkUpdate();
			phase = update ? 'available' : 'current';
		} catch (e) {
			error = errorText(e);
			phase = 'error';
		}
	}

	async function install() {
		phase = 'installing';
		downloaded = 0;
		total = null;
		const stop = await api.onUpdateProgress((p) => {
			downloaded = p.downloaded;
			total = p.total;
		});
		try {
			// On success the app closes and the new version starts, so this
			// only comes back when something went wrong.
			await api.installUpdate();
		} catch (e) {
			error = errorText(e);
			phase = 'error';
		} finally {
			stop();
		}
	}

	onMount(() => void check());
</script>

<Modal title="Gleam updates" width={480} onclose={() => phase !== 'installing' && onclose()}>
	<div class="body" aria-live="polite">
		{#if phase === 'checking'}
			<p class="line"><LoaderCircle size={16} class="spin" aria-hidden="true" />Checking GitHub for a newer release…</p>
		{:else if phase === 'current'}
			<p class="line"><strong>Gleam is up to date.</strong></p>
			<p class="sub">You have version {version}, the newest release.</p>
		{:else if phase === 'available' && update}
			<p class="line"><strong>Gleam {update.version} is available.</strong></p>
			<p class="sub">You have version {update.currentVersion}.</p>
			{#if update.notes}
				<pre class="notes selectable">{update.notes}</pre>
			{/if}
			<p class="sub">
				Updating downloads the installer from GitHub, checks its signature, installs it and reopens Gleam. Your
				library and playtime are kept.
			</p>
		{:else if phase === 'installing'}
			<p class="line">
				<LoaderCircle size={16} class="spin" aria-hidden="true" />
				{#if percent === 100}Installing… Gleam will close and reopen.{:else}Downloading the update…{/if}
			</p>
			<div class="bar" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent ?? undefined}>
				<div class="fill" class:unknown={percent == null} style:width={percent == null ? '35%' : `${percent}%`}></div>
			</div>
			<p class="sub">{mb(downloaded)} MB{total ? ` of ${mb(total)} MB` : ''}</p>
		{:else}
			<p class="line"><strong>The update didn’t go through.</strong></p>
			<p class="sub err selectable">{error}</p>
		{/if}
	</div>
	{#snippet footer()}
		{#if phase === 'available'}
			<button type="button" class="btn btn-ghost" onclick={onclose}>Not now</button>
			<button type="button" class="btn btn-primary" onclick={install} data-autofocus>Update and restart</button>
		{:else if phase === 'error'}
			<button type="button" class="btn btn-ghost" onclick={onclose}>Close</button>
			<button type="button" class="btn btn-primary" onclick={check} data-autofocus>Try again</button>
		{:else}
			<button type="button" class="btn btn-ghost" onclick={onclose} disabled={phase === 'installing'} data-autofocus>
				Close
			</button>
		{/if}
	{/snippet}
</Modal>

<style>
	.body {
		min-height: 76px;
	}
	.line {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 0 0 6px;
		font-size: var(--text-lg);
	}
	.sub {
		margin: 0 0 10px;
		color: var(--text-3);
		line-height: 1.5;
	}
	.sub:last-child {
		margin-bottom: 0;
	}
	.err {
		color: var(--danger);
		overflow-wrap: anywhere;
	}
	.notes {
		max-height: 170px;
		overflow: auto;
		margin: 4px 0 12px;
		padding: 10px 12px;
		border-radius: 9px;
		border: 1px solid var(--line);
		background: rgb(0 0 0 / 0.25);
		color: var(--text-2);
		font: inherit;
		font-size: var(--text-sm);
		line-height: 1.5;
		white-space: pre-wrap;
	}
	.bar {
		height: 6px;
		margin: 10px 0 8px;
		border-radius: 999px;
		background: rgb(255 255 255 / 0.1);
		overflow: hidden;
	}
	.fill {
		height: 100%;
		border-radius: inherit;
		background: var(--gleam);
		transition: width 200ms linear;
	}
	.fill.unknown {
		animation: slide 1.1s ease-in-out infinite alternate;
	}
	@keyframes slide {
		from {
			transform: translateX(-60%);
		}
		to {
			transform: translateX(240%);
		}
	}
	@media (prefers-reduced-motion: reduce) {
		.fill.unknown {
			animation: none;
		}
	}
</style>
