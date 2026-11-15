<!--
  Collapsible search. The icon expands into an input; Ctrl+F (handled by the
  page, which bumps ui.searchOpen) opens and focuses it; Esc clears and
  collapses it. Arrow down / Enter move into the game list.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import { library } from '$lib/state/library.svelte';
	import { ui } from '$lib/state/ui.svelte';

	let { focusRequest }: { focusRequest: number } = $props();

	let input = $state<HTMLInputElement | null>(null);
	let toggle = $state<HTMLButtonElement | null>(null);

	$effect(() => {
		if (focusRequest > 0) void open();
	});

	async function open() {
		ui.searchOpen = true;
		await tick();
		input?.focus();
		input?.select();
	}

	async function collapse() {
		library.query = '';
		ui.searchOpen = false;
		await tick();
		toggle?.focus();
	}

	function focusList() {
		document.querySelector<HTMLElement>('[role="option"][aria-selected="true"]')?.focus();
	}

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			e.stopPropagation();
			void collapse();
		} else if (e.key === 'ArrowDown' || e.key === 'Enter') {
			e.preventDefault();
			focusList();
		}
	}

	function onblur() {
		if (library.query.trim() === '') ui.searchOpen = false;
	}
</script>

{#if ui.searchOpen}
	<div class="box" role="search">
		<Search size={15} aria-hidden="true" />
		<input
			bind:this={input}
			bind:value={library.query}
			type="text"
			placeholder="Search games"
			aria-label="Search games"
			aria-controls="game-list"
			spellcheck="false"
			autocomplete="off"
			{onkeydown}
			{onblur}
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
				<X size={14} aria-hidden="true" />
			</button>
		{/if}
	</div>
{:else}
	<button
		bind:this={toggle}
		type="button"
		class="icon-btn"
		aria-label="Search games"
		title="Search (Ctrl+F)"
		onclick={open}
	>
		<Search size={17} aria-hidden="true" />
	</button>
{/if}

<style>
	.box {
		display: flex;
		align-items: center;
		gap: 8px;
		width: 240px;
		height: 32px;
		padding: 0 6px 0 10px;
		border-radius: var(--r-md);
		background: rgb(0 0 0 / 0.35);
		border: 1px solid var(--line-strong);
		color: var(--text-3);
		animation: grow var(--dur-med) var(--ease-out);
		transform-origin: left center;
	}
	.box:focus-within {
		border-color: rgb(255 210 122 / 0.6);
		box-shadow: 0 0 0 3px rgb(255 210 122 / 0.14);
	}
	@keyframes grow {
		from {
			width: 32px;
			opacity: 0.4;
		}
	}
	input {
		flex: 1;
		min-width: 0;
		height: 100%;
		border: 0;
		background: transparent;
		color: var(--text-1);
		font-size: var(--text-md);
	}
	input::placeholder {
		color: var(--text-3);
	}
	input:focus-visible {
		box-shadow: none;
	}
	.clear {
		display: grid;
		place-items: center;
		width: 22px;
		height: 22px;
		border: 0;
		border-radius: 5px;
		background: transparent;
		color: var(--text-3);
	}
	.clear:hover {
		background: rgb(255 255 255 / 0.08);
		color: var(--text-1);
	}
</style>
