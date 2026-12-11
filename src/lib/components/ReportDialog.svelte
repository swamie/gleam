<!--
  "Report a bug" and "How do you like Gleam?". The forms are complete, but
  sending is not switched on yet: no destination has been chosen, so nothing
  leaves this PC. Until then the text can be copied.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import Star from '@lucide/svelte/icons/star';
	import { api } from '$lib/api';
	import { SOURCE_NAMES, type Source } from '$lib/types';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';
	import Modal from './Modal.svelte';

	let { mode, onclose }: { mode: 'bug' | 'rate'; onclose: () => void } = $props();
	const uid = $props.id();

	const MAX = 4000;
	const MIN_BUG = 10;

	let text = $state('');
	let contact = $state('');
	let stars = $state(0);
	let version = $state('');

	onMount(() => {
		api.appVersion().then(
			(v) => (version = v),
			() => {}
		);
	});

	const bug = $derived(mode === 'bug');
	const trimmed = $derived(text.trim());
	const ready = $derived(bug ? trimmed.length >= MIN_BUG : stars > 0 || trimmed.length > 0);

	/** "33 games: Steam 29, Battle.net 2, …" — the only thing about the library that would be sent. */
	const librarySummary = $derived.by(() => {
		const parts = (Object.entries(library.counts) as Array<[Source, number]>)
			.filter(([, n]) => n > 0)
			.map(([source, n]) => `${SOURCE_NAMES[source]} ${n}`);
		const total = library.games.length;
		return `${total} ${total === 1 ? 'game' : 'games'}${parts.length ? `: ${parts.join(', ')}` : ''}`;
	});

	const preview = $derived.by(() => {
		const lines = [`${bug ? 'Bug report' : 'Feedback'} · Gleam ${version || '?'}`, ''];
		if (!bug) lines.push(`Stars: ${stars ? `${stars} of 5` : 'No stars given'}`);
		if (trimmed) lines.push(trimmed, '');
		else if (bug) lines.push('(nothing written yet)', '');
		if (contact.trim()) lines.push(`Contact: ${contact.trim()}`);
		lines.push(`Gleam: ${version || '?'} · Windows · ${librarySummary}`);
		return lines.join('\n');
	});

	async function copy() {
		try {
			await navigator.clipboard.writeText(preview);
			ui.toast('Copied. Paste it wherever you want to send it.');
		} catch {
			ui.toast('Could not copy. Select the text under "What will be sent" instead.', 'error');
		}
	}
</script>

<Modal
	title={bug ? 'Report a bug' : 'How do you like Gleam?'}
	subtitle="Sending isn’t switched on yet, so nothing leaves this PC. You can copy the text for now."
	width={500}
	{onclose}
>
	{#if !bug}
		<div class="stars" role="radiogroup" aria-label="Stars">
			{#each [1, 2, 3, 4, 5] as n (n)}
				<button
					type="button"
					role="radio"
					aria-checked={stars === n}
					aria-label="{n} {n === 1 ? 'star' : 'stars'}"
					class:on={n <= stars}
					onclick={() => (stars = stars === n ? 0 : n)}
				>
					<Star size={22} fill={n <= stars ? 'currentColor' : 'none'} aria-hidden="true" />
				</button>
			{/each}
			<span class="stars-label">{stars ? `${stars} of 5` : 'No stars yet'}</span>
		</div>
	{/if}

	<label class="label" for="{uid}-text">
		{bug ? 'What happened, and what did you expect?' : 'What should be better, what do you like?'}
	</label>
	<textarea
		id="{uid}-text"
		bind:value={text}
		rows="6"
		maxlength={MAX}
		spellcheck="true"
		placeholder={bug ? 'For example: I pressed Play on a game, but it never started.' : ''}
		data-autofocus={bug ? '' : undefined}
	></textarea>
	<div class="under">
		<span>{bug ? `At least ${MIN_BUG} characters` : 'Pick some stars or write a few words'}</span>
		<span class="count">{text.length} / {MAX}</span>
	</div>

	<label class="label" for="{uid}-contact">How can we reach you? (optional)</label>
	<input
		id="{uid}-contact"
		type="text"
		bind:value={contact}
		maxlength="120"
		autocomplete="off"
		placeholder="For example your Discord name"
	/>

	<details class="sent">
		<summary>What will be sent</summary>
		<pre class="selectable">{preview}</pre>
	</details>

	{#snippet footer()}
		<button type="button" class="btn btn-ghost" onclick={onclose}>Cancel</button>
		<button type="button" class="btn" onclick={copy} disabled={!ready}>Copy text</button>
		<button type="button" class="btn btn-primary" disabled title="Sending isn’t switched on yet">Send</button>
	{/snippet}
</Modal>

<style>
	.label {
		display: block;
		margin: 0 0 6px;
		font-weight: 600;
	}
	textarea,
	input {
		display: block;
		width: 100%;
		padding: 8px 10px;
		border-radius: var(--r-md);
		border: 1px solid var(--line-2);
		background: var(--bg);
		color: var(--text);
		font: inherit;
		line-height: 1.45;
	}
	textarea {
		resize: vertical;
		min-height: 96px;
		max-height: 260px;
	}
	textarea:focus-visible,
	input:focus-visible {
		outline: none;
		border-color: var(--accent);
	}
	textarea::placeholder,
	input::placeholder {
		color: var(--dim);
	}
	.under {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		margin: 5px 0 14px;
		color: var(--dim);
		font-size: var(--text-sm);
	}
	.count {
		font-variant-numeric: tabular-nums;
	}
	.stars {
		display: flex;
		align-items: center;
		gap: 2px;
		margin: 0 0 14px;
	}
	.stars button {
		display: grid;
		place-items: center;
		width: 32px;
		height: 32px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--dim);
	}
	.stars button:hover {
		background: var(--raise);
		color: var(--text);
	}
	.stars button.on {
		color: var(--accent);
	}
	.stars-label {
		margin-left: 10px;
		color: var(--mute);
	}
	.sent {
		margin-top: 14px;
		border: 1px solid var(--line);
		border-radius: var(--r-md);
	}
	.sent summary {
		padding: 8px 10px;
		cursor: pointer;
		font-weight: 600;
	}
	.sent pre {
		margin: 0;
		padding: 10px 12px;
		border-top: 1px solid var(--line);
		max-height: 160px;
		overflow: auto;
		color: var(--mute);
		font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
		font-size: var(--text-sm);
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
</style>
