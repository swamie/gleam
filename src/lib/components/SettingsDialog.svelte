<script lang="ts">
	import { onMount } from 'svelte';
	import { api } from '$lib/api';
	import type { Settings } from '$lib/types';
	import { settings } from '$lib/state/settings.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import Modal from './Modal.svelte';
	import FolderList from './FolderList.svelte';
	import Logo from './Logo.svelte';

	let { onclose }: { onclose: () => void } = $props();
	const uid = $props.id();

	let version = $state('');

	onMount(() => {
		void settings.load();
		api.appVersion().then(
			(v) => (version = v),
			() => {}
		);
	});

	type Toggle = 'onlineArt' | 'minimiseLaunchers' | 'checkAccount';
	const TOGGLES: Array<{ key: Toggle; label: string; desc: string }> = [
		{
			key: 'minimiseLaunchers',
			label: 'Minimise the launcher once a game is running',
			desc: 'Steam, Epic and the other store clients are minimised after they start your game, so they stop using the screen and graphics card.'
		},
		{
			key: 'checkAccount',
			label: 'Check the Steam account before launching',
			desc: 'If Steam is signed in to a different account than the game belongs to, Gleam asks before starting it and can switch for you. No password is stored.'
		},
		{
			key: 'onlineArt',
			label: 'Download artwork from Steam’s public servers',
			desc: 'Splash art and icons for your games. When off, Gleam only uses art already on this PC.'
		}
	];

	function flip(key: Toggle) {
		const value = settings.value;
		if (!value || settings.saving) return;
		void settings.update({ [key]: !value[key] } as Partial<Settings>);
	}
</script>

<Modal title="Settings" width={580} {onclose}>
	<section class="group">
		{#each TOGGLES as toggle, i (toggle.key)}
			<div class="row">
				<div class="text">
					<span class="label" id="{uid}-{toggle.key}">{toggle.label}</span>
					<span class="desc" id="{uid}-{toggle.key}-desc">{toggle.desc}</span>
				</div>
				<button
					type="button"
					role="switch"
					class="switch"
					aria-checked={settings.value?.[toggle.key] ?? false}
					aria-labelledby="{uid}-{toggle.key}"
					aria-describedby="{uid}-{toggle.key}-desc"
					aria-disabled={!settings.value || settings.saving}
					data-autofocus={i === 0 ? '' : undefined}
					onclick={() => flip(toggle.key)}
				>
					<span class="knob"></span>
				</button>
			</div>
		{/each}
	</section>

	<section class="group">
		<FolderList label="Folders scanned for games" />
	</section>

	<section class="about">
		<Logo size={20} />
		<p>
			<strong>Gleam</strong>{#if version}&nbsp;· version {version}{/if}
			<button type="button" class="link-btn whats-new" onclick={() => ui.openDialog({ kind: 'whatsNew' })}>What’s new</button>
		</p>
		<button type="button" class="btn btn-ghost updates" onclick={() => ui.openDialog({ kind: 'update' })}>
			Check for updates
		</button>
	</section>
</Modal>

<style>
	.group {
		padding: 14px 0;
		border-bottom: 1px solid var(--line);
	}
	.group:first-child {
		padding-top: 4px;
	}
	.row {
		display: flex;
		align-items: center;
		gap: 16px;
	}
	.row + .row {
		margin-top: 14px;
	}
	.text {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}
	.label {
		font-weight: 500;
	}
	.desc {
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.switch {
		position: relative;
		flex: none;
		width: 40px;
		height: 22px;
		border-radius: 11px;
		border: 1px solid var(--line-2);
		background: var(--raise-2);
		transition: background var(--dur-med);
	}
	.switch[aria-checked='true'] {
		background: var(--accent);
		border-color: transparent;
	}
	.knob {
		position: absolute;
		top: 2px;
		left: 2px;
		width: 16px;
		height: 16px;
		border-radius: 50%;
		background: var(--text);
		transition: transform var(--dur-med) var(--ease-out);
	}
	.switch[aria-checked='true'] .knob {
		transform: translateX(18px);
		background: var(--accent-ink);
	}
	.switch[aria-disabled='true'] {
		opacity: 0.6;
	}
	.about {
		display: flex;
		align-items: center;
		gap: 10px;
		padding-top: 16px;
		color: var(--dim);
	}
	.whats-new {
		margin-left: 10px;
	}
	.about p {
		margin: 0;
		flex: 1;
	}
	.about strong {
		color: var(--text);
		font-weight: 650;
	}
	.updates {
		flex: none;
	}
</style>
