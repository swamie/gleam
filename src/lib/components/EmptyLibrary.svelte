<!-- First run: nothing in the library yet. -->
<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import { ui } from '$lib/state/ui.svelte';
</script>

<section class="empty" aria-labelledby="welcome-h">
	<div class="card">
		<img class="logo" src="/gleam.svg" alt="" width="76" height="76" />
		<h1 id="welcome-h">Welcome to Gleam</h1>
		<p class="lead">
			All the games on this PC in one library. Gleam finds what Steam, Epic Games, Battle.net and Riot Games have
			installed, and you can add any other game yourself.
		</p>
		<button type="button" class="btn btn-primary cta" onclick={() => ui.openDialog({ kind: 'add', tab: 'import' })}>
			<Download size={17} aria-hidden="true" />Import from launchers
		</button>
		<p class="alt">
			Or
			<button type="button" class="link" onclick={() => ui.openDialog({ kind: 'add', tab: 'manual' })}
				>add a game manually</button
			>
			·
			<button type="button" class="link" onclick={() => ui.openDialog({ kind: 'add', tab: 'scan' })}
				>scan folders</button
			>
		</p>
		<p class="promise">Gleam only reads and launches your games. It never moves or edits their files.</p>
	</div>
</section>

<style>
	.empty {
		position: relative;
		z-index: 1;
		flex: 1;
		display: grid;
		place-items: center;
		padding: 32px;
		overflow-y: auto;
	}
	.card {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		max-width: 520px;
		animation: rise var(--dur-slow) var(--ease-out);
	}
	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(12px);
		}
	}
	.logo {
		margin-bottom: 22px;
		border-radius: 20px;
		filter: drop-shadow(0 12px 40px rgb(255 138 92 / 0.35));
	}
	h1 {
		margin: 0 0 12px;
		font-family: var(--font-display);
		font-size: 44px;
		font-weight: 600;
		font-variation-settings: 'SOFT' 80;
		letter-spacing: -0.02em;
		line-height: 1.05;
	}
	.lead {
		margin: 0 0 26px;
		color: var(--text-2);
		font-size: var(--text-lg);
		line-height: 1.6;
	}
	.cta {
		height: 46px;
		padding: 0 24px;
		font-size: 15px;
		border-radius: 11px;
		box-shadow: 0 10px 30px -10px rgb(255 138 92 / 0.65);
	}
	.alt {
		margin: 18px 0 0;
		color: var(--text-3);
	}
	.link {
		padding: 0 2px;
		border: 0;
		background: transparent;
		color: var(--accent-text);
		border-radius: 3px;
	}
	.link:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	.promise {
		margin: 36px 0 0;
		color: var(--text-3);
		font-size: var(--text-sm);
	}
</style>
