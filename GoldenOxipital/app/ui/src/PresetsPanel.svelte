<script lang="ts">
	// Presets panel (MapGyver2-like): a grid of the presets saved in Unity, with their thumbnails, in folders.
	// Click: load (with the Presets folder's transition time). Drag a preset onto a folder (or "..") to move it.
	// Everything goes through the engine's Presets parameters, so the inspector, MIDI mappings and this panel agree.
	import { onDestroy, onMount } from 'svelte';
	import { sendSetParamIntent } from 'golden_ui/store/ui-intents';
	import { listEngines, presetParam, queryPresets, queryThumbnail, type PresetEntry, type PresetShelf } from './engines';

	let shelf = $state<PresetShelf | null>(null);
	let engineId = $state<number | null>(null);
	let folder = $state(''); // '' = top, else "Act 1" or "Act 1/Part A"
	let thumbs = $state<Record<string, { stamp: string; url: string }>>({});
	let newName = $state('');
	let newFolder = $state('');
	let armedDelete = $state<string | null>(null);
	let dragged = $state<string | null>(null);
	let dropTarget = $state<string | null>(null);
	let timer: ReturnType<typeof setInterval> | undefined;
	let busy = false;

	const parentOf = (path: string) => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '');
	const baseName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

	let subFolders = $derived((shelf?.folders ?? []).filter((f) => parentOf(f) === folder));
	let presets = $derived((shelf?.presets ?? []).filter((p) => parentOf(p.name) === folder));
	let crumbs = $derived(folder ? folder.split('/') : []);

	async function refresh() {
		if (busy) return;
		busy = true;
		try {
			const engine = listEngines()[0];
			engineId = engine?.id ?? null;
			if (engineId == null) {
				shelf = null;
				return;
			}
			const next = await queryPresets(engineId);
			if (!next) return;
			shelf = next;
			if (folder && !next.folders.includes(folder)) folder = '';
			for (const p of next.presets) {
				if (!p.thumbnail || thumbs[p.name]?.stamp === p.thumbnail) continue;
				const t = await queryThumbnail(engineId, p.name).catch(() => null);
				if (t) thumbs = { ...thumbs, [p.name]: { stamp: t.stamp, url: `data:image/jpeg;base64,${t.jpeg}` } };
			}
		} catch {
			// the engine is being rebuilt: next poll
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		void refresh();
		timer = setInterval(refresh, 1000);
	});
	onDestroy(() => clearInterval(timer));

	async function setParam(key: string, value: Parameters<typeof sendSetParamIntent>[1]) {
		if (engineId == null) return false;
		const id = presetParam(engineId, key);
		if (id == null) return false;
		return sendSetParamIntent(id as never, value, 'Coalesce');
	}
	const fire = (key: string) => setParam(key, { kind: 'trigger' });
	const select = (name: string) => setParam('preset', { kind: 'enum', value: name });
	const setText = (value: string) => setParam('new_name', { kind: 'str', value });

	async function load(p: PresetEntry) {
		await select(p.name);
		await fire('load');
		setTimeout(refresh, 300);
	}
	async function snapshot(p: PresetEntry) {
		await select(p.name);
		await fire('snapshot');
		setTimeout(refresh, 500);
	}
	async function remove(name: string) {
		if (armedDelete !== name) {
			armedDelete = name;
			setTimeout(() => armedDelete === name && (armedDelete = null), 3000);
			return;
		}
		armedDelete = null;
		await select(name);
		await fire('delete');
		setTimeout(refresh, 300);
	}
	async function save() {
		const name = newName.trim().replace(/^\/+|\/+$/g, '');
		if (!name) return;
		await setText(folder ? `${folder}/${name}` : name);
		await fire('save');
		newName = '';
		setTimeout(refresh, 600);
	}
	async function makeFolder() {
		const name = newFolder.trim().replace(/^\/+|\/+$/g, '');
		if (!name) return;
		await setText(folder ? `${folder}/${name}` : name);
		await fire('new_folder');
		newFolder = '';
		setTimeout(refresh, 300);
	}
	async function moveInto(target: string) {
		const name = dragged;
		dragged = dropTarget = null;
		if (!name || parentOf(name) === target) return;
		await select(name);
		await setText(`${target}/`);
		await fire('move_preset');
		setTimeout(refresh, 300);
	}

	const dropZone = (target: string) => ({
		ondragover: (e: DragEvent) => {
			if (!dragged) return;
			e.preventDefault();
			dropTarget = target;
		},
		ondragleave: () => dropTarget === target && (dropTarget = null),
		ondrop: (e: DragEvent) => {
			e.preventDefault();
			void moveInto(target);
		}
	});
</script>

<div class="presets">
	<div class="bar">
		<button class="crumb" class:current={!folder} onclick={() => (folder = '')}>Presets</button>
		{#each crumbs as c, i}
			<span class="sep">/</span>
			<button class="crumb" class:current={i === crumbs.length - 1} onclick={() => (folder = crumbs.slice(0, i + 1).join('/'))}>{c}</button>
		{/each}
		<span class="grow"></span>
		{#if shelf}<span class="time" title="Transition time (Presets folder of the engine)">{shelf.time.toFixed(1)} s</span>{/if}
		<span class="dot" class:on={shelf?.connected} title={shelf?.connected ? 'Unity connected' : 'Unity not connected'}></span>
	</div>
	<div class="bar">
		<input placeholder="New preset name" bind:value={newName} onkeydown={(e) => e.key === 'Enter' && save()} />
		<button onclick={save} disabled={!newName.trim() || !shelf?.connected} title="Saves the scene here, with a snapshot of the Game view">Save</button>
		<input class="small" placeholder="New folder" bind:value={newFolder} onkeydown={(e) => e.key === 'Enter' && makeFolder()} />
		<button onclick={makeFolder} disabled={!newFolder.trim() || !shelf?.connected}>+ Folder</button>
	</div>

	{#if engineId == null}
		<div class="empty">No Oxipital Engine in this project.</div>
	{:else}
		<div class="grid">
			{#if folder}
				<button class="tile folder" class:drop={dropTarget === parentOf(folder) && dragged} onclick={() => (folder = parentOf(folder))} {...dropZone(parentOf(folder))}>
					<div class="icon">↰</div>
					<div class="name">..</div>
				</button>
			{/if}
			{#each subFolders as f (f)}
				<div class="tile folder" class:drop={dropTarget === f} role="button" tabindex="0" onclick={() => (folder = f)} onkeydown={(e) => e.key === 'Enter' && (folder = f)} {...dropZone(f)}>
					<div class="icon">📁</div>
					<div class="name">{baseName(f)}</div>
					<button class="x" class:armed={armedDelete === f + '/'} title="Delete this folder (empty folders only)" onclick={(e) => { e.stopPropagation(); void remove(f + '/'); }}>{armedDelete === f + '/' ? 'Delete?' : '✕'}</button>
				</div>
			{/each}
			{#each presets as p (p.name)}
				<div
					class="tile preset"
					class:selected={shelf?.selected === p.name}
					role="button"
					tabindex="0"
					draggable="true"
					title={`${p.name}${p.scope !== '/' ? ' (group preset: ' + p.scope + ')' : ''}\nSaved ${p.saved}\nClick to load`}
					ondragstart={(e) => { dragged = p.name; e.dataTransfer?.setData('text/plain', p.name); }}
					ondragend={() => (dragged = dropTarget = null)}
					onclick={() => load(p)}
					onkeydown={(e) => e.key === 'Enter' && load(p)}>
					{#if thumbs[p.name]}
						<img src={thumbs[p.name].url} alt={p.name} draggable="false" />
					{:else}
						<div class="noimg">{baseName(p.name).slice(0, 1).toUpperCase()}</div>
					{/if}
					<div class="name">{baseName(p.name)}{#if p.scope !== '/'}<span class="scope">group</span>{/if}</div>
					<div class="actions">
						<button title="Snapshot: new thumbnail from Unity's Game view" onclick={(e) => { e.stopPropagation(); void snapshot(p); }}>📷</button>
						<button class:armed={armedDelete === p.name} title="Delete" onclick={(e) => { e.stopPropagation(); void remove(p.name); }}>{armedDelete === p.name ? 'Delete?' : '✕'}</button>
					</div>
				</div>
			{/each}
			{#if !subFolders.length && !presets.length && !folder}
				<div class="empty">No preset yet: name one above and Save.</div>
			{/if}
		</div>
	{/if}
</div>

<style>
	.presets {
		position: relative;
		width: 100%;
		height: 100%;
		display: flex;
		flex-direction: column;
		font-size: 0.75rem;
		overflow: hidden;
	}
	.bar {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		padding: 0.35rem 0.5rem;
		border-bottom: 1px solid rgba(255, 255, 255, 0.06);
	}
	.grow {
		flex: 1;
	}
	.crumb {
		background: none;
		border: none;
		color: inherit;
		opacity: 0.65;
		cursor: pointer;
		padding: 0.1rem 0.2rem;
		font-size: 0.75rem;
	}
	.crumb.current {
		opacity: 1;
		font-weight: 600;
	}
	.sep {
		opacity: 0.4;
	}
	.time {
		opacity: 0.6;
	}
	.dot {
		width: 0.5rem;
		height: 0.5rem;
		border-radius: 50%;
		background: #a33;
	}
	.dot.on {
		background: #3c6;
	}
	input {
		flex: 1;
		min-width: 4rem;
		background: rgba(0, 0, 0, 0.3);
		border: 1px solid rgba(255, 255, 255, 0.1);
		border-radius: 0.3rem;
		color: inherit;
		padding: 0.25rem 0.4rem;
		font-size: 0.75rem;
	}
	input.small {
		flex: 0.6;
	}
	.bar > button,
	.actions button,
	.x {
		background: rgba(255, 255, 255, 0.08);
		border: 1px solid rgba(255, 255, 255, 0.1);
		border-radius: 0.3rem;
		color: inherit;
		padding: 0.2rem 0.5rem;
		cursor: pointer;
		font-size: 0.72rem;
	}
	.bar > button:disabled {
		opacity: 0.4;
		cursor: default;
	}
	.grid {
		flex: 1;
		overflow: auto;
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(9.5rem, 1fr));
		gap: 0.6rem;
		padding: 0.6rem;
		align-content: start;
	}
	.tile {
		position: relative;
		display: flex;
		flex-direction: column;
		background: rgba(255, 255, 255, 0.04);
		border: 1px solid rgba(255, 255, 255, 0.08);
		border-radius: 0.45rem;
		overflow: hidden;
		cursor: pointer;
		color: inherit;
		padding: 0;
		text-align: left;
		font-size: 0.75rem;
	}
	.tile:hover {
		border-color: rgba(255, 255, 255, 0.25);
	}
	.tile.selected {
		border-color: #c33bd6;
		box-shadow: 0 0 0 1px #c33bd6;
	}
	.tile.drop {
		border-color: #3c9;
		box-shadow: 0 0 0 2px #3c9;
	}
	.tile img,
	.noimg,
	.icon {
		width: 100%;
		aspect-ratio: 16 / 9;
		object-fit: cover;
		display: flex;
		align-items: center;
		justify-content: center;
		background: #0b0b10;
	}
	.noimg {
		font-size: 1.6rem;
		opacity: 0.35;
	}
	.icon {
		font-size: 1.8rem;
		background: transparent;
	}
	.name {
		padding: 0.3rem 0.45rem;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.scope {
		margin-left: 0.35rem;
		font-size: 0.6rem;
		opacity: 0.6;
		border: 1px solid rgba(255, 255, 255, 0.2);
		border-radius: 0.2rem;
		padding: 0 0.2rem;
	}
	.actions,
	.x {
		position: absolute;
		top: 0.25rem;
		right: 0.25rem;
		display: none;
		gap: 0.2rem;
	}
	.tile:hover .actions,
	.tile:hover .x {
		display: flex;
	}
	.armed {
		background: #a33 !important;
		display: flex !important;
	}
	.empty {
		padding: 1rem;
		opacity: 0.6;
	}
</style>
