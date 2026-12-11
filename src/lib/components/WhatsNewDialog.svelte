<!--
  "What's new": every version's changes. The newest version is open; older
  ones show a one-line summary and open into the full list.
-->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { GROUP_LABELS, RELEASES, type ChangeLink } from '$lib/changelog';
	import { ui } from '$lib/state/ui.svelte';
	import Modal from './Modal.svelte';

	let { onclose }: { onclose: () => void } = $props();

	const dateFormat = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
	const formatDate = (iso: string) => dateFormat.format(new Date(`${iso}T00:00:00Z`));

	/** Entries can point at a place in Gleam; following one leaves this list. */
	function follow(to: ChangeLink) {
		switch (to) {
			case 'addGames':
				return ui.openDialog({ kind: 'add', tab: 'import' });
			case 'settings':
				return ui.openDialog({ kind: 'settings' });
			case 'checkUpdates':
				return ui.openDialog({ kind: 'update' });
			case 'epicPlaytime':
				return ui.openDialog({ kind: 'epicPlaytime' });
			case 'bugReport':
				return ui.openDialog({ kind: 'bugReport' });
			case 'rateApp':
				return ui.openDialog({ kind: 'rateApp' });
		}
	}
</script>

<Modal title="What’s new" width={620} {onclose}>
	<div class="list" tabindex="-1" data-autofocus>
		{#each RELEASES as release, i (release.version)}
			<details class="rel" open={i === 0}>
				<summary>
					<span class="line">
						<h3>Version {release.version}</h3>
						<span class="date">{formatDate(release.date)}</span>
						<span class="chev" aria-hidden="true"><ChevronRight size={15} /></span>
					</span>
					<span class="sum">{release.summary}</span>
				</summary>
				<div class="body">
					{#each release.groups as group (group.kind)}
						<div class="grp {group.kind}">
							<h4><span class="dot" aria-hidden="true"></span>{GROUP_LABELS[group.kind]}</h4>
							<ul>
								{#each group.items as item (item.text)}
									<li>
										{#if item.lead}<strong>{item.lead}</strong>{' '}{/if}{item.text}
										{#if item.link}
											{@const link = item.link}
											<button type="button" class="go" onclick={() => follow(link.to)}>{link.label} →</button>
										{/if}
									</li>
								{/each}
							</ul>
						</div>
					{/each}
				</div>
			</details>
		{/each}
	</div>
</Modal>

<style>
	.list {
		max-height: min(560px, 68vh);
		margin: -4px -6px 0;
		padding: 0 6px;
		overflow-y: auto;
	}
	/* The list takes focus when the popup opens so the arrow keys scroll it;
	   that needs no ring. */
	.list:focus-visible {
		outline: none;
	}
	.rel + .rel {
		border-top: 1px solid var(--line);
	}
	summary {
		display: block;
		padding: 12px 4px;
		border-radius: var(--r-md);
		cursor: pointer;
		list-style: none;
	}
	/* Keyboard focus ring drawn inside the row, where the list can't clip it. */
	summary:focus-visible {
		outline-offset: -2px;
	}
	summary::-webkit-details-marker {
		display: none;
	}
	summary:hover h3 {
		color: var(--accent);
	}
	.line {
		display: flex;
		align-items: baseline;
		gap: 10px;
	}
	h3 {
		margin: 0;
		font-size: 15px;
		font-weight: 650;
		line-height: 1.3;
	}
	.date {
		color: var(--mute);
		font-size: 13px;
	}
	.chev {
		margin-left: auto;
		align-self: center;
		display: grid;
		color: var(--dim);
		transition: transform var(--dur-fast);
	}
	.rel[open] .chev {
		transform: rotate(90deg);
	}
	.sum {
		display: block;
		margin-top: 3px;
		color: var(--mute);
		font-size: 13px;
		line-height: 1.45;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	/* An open version shows its full list, so the one-line summary steps aside. */
	.rel[open] .sum {
		display: none;
	}
	.body {
		padding: 0 4px 14px;
	}
	.grp + .grp {
		margin-top: 12px;
	}
	h4 {
		display: flex;
		align-items: center;
		gap: 8px;
		margin: 0 0 4px;
		font-size: 13.5px;
		font-weight: 650;
		line-height: 1.3;
	}
	.dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
	}
	.changed .dot {
		background: var(--src-steam, #8fb4ff);
	}
	.fixed .dot {
		background: var(--running, #7fdcb0);
	}
	ul {
		margin: 0;
		padding: 0 0 0 20px;
		list-style: disc;
	}
	li {
		padding: 3px 0;
		color: var(--mute);
		font-size: 14px;
		line-height: 1.6;
	}
	li::marker {
		color: var(--dim);
	}
	strong {
		color: var(--text);
		font-weight: 650;
	}
	.go {
		padding: 0;
		border: 0;
		background: none;
		color: var(--accent);
		font: inherit;
		font-weight: 600;
		white-space: nowrap;
	}
	.go:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}
</style>
