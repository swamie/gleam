<script lang="ts">
	import { onMount } from 'svelte';
	import { settings } from '$lib/state/settings.svelte';
	import Modal from './Modal.svelte';
	import FolderList from './FolderList.svelte';

	let { onclose }: { onclose: () => void } = $props();
	const uid = $props.id();

	onMount(() => void settings.load());

	const onlineArt = $derived(settings.value?.onlineArt ?? false);
</script>

<Modal title="Settings" width={560} {onclose}>
	<section class="group">
		<div class="row">
			<div class="text">
				<span class="label" id="{uid}-art">Download artwork from Steam’s public servers</span>
				<span class="desc" id="{uid}-art-desc">
					Splash art and icons for your games. When off, Gleam only uses art already on this PC.
				</span>
			</div>
			<button
				type="button"
				role="switch"
				class="switch"
				aria-checked={onlineArt}
				aria-labelledby="{uid}-art"
				aria-describedby="{uid}-art-desc"
				aria-disabled={!settings.value || settings.saving}
				data-autofocus
				onclick={() => {
					if (settings.value && !settings.saving) void settings.update({ onlineArt: !onlineArt });
				}}
			>
				<span class="knob"></span>
			</button>
		</div>
	</section>

	<section class="group">
		<FolderList label="Folders scanned for games" />
	</section>

	<section class="about">
		<img src="/gleam.svg" alt="" width="28" height="28" />
		<p><strong>Gleam</strong> · version 0.1.0</p>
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
		gap: var(--sp-4);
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
		color: var(--text-3);
		font-size: var(--text-sm);
	}
	.switch {
		position: relative;
		flex: none;
		width: 42px;
		height: 24px;
		border-radius: var(--r-pill);
		border: 1px solid var(--line-strong);
		background: var(--bg-4);
		transition: background var(--dur-med);
	}
	.switch[aria-checked='true'] {
		background: var(--gleam);
		border-color: transparent;
	}
	.knob {
		position: absolute;
		top: 2px;
		left: 2px;
		width: 18px;
		height: 18px;
		border-radius: 50%;
		background: var(--text-1);
		box-shadow: 0 1px 3px rgb(0 0 0 / 0.4);
		transition: transform var(--dur-med) var(--ease-out);
	}
	.switch[aria-checked='true'] .knob {
		transform: translateX(18px);
		background: #fff8ee;
	}
	.switch[aria-disabled='true'] {
		opacity: 0.6;
	}
	.about {
		display: flex;
		align-items: center;
		gap: 10px;
		padding-top: 16px;
		color: var(--text-3);
	}
	.about p {
		margin: 0;
	}
	.about strong {
		color: var(--text-1);
		font-family: var(--font-display);
		font-weight: 600;
		font-size: 15px;
	}
</style>
