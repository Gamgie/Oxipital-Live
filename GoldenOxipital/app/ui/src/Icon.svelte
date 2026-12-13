<script lang="ts">
	import type { BalletIcon } from './balletIcons';
	let { icon, size = 16 }: { icon: BalletIcon; size?: number } = $props();
</script>

<svg
	width={size}
	height={size}
	viewBox="0 0 16 16"
	fill="none"
	stroke={icon.color}
	stroke-width={icon.fill === false ? 2.6 : 1.5}
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"><path d={icon.path} /></svg>
