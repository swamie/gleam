<!--
  Search: a magnifier button that opens into a field. It filters as you
  type. Ctrl+K or Ctrl+F (handled by the page, which bumps ui.searchFocus)
  opens and focuses it; Esc clears it, and Esc on an empty field closes it.
  Arrow down / Enter move into the games. The field stays open while it
  holds a query, so an active search is never hidden.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';

	let { disabled = false }: { disabled?: boolean } = $props();

	let input = $state<HTMLInputElement | null>(null);
	let opened = $state(false);
	let lastRequest = 0;

	const shown = $derived(opened || library.query !== '');

	async function open() {
		if (disabled) return;
		opened = true;
		await tick();
		input?.focus();
		input?.select();
	}

	$effect(() => {
		const req = ui.searchFocus;
		if (req === lastRequest) return;
		lastRequest = req;
		void open();
	});

	function focusGames() {
		const target =
			ui.view === 'grid'
				? document.querySelector<HTMLElement>('[data-tile][tabindex="0"]')
				: document.querySelector<HTMLElement>('#game-list [role="option"][tabindex="0"]');
		target?.focus();
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			e.stopPropagation();
			if (library.query) library.query = '';
			else {
				opened = false;
				input?.blur();
			}
		} else if (e.key === 'ArrowDown' || e.key === 'Enter') {
			e.preventDefault();
			focusGames();
		}
	}

	function oninput() {
		// Results show in the library, so typing leaves an open game page.
		if (ui.pageId) ui.pageId = null;
	}
</script>

{#if shown}
	<div class="box" role="search">
		<Search size={14} strokeWidth={2.2} aria-hidden="true" />
		<input
			bind:this={input}
			bind:value={library.query}
			type="text"
			placeholder="Search games"
			aria-label="Search games"
			spellcheck="false"
			autocomplete="off"
			{disabled}
			{onkeydown}
			{oninput}
			onblur={() => {
				if (!library.query) opened = false;
			}}
		/>
		{#if library.query}
			<button
				type="button"
				class="clear"
				aria-label="Clear search"
				onmousedown={(e) => e.preventDefault()}
				onclick={() => {
					library.query = '';
					input?.focus();
				}}
			>
				<X size={13} aria-hidden="true" />
			</button>
		{:else}
			<kbd aria-hidden="true">Ctrl K</kbd>
		{/if}
	</div>
{:else}
	<button type="button" class="icon-btn" aria-label="Search games" title="Search games (Ctrl+K)" {disabled} onclick={open}>
		<Search size={16} aria-hidden="true" />
	</button>
{/if}

<style>
	.box {
		display: flex;
		align-items: center;
		gap: 8px;
		width: clamp(190px, 25vw, 300px);
		height: 28px;
		padding: 0 5px 0 10px;
		border-radius: var(--r-md);
		background: var(--bg);
		border: 1px solid var(--line-2);
		color: var(--dim);
	}
	.box:focus-within {
		border-color: var(--accent);
	}
	input {
		flex: 1;
		min-width: 0;
		height: 100%;
		border: 0;
		background: transparent;
		color: var(--text);
		font-size: var(--text-md);
	}
	input::placeholder {
		color: var(--dim);
	}
	input:focus-visible {
		outline: none;
	}
	kbd {
		flex: none;
		padding: 1px 6px;
		border-radius: var(--r-sm);
		border: 1px solid var(--line-2);
		color: var(--dim);
		font: inherit;
		font-size: 11px;
		font-weight: 600;
		white-space: nowrap;
	}
	.clear {
		display: grid;
		place-items: center;
		width: 20px;
		height: 20px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		color: var(--dim);
	}
	.clear:hover {
		background: var(--raise);
		color: var(--text);
	}
</style>
