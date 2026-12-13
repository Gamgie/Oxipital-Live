<script lang="ts">
	// Camera panel: what Unity's camera renders (the Spout / projection output), small and a few times a second.
	// Unity sends images only while this panel is shown (polled through Golden: the page cannot reach Unity).
	// Rate and width: Oxipital Engine > 3D View > Camera Preview Rate / Width.
	import { onDestroy, onMount } from 'svelte';
	import { listEngines, pollPreview } from './engines';

	let { panelApi }: { panelApi?: { observeVisibility?: (l: (v: boolean) => void) => () => void } } = $props();

	let url = $state('');
	let size = $state('');
	let status = $state('Waiting for Unity...');
	let fps = $state(0);
	let visible = true;
	let loop = 0;
	let stopVisibility: (() => void) | null = null;

	async function run(token: number) {
		let since = -1;
		let frames = 0;
		let clock = performance.now();
		while (token === loop) {
			const engine = listEngines()[0];
			let rate = 0;
			if (!engine) status = 'No Oxipital Engine in this project';
			else if (!engine.connected) status = 'Unity not connected (Play mode with a LiveServer?)';
			if (engine && visible) {
				try {
					const reply = await pollPreview(engine.id, since);
					if (reply) {
						rate = reply.rate;
						if (rate <= 0) status = 'Preview off (3D View > Camera Preview Rate is 0)';
						else if (reply.jpeg) {
							since = reply.sequence;
							url = `data:image/jpeg;base64,${reply.jpeg}`;
							size = `${reply.width} x ${reply.height}`;
							frames++;
							status = '';
						} else if (engine.connected && !url) status = 'Waiting for the first image...';
					}
				} catch (error) {
					status = String(error);
				}
			}
			const now = performance.now();
			if (now - clock > 1000) {
				fps = Math.round((frames * 1000) / (now - clock));
				frames = 0;
				clock = now;
			}
			await new Promise((r) => setTimeout(r, 1000 / Math.min(30, Math.max(2, rate || 2))));
		}
	}

	onMount(() => {
		stopVisibility = panelApi?.observeVisibility?.((v) => (visible = v)) ?? null;
		void run(++loop);
	});
	onDestroy(() => {
		loop++;
		stopVisibility?.();
	});
</script>

<div class="camera">
	{#if url}
		<img src={url} alt="Unity camera" />
	{/if}
	<div class="bar">
		<span>Camera</span>
		{#if size}<span class="dim">{size} · {fps} fps</span>{/if}
		{#if status}<span class="status">{status}</span>{/if}
	</div>
</div>

<style>
	.camera {
		position: relative;
		width: 100%;
		height: 100%;
		background: #050508;
		display: flex;
		align-items: center;
		justify-content: center;
		overflow: hidden;
	}
	img {
		width: 100%;
		height: 100%;
		object-fit: contain;
		image-rendering: auto;
	}
	.bar {
		position: absolute;
		top: 6px;
		left: 8px;
		right: 8px;
		display: flex;
		gap: 10px;
		font-size: 12px;
		color: #ddd;
		pointer-events: none;
		text-shadow: 0 0 3px #000;
	}
	.dim {
		color: #999;
	}
	.status {
		color: #e9b44c;
	}
</style>
