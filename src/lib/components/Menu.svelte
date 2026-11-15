<!--
  The one popup menu: game context menu, "More" menu and the "…" menu all
  render here from ui.menu. Arrow keys move, Enter/Space choose, Esc closes
  and returns focus to the opener.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { ui, type MenuItem } from '$lib/state/ui.svelte';

	let el = $state<HTMLDivElement | null>(null);
	let pos = $state({ x: 0, y: 0, ready: false });
	const menu = $derived(ui.menu);
	const uid = $props.id();

	$effect(() => {
		const m = menu;
		if (!m) return;
		pos = { x: m.x, y: m.y, ready: false };
		void tick().then(() => {
			if (!el || ui.menu !== m) return;
			const r = el.getBoundingClientRect();
			const pad = 8;
			const x = Math.max(pad, Math.min(m.x, window.innerWidth - r.width - pad));
			let y = m.y;
			if (y + r.height > window.innerHeight - pad) y = Math.max(pad, window.innerHeight - r.height - pad);
			pos = { x, y, ready: true };
			items()[0]?.focus();
		});
	});

	function items(): HTMLElement[] {
		return el ? Array.from(el.querySelectorAll<HTMLElement>('[role="menuitem"]')) : [];
	}

	function move(delta: number | 'first' | 'last') {
		const list = items();
		if (!list.length) return;
		const i = list.indexOf(document.activeElement as HTMLElement);
		let next: number;
		if (delta === 'first') next = 0;
		else if (delta === 'last') next = list.length - 1;
		else next = (i + delta + list.length) % list.length;
		list[next].focus();
	}

	function choose(item: MenuItem) {
		if (item.disabled) return;
		ui.closeMenu(true);
		item.onSelect();
	}

	function onkeydown(e: KeyboardEvent) {
		switch (e.key) {
			case 'ArrowDown':
				move(1);
				break;
			case 'ArrowUp':
				move(-1);
				break;
			case 'Home':
				move('first');
				break;
			case 'End':
				move('last');
				break;
			case 'Escape':
				ui.closeMenu(true);
				break;
			case 'Tab':
				ui.closeMenu(true);
				break;
			default: {
				// Jump to the item starting with the typed letter.
				if (e.key.length === 1 && /\S/.test(e.key)) {
					const list = items();
					const start = list.indexOf(document.activeElement as HTMLElement);
					for (let k = 1; k <= list.length; k++) {
						const cand = list[(start + k) % list.length];
						if (cand.textContent?.trim().toLowerCase().startsWith(e.key.toLowerCase())) {
							cand.focus();
							break;
						}
					}
				}
				return;
			}
		}
		e.preventDefault();
		e.stopPropagation();
	}

	function onWindowPointerDown(e: PointerEvent) {
		if (!menu || !el || el.contains(e.target as Node)) return;
		// A menu button toggles its own menu on click; let it.
		const opener = menu.opener;
		if (opener?.hasAttribute('aria-haspopup') && opener.contains(e.target as Node)) return;
		ui.closeMenu(false);
	}
	function onWindowChange() {
		if (menu) ui.closeMenu(false);
	}
</script>

<svelte:window
	onpointerdowncapture={onWindowPointerDown}
	onresize={onWindowChange}
	onblur={onWindowChange}
/>

{#if menu}
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		bind:this={el}
		class="menu"
		class:ready={pos.ready}
		role="menu"
		tabindex="-1"
		aria-label={menu.label}
		style="left:{pos.x}px; top:{pos.y}px"
		{onkeydown}
		oncontextmenu={(e) => e.preventDefault()}
	>
		{#each menu.items as entry, i (i)}
			{#if entry.kind === 'separator'}
				<div class="sep" role="separator"></div>
			{:else}
				{@const Icon = entry.icon}
				<button
					type="button"
					role="menuitem"
					tabindex="-1"
					class="item"
					class:danger={entry.danger}
					aria-disabled={entry.disabled ? 'true' : undefined}
					aria-describedby={entry.hint ? `${uid}-hint-${i}` : undefined}
					onclick={() => choose(entry)}
				>
					<span class="ico" aria-hidden="true">
						{#if Icon}<Icon size={15} />{/if}
					</span>
					<span class="text">
						<span class="label">{entry.label}</span>
						{#if entry.hint}
							<span class="hint" id="{uid}-hint-{i}">{entry.hint}</span>
						{/if}
					</span>
				</button>
			{/if}
		{/each}
	</div>
{/if}

<style>
	.menu {
		position: fixed;
		z-index: 50;
		min-width: 220px;
		max-width: 300px;
		padding: 5px;
		border-radius: var(--r-lg);
		background: var(--glass-strong);
		backdrop-filter: blur(18px) saturate(1.3);
		box-shadow: var(--shadow-pop);
		opacity: 0;
		transform: translateY(-3px);
	}
	.menu.ready {
		opacity: 1;
		transform: none;
		transition:
			opacity var(--dur-fast),
			transform var(--dur-med) var(--ease-out);
	}
	.item {
		display: flex;
		align-items: flex-start;
		gap: 10px;
		width: 100%;
		padding: 7px 10px;
		border: 0;
		border-radius: var(--r-sm);
		background: transparent;
		text-align: left;
		color: var(--text-1);
		font-size: var(--text-md);
	}
	.item:hover,
	.item:focus-visible {
		background: rgb(255 255 255 / 0.08);
		box-shadow: none;
	}
	.item:focus-visible {
		outline: 2px solid var(--focus);
		outline-offset: -2px;
	}
	.item[aria-disabled='true'] {
		color: var(--text-3);
	}
	.item[aria-disabled='true']:hover {
		background: transparent;
	}
	.item.danger:not([aria-disabled='true']) {
		color: var(--danger);
	}
	.ico {
		display: grid;
		place-items: center;
		width: 16px;
		height: 20px;
		flex: none;
		opacity: 0.85;
	}
	.text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}
	.label {
		line-height: 20px;
	}
	.hint {
		font-size: var(--text-xs);
		color: var(--text-3);
		line-height: 1.35;
	}
	.sep {
		height: 1px;
		margin: 5px 8px;
		background: var(--line-strong);
	}
</style>
