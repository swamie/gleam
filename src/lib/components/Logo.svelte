<!-- The Gleam mark: a flat four-point star in the accent colour. -->
<script lang="ts">
	let { size = 18 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 512 512" aria-hidden="true" focusable="false">
	<path
		fill="var(--accent)"
		d="M256 40c18 136 80 198 216 216-136 18-198 80-216 216-18-136-80-198-216-216 136-18 198-80 216-216z"
	/>
</svg>

<style>
	svg {
		display: block;
		flex: none;
	}
</style>
