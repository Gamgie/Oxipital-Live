<script lang="ts">
	// 3D view of the Oxipital scene: every dancer (orbs, forces, lights) and the main camera, streamed by Unity's
	// LiveServer (binary position stream, see Oxipital Live's PROTOCOL.md). The page connects to Unity itself, so
	// the positions do not go through the Golden engine.
	import { onDestroy, onMount } from 'svelte';
	import * as THREE from 'three';
	import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
	import { listEngines, nodeForPath, pollStream, selectNode, type EngineInfo } from './engines';

	let {
		panelApi,
		highlight = null,
		legend = true,
		onGroups
	}: {
		panelApi?: { observeVisibility?: (l: (v: boolean) => void) => () => void };
		/** Address of the selected group (Particle Editor): the other groups are dimmed. */
		highlight?: string | null;
		legend?: boolean;
		/** Called with the streamed group addresses when they change (their colours follow this order). */
		onGroups?: (groups: string[]) => void;
	} = $props();

	const STRIDE = 40;
	const HEADER = 16;
	const CAMERA_GROUP = 0xffff;

	let container: HTMLDivElement;
	let engines = $state<EngineInfo[]>([]);
	let engineId = $state<number | null>(null);
	let status = $state('Waiting for the engine...');
	let groups = $state<string[]>([]);
	let counts = $state<number[]>([]);
	let itemCount = $state(0);
	let fps = $state(0);
	let visible = true;

	let renderer: THREE.WebGLRenderer;
	let scene: THREE.Scene;
	let camera: THREE.PerspectiveCamera;
	let controls: OrbitControls;
	let points: THREE.Points;
	let geometry: THREE.BufferGeometry;
	let capacity = 0;
	let positions = new Float32Array(0);
	let colors = new Float32Array(0);
	let sizes = new Float32Array(0);
	let itemGroups = new Uint16Array(0);
	let unityCamera: THREE.PerspectiveCamera;
	let cameraHelper: THREE.CameraHelper;
	let frame = 0;
	let resizeObserver: ResizeObserver | null = null;
	let pollTimer: ReturnType<typeof setInterval> | null = null;
	let stopVisibility: (() => void) | null = null;
	let framesReceived = 0;
	let fpsClock = performance.now();
	let fittedOnce = false;

	function groupColor(index: number): THREE.Color {
		return new THREE.Color().setHSL((index * 0.61803398875) % 1, 0.75, 0.6);
	}

	function cssColor(index: number): string {
		return '#' + groupColor(index).getHexString();
	}

	function shortName(path: string): string {
		const parts = path.split('/').filter(Boolean);
		return (parts.at(-1) ?? path).replaceAll('_', ' ');
	}

	function ensureCapacity(count: number) {
		if (count <= capacity) return;
		capacity = Math.max(1024, 1 << Math.ceil(Math.log2(count)));
		positions = new Float32Array(capacity * 3);
		colors = new Float32Array(capacity * 3);
		sizes = new Float32Array(capacity);
		itemGroups = new Uint16Array(capacity);
		geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3).setUsage(THREE.DynamicDrawUsage));
		geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3).setUsage(THREE.DynamicDrawUsage));
		geometry.setAttribute('size', new THREE.BufferAttribute(sizes, 1).setUsage(THREE.DynamicDrawUsage));
	}

	function readFrame(buffer: ArrayBuffer) {
		const view = new DataView(buffer);
		if (buffer.byteLength < HEADER || view.getUint32(0, true) !== 0x5350584f) return; // "OXPS"
		const count = Math.min(view.getUint32(8, true), Math.floor((buffer.byteLength - HEADER) / STRIDE));
		ensureCapacity(count);
		const perGroup = new Array(groups.length).fill(0);
		let n = 0;
		for (let i = 0; i < count; i++) {
			const o = HEADER + i * STRIDE;
			const group = view.getUint16(o, true);
			// Unity is left-handed (z forward): mirror z
			const x = view.getFloat32(o + 4, true);
			const y = view.getFloat32(o + 8, true);
			const z = -view.getFloat32(o + 12, true);
			if (group === CAMERA_GROUP) {
				unityCamera.position.set(x, y, z);
				unityCamera.quaternion.set(
					-view.getFloat32(o + 16, true),
					-view.getFloat32(o + 20, true),
					view.getFloat32(o + 24, true),
					view.getFloat32(o + 28, true)
				);
				const fov = view.getFloat32(o + 32, true);
				if (fov > 0 && Math.abs(unityCamera.fov - fov) > 0.01) {
					unityCamera.fov = fov;
					unityCamera.updateProjectionMatrix();
				}
				unityCamera.updateMatrixWorld();
				cameraHelper.visible = true;
				cameraHelper.update();
				continue;
			}
			const scale = Math.abs(view.getFloat32(o + 32, true));
			const intensity = view.getFloat32(o + 36, true);
			positions[n * 3] = x;
			positions[n * 3 + 1] = y;
			positions[n * 3 + 2] = z;
			const c = groupColor(group);
			const dim = highlight != null && groups[group] !== highlight;
			const k = (0.35 + 0.65 * Math.min(1, Math.max(0, intensity))) * (dim ? 0.18 : 1);
			colors[n * 3] = c.r * k;
			colors[n * 3 + 1] = c.g * k;
			colors[n * 3 + 2] = c.b * k;
			sizes[n] = Math.max(0.02, scale) * (0.4 + 0.6 * Math.min(1, Math.max(0, intensity))) * (highlight != null && !dim ? 1.6 : 1);
			itemGroups[n] = group;
			if (group < perGroup.length) perGroup[group]++;
			n++;
		}
		geometry.setDrawRange(0, n);
		for (const name of ['position', 'color', 'size']) {
			const attribute = geometry.getAttribute(name) as THREE.BufferAttribute | undefined;
			if (attribute) attribute.needsUpdate = true;
		}
		geometry.computeBoundingSphere();
		itemCount = n;
		counts = perGroup;
		framesReceived++;
		if (!fittedOnce && n > 0) {
			fittedOnce = true;
			fit();
		}
	}

	function fit() {
		const sphere = geometry.boundingSphere;
		if (!sphere || itemCount === 0) return;
		const radius = Math.max(sphere.radius, 4);
		controls.target.copy(sphere.center);
		const direction = new THREE.Vector3(0.6, 0.45, 1).normalize();
		camera.position.copy(sphere.center).addScaledVector(direction, radius * 2.4);
		camera.near = radius / 200;
		camera.far = radius * 200;
		camera.updateProjectionMatrix();
		controls.update();
	}

	let pollingEngine: number | null = null;
	let lastSequence = -1;
	let streamLoop = 0;

	function decode(base64: string): ArrayBuffer {
		const binary = atob(base64);
		const bytes = new Uint8Array(binary.length);
		for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
		return bytes.buffer;
	}

	// The workbench page may only talk to its own host: Golden relays the stream, polled here
	async function runStream(loop: number) {
		while (loop === streamLoop) {
			const engine = engines.find((e) => e.id === engineId);
			const rate = engine?.streamRate ?? 0;
			if (!engine) status = 'No Oxipital Engine in this project';
			else if (rate <= 0) status = 'Stream off (3D View > Stream Rate is 0)';
			else if (!engine.connected) status = 'Unity not connected (Play mode with a LiveServer?)';
			if (engine && rate > 0 && visible) {
				try {
					const reply = await pollStream(engine.id, lastSequence);
					if (reply) {
						if (reply.groups.join('|') !== groups.join('|')) {
							groups = reply.groups;
							onGroups?.(groups);
						}
						if (reply.frame) {
							lastSequence = reply.sequence;
							readFrame(decode(reply.frame));
						}
						if (engine.connected) status = '';
					}
				} catch (error) {
					status = String(error);
				}
			}
			await new Promise((r) => setTimeout(r, 1000 / Math.min(30, Math.max(1, rate || 2))));
		}
	}

	function poll() {
		engines = listEngines();
		if (engineId === null || !engines.some((e) => e.id === engineId)) engineId = engines[0]?.id ?? null;
		if (engineId !== pollingEngine) {
			pollingEngine = engineId;
			lastSequence = -1;
			cameraHelper.visible = false;
			runStream(++streamLoop);
		}
		const now = performance.now();
		fps = Math.round((framesReceived * 1000) / Math.max(1, now - fpsClock));
		framesReceived = 0;
		fpsClock = now;
	}

	function pickGroup(path: string) {
		if (engineId === null) return;
		const node = nodeForPath(engineId, path);
		if (node !== undefined) selectNode(node);
	}

	function onClick(event: MouseEvent) {
		const rect = renderer.domElement.getBoundingClientRect();
		const mouse = new THREE.Vector2(
			((event.clientX - rect.left) / rect.width) * 2 - 1,
			-((event.clientY - rect.top) / rect.height) * 2 + 1
		);
		const raycaster = new THREE.Raycaster();
		raycaster.params.Points = { threshold: (geometry.boundingSphere?.radius ?? 10) / 60 };
		raycaster.setFromCamera(mouse, camera);
		const hit = raycaster.intersectObject(points)[0];
		if (hit?.index !== undefined && groups[itemGroups[hit.index]]) pickGroup(groups[itemGroups[hit.index]]);
	}

	function animate() {
		frame = requestAnimationFrame(animate);
		if (!visible) return;
		controls.update();
		renderer.render(scene, camera);
	}

	function resize() {
		const width = Math.max(1, container.clientWidth);
		const height = Math.max(1, container.clientHeight);
		renderer.setSize(width, height, false);
		camera.aspect = width / height;
		camera.updateProjectionMatrix();
	}

	onMount(() => {
		renderer = new THREE.WebGLRenderer({ antialias: true, alpha: false });
		renderer.setPixelRatio(Math.min(2, window.devicePixelRatio));
		renderer.setClearColor(0x07070c);
		renderer.domElement.style.cssText = 'width:100%;height:100%;display:block';
		container.prepend(renderer.domElement);
		// Double-click on a dancer selects its group in the outliner / inspector
		renderer.domElement.addEventListener('dblclick', onClick);
		scene = new THREE.Scene();
		camera = new THREE.PerspectiveCamera(50, 1, 0.05, 5000);
		camera.position.set(12, 9, 20);
		controls = new OrbitControls(camera, renderer.domElement);
		controls.enableDamping = true;
		const grid = new THREE.GridHelper(40, 40, 0x333355, 0x1a1a2a);
		scene.add(grid);
		scene.add(new THREE.AxesHelper(1.5));
		geometry = new THREE.BufferGeometry();
		ensureCapacity(1024);
		geometry.setDrawRange(0, 0);
		const material = new THREE.ShaderMaterial({
			uniforms: { scale: { value: 600 } },
			vertexShader: `
				attribute float size;
				varying vec3 vColor;
				uniform float scale;
				void main() {
					vColor = color;
					vec4 mv = modelViewMatrix * vec4(position, 1.0);
					gl_PointSize = clamp(size * scale / -mv.z, 2.0, 64.0);
					gl_Position = projectionMatrix * mv;
				}`,
			fragmentShader: `
				varying vec3 vColor;
				void main() {
					float d = length(gl_PointCoord - 0.5);
					if (d > 0.5) discard;
					float a = smoothstep(0.5, 0.1, d);
					gl_FragColor = vec4(vColor * (0.6 + 0.8 * a), a);
				}`,
			vertexColors: true,
			transparent: true,
			depthWrite: false,
			blending: THREE.AdditiveBlending
		});
		points = new THREE.Points(geometry, material);
		points.frustumCulled = false;
		scene.add(points);
		unityCamera = new THREE.PerspectiveCamera(60, 16 / 9, 0.3, 4);
		cameraHelper = new THREE.CameraHelper(unityCamera);
		cameraHelper.visible = false;
		scene.add(cameraHelper);
		resizeObserver = new ResizeObserver(resize);
		resizeObserver.observe(container);
		resize();
		stopVisibility = panelApi?.observeVisibility?.((v) => (visible = v)) ?? null;
		poll();
		pollTimer = setInterval(poll, 1000);
		animate();
	});

	onDestroy(() => {
		cancelAnimationFrame(frame);
		if (pollTimer) clearInterval(pollTimer);
		stopVisibility?.();
		resizeObserver?.disconnect();
		streamLoop++;
		controls?.dispose();
		renderer?.dispose();
	});
</script>

<div class="view" bind:this={container}>
	<div class="overlay top">
		{#if engines.length > 1}
			<select bind:value={engineId}>
				{#each engines as engine (engine.id)}
					<option value={engine.id}>{engine.label}</option>
				{/each}
			</select>
		{/if}
		<button onclick={fit} title="Frame every dancer">Fit</button>
		<span class="stats">{itemCount} dancers · {fps} fps</span>
	</div>
	{#if status}
		<div class="overlay status">{status}</div>
	{/if}
	{#if legend && groups.length}
		<div class="overlay legend">
			{#each groups as group, i (group)}
				<button class="group" onclick={() => pickGroup(group)} title={`${group} (click: select in the inspector)`}>
					<span class="dot" style:background={cssColor(i)}></span>
					{shortName(group)}
					<span class="count">{counts[i] ?? 0}</span>
				</button>
			{/each}
		</div>
	{/if}
</div>

<style>
	.view {
		position: relative;
		width: 100%;
		height: 100%;
		overflow: hidden;
		background: #07070c;
		font: 12px system-ui, sans-serif;
		color: #ddd;
	}
	.overlay {
		position: absolute;
		background: rgba(10, 10, 20, 0.7);
		border-radius: 4px;
		padding: 4px 6px;
	}
	.top {
		top: 6px;
		left: 6px;
		display: flex;
		gap: 6px;
		align-items: center;
	}
	.status {
		top: 50%;
		left: 50%;
		transform: translate(-50%, -50%);
		padding: 8px 12px;
		color: #fc6;
	}
	.legend {
		top: 6px;
		right: 6px;
		display: flex;
		flex-direction: column;
		gap: 2px;
		max-height: calc(100% - 12px);
		overflow: auto;
	}
	.group {
		display: flex;
		align-items: center;
		gap: 6px;
		background: none;
		border: none;
		color: inherit;
		font: inherit;
		cursor: pointer;
		text-align: left;
		padding: 1px 2px;
	}
	.group:hover {
		background: rgba(255, 255, 255, 0.08);
	}
	.dot {
		width: 9px;
		height: 9px;
		border-radius: 50%;
	}
	.count {
		margin-left: auto;
		opacity: 0.6;
		padding-left: 8px;
	}
	button,
	select {
		font: inherit;
	}
	.stats {
		opacity: 0.7;
	}
</style>
