<script lang="ts">
	// Particle Editor (like MapGyver2's): the ballet's orbs, forces and lights in a list next to the 3D view.
	// "+" adds an orb group, a force of a given type (Standard, Radial, Axial...) or a light group; clicking a row
	// opens the group in the Inspector and highlights its dancers in the 3D view. Everything goes through the
	// engine's mirrored nodes (Add / Add <Type> / Remove triggers), so the outliner, MIDI mappings and this panel agree.
	import { onDestroy, onMount } from 'svelte';
	import { sendSetParamIntent } from 'golden_ui/store/ui-intents';
	import View3D from './View3D.svelte';
	import CameraPanel from './CameraPanel.svelte';
	import { displayName, groupFocus, KIND_ICON, PARTS, type GroupPart } from './groups.svelte';
	import {
		ancestors,
		balletOutline,
		listEngines,
		selectNode,
		selectedNodeId,
		type BalletCategory,
		type BalletItem
	} from './engines';

	let { panelApi }: { panelApi?: { observeVisibility?: (l: (v: boolean) => void) => () => void } } = $props();

	/** OrbVFX reads 4 force buffers: a 5th force group acts on no particle. */
	const FORCE_SLOTS = 4;
	const STORE = 'oxipital.particleEditor';

	let categories = $state<BalletCategory[]>([]);
	let selected = $state<number | null>(null);
	let connected = $state(false);
	let query = $state('');
	let menu = $state<BalletCategory['kind'] | null>(null);
	let streamGroups = $state<string[]>([]);
	let saved = (() => {
		try {
			return JSON.parse(localStorage.getItem(STORE) ?? '{}') as { collapsed?: string[]; camera?: boolean };
		} catch {
			return {};
		}
	})();
	let collapsed = $state<string[]>(saved.collapsed ?? []);
	let showCamera = $state(saved.camera ?? true);
	let timer: ReturnType<typeof setInterval> | undefined;

	$effect(() => {
		localStorage.setItem(STORE, JSON.stringify({ collapsed, camera: showCamera }));
	});

	function refresh() {
		const engine = listEngines()[0];
		connected = engine?.connected ?? false;
		categories = engine ? balletOutline(engine.id) : [];
		selected = selectedNodeId();
		if (groupFocus.node != null && selected !== groupFocus.node) {
			groupFocus.node = null;
			groupFocus.part = 'root';
		}
	}

	onMount(() => {
		refresh();
		timer = setInterval(refresh, 250);
	});
	onDestroy(() => clearInterval(timer));

	/** The ballet item the selection is in (the group itself or one of its fields). */
	let selectedItem = $derived.by(() => {
		const chain = new Set(ancestors(selected));
		for (const c of categories) for (const i of c.items) if (chain.has(i.id)) return i;
		return null;
	});
	let highlight = $derived(selectedItem?.path ?? null);

	const matches = (item: BalletItem) => {
		const q = query.trim().toLowerCase();
		return !q || item.label.toLowerCase().includes(q) || (item.type ?? '').toLowerCase().includes(q);
	};

	function color(path: string): string {
		const index = streamGroups.indexOf(path);
		if (index < 0) return '#666';
		const hue = ((index * 0.61803398875) % 1) * 360;
		return `hsl(${hue.toFixed(0)} 75% 60%)`;
	}

	async function fire(id: number | undefined) {
		if (id == null) return;
		menu = null;
		await sendSetParamIntent(id as never, { kind: 'trigger' }, 'Coalesce');
	}

	let expanded = $state<number[]>([]);
	const isExpanded = (item: BalletItem) => expanded.includes(item.id) || selectedItem?.id === item.id;
	function toggleItem(item: BalletItem) {
		expanded = isExpanded(item) ? expanded.filter((id) => id !== item.id) : [...expanded, item.id];
	}

	function openItem(item: BalletItem, part: GroupPart) {
		groupFocus.node = item.id;
		groupFocus.part = part;
		selectNode(item.id);
	}

	function toggle(kind: string) {
		collapsed = collapsed.includes(kind) ? collapsed.filter((k) => k !== kind) : [...collapsed, kind];
	}

	function closeMenu(event: MouseEvent) {
		if (!(event.target as Element).closest?.('.add-menu, .add')) menu = null;
	}
</script>

<svelte:window onclick={closeMenu} />

<section class="editor">
	<aside class="outliner" aria-label="Ballet">
		<input class="search" type="search" placeholder="Search ballet…" bind:value={query} />
		{#if !categories.length}
			<p class="empty">
				{connected ? 'No orb, force or light manager in the scene.' : 'Unity not connected (Play mode?).'}
			</p>
		{/if}
		{#each categories as category (category.kind)}
			{@const open = !collapsed.includes(category.kind)}
			<div class="category">
				<header>
					<button class="fold" onclick={() => toggle(category.kind)} aria-expanded={open}>
						<span class="chevron" class:open>▸</span>
						{category.label}
						<span class="count">{category.items.length}</span>
					</button>
					{#if category.kind === 'forces'}
						<span
							class="slots"
							class:full={category.items.length > FORCE_SLOTS}
							title="The orbs' VFX reads {FORCE_SLOTS} force groups: the next ones act on no particle">
							{Math.min(category.items.length, FORCE_SLOTS)}/{FORCE_SLOTS}
						</span>
					{/if}
					<button
						class="icon"
						title="Remove the last {category.label.toLowerCase().replace(/s$/, '')} group"
						disabled={!category.items.length || category.remove == null}
						onclick={() => fire(category.remove)}>−</button>
					<button
						class="icon add"
						title="Add"
						disabled={category.add == null}
						onclick={() =>
							category.typed.length ? (menu = menu === category.kind ? null : category.kind) : fire(category.add)}
						>+</button>
				</header>
				{#if menu === category.kind}
					<div class="add-menu" role="menu">
						<button role="menuitem" onclick={() => fire(category.add)}>Standard Force</button>
						{#each category.typed as [type, id] (type)}
							<button role="menuitem" onclick={() => fire(id)}>{type}</button>
						{/each}
					</div>
				{/if}
				{#if open}
					<ul role="tree">
						{#each category.items as item, index (item.id)}
							{#if matches(item)}
								{@const noSlot = category.kind === 'forces' && index >= FORCE_SLOTS}
								<li role="treeitem" aria-selected={selectedItem?.id === item.id} aria-expanded={isExpanded(item)}>
									<div
										class="row"
										class:selected={selectedItem?.id === item.id && (groupFocus.node !== item.id || groupFocus.part === 'root')}
										class:noslot={noSlot}>
										<button class="chev" class:open={isExpanded(item)} onclick={() => toggleItem(item)} aria-label="Expand">▸</button>
										<button
											class="label"
											onclick={() => openItem(item, 'root')}
											title={noSlot
												? `${displayName(item.label)}: no force slot left in the orbs' VFX (${FORCE_SLOTS} max), it acts on no particle`
												: `${displayName(item.label)}: open in the Inspector`}>
											<span class="kind" style:color={color(item.path)}>{KIND_ICON[category.kind]}</span>
											<span class="name">{displayName(item.label)}</span>
											{#if item.type}<span class="tag">{item.type}</span>{/if}
											{#if noSlot}<span class="warn">⚠</span>{/if}
											{#if item.dancers !== undefined}
												<span class="dancers" title="Members">{Math.round(item.dancers)}</span>
											{/if}
										</button>
									</div>
									{#if isExpanded(item)}
										{#each PARTS[category.kind] as p (p.part)}
											<button
												class="row child"
												class:selected={groupFocus.node === item.id && groupFocus.part === p.part}
												onclick={() => openItem(item, p.part)}>
												<span class="part-icon">{p.icon}</span><span class="name">{p.label}</span>
											</button>
										{/each}
									{/if}
								</li>
							{/if}
						{/each}
					</ul>
				{/if}
			</div>
		{/each}
		<div class="footer">
			<label title="Show what Unity's camera renders in a corner of the 3D view">
				<input type="checkbox" bind:checked={showCamera} /> Camera preview
			</label>
		</div>
	</aside>
	<div class="viewport">
		<View3D {panelApi} {highlight} legend={false} onGroups={(g) => (streamGroups = g)} />
		{#if showCamera}
			<div class="camera">
				<CameraPanel {panelApi} />
			</div>
		{/if}
	</div>
</section>

<style>
	.editor {
		display: flex;
		width: 100%;
		height: 100%;
		min-height: 0;
		font: 12px system-ui, sans-serif;
		color: var(--gc-color-text, #ddd);
	}
	.outliner {
		display: flex;
		flex-direction: column;
		gap: 0.3rem;
		width: clamp(11rem, 26%, 17rem);
		flex: none;
		min-height: 0;
		overflow: auto;
		padding: 0.3rem;
		background: var(--gc-color-panel, #15151c);
		border-right: 1px solid #8da6c326;
	}
	.search {
		width: 100%;
		box-sizing: border-box;
		font: inherit;
		padding: 3px 6px;
		border-radius: 4px;
		border: 1px solid #8da6c340;
		background: #0006;
		color: inherit;
	}
	.empty {
		opacity: 0.6;
		margin: 0.5rem 0.2rem;
	}
	.category header {
		display: flex;
		align-items: center;
		gap: 2px;
		margin-top: 0.2rem;
	}
	.fold {
		flex: 1;
		display: flex;
		align-items: center;
		gap: 5px;
		text-align: left;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		font-size: 11px;
		opacity: 0.85;
	}
	.chevron {
		display: inline-block;
		transition: transform 0.1s;
	}
	.chevron.open {
		transform: rotate(90deg);
	}
	.count,
	.dancers {
		opacity: 0.55;
		font-weight: 400;
	}
	.slots {
		font-size: 10px;
		padding: 0 4px;
		border-radius: 3px;
		background: #ffffff14;
		opacity: 0.8;
	}
	.slots.full {
		background: #c8641e55;
	}
	button {
		font: inherit;
		color: inherit;
		background: none;
		border: none;
		cursor: pointer;
		padding: 2px 4px;
		border-radius: 3px;
	}
	button:hover:not(:disabled) {
		background: color-mix(in srgb, var(--gc-color-text, #fff) 12%, transparent);
	}
	button:disabled {
		opacity: 0.3;
		cursor: default;
	}
	.icon {
		width: 1.4rem;
		font-size: 14px;
		line-height: 1;
	}
	.category {
		position: relative;
	}
	.add-menu {
		position: absolute;
		right: 0;
		top: 1.6rem;
		z-index: 5;
		display: flex;
		flex-direction: column;
		min-width: 9rem;
		padding: 3px;
		background: var(--gc-color-panel, #1c1c26);
		border: 1px solid #8da6c340;
		border-radius: 5px;
		box-shadow: 0 4px 16px #0008;
	}
	.add-menu button {
		text-align: left;
		padding: 4px 8px;
	}
	ul {
		list-style: none;
		margin: 0;
		padding: 0;
	}
	.row {
		width: 100%;
		box-sizing: border-box;
		display: flex;
		align-items: center;
		gap: 0;
		text-align: left;
		padding: 0;
		border-radius: 3px;
		min-height: 1.6rem;
	}
	.row .label {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 6px;
		padding: 3px 6px 3px 2px;
		text-align: left;
	}
	.chev {
		width: 1.2rem;
		flex: none;
		padding: 0;
		font-size: 9px;
		opacity: 0.6;
		transition: transform 0.1s;
	}
	.chev.open {
		transform: rotate(90deg);
	}
	.kind {
		width: 1rem;
		text-align: center;
		flex: none;
	}
	.row.child {
		gap: 6px;
		padding: 3px 6px 3px calc(1.2rem + 1rem + 6px);
	}
	.row.selected {
		background: color-mix(in srgb, var(--gc-color-selection, #4a7dff) 28%, transparent);
	}
	.part-icon {
		color: var(--gc-color-selection, #c06bff);
		width: 1rem;
		text-align: center;
		flex: none;
	}
	.row.noslot .name {
		opacity: 0.5;
	}
	.name {
		flex: 1;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.tag {
		font-size: 10px;
		padding: 0 4px;
		border-radius: 3px;
		background: #ffffff18;
	}
	.warn {
		color: #f0a040;
	}
	.footer {
		margin-top: auto;
		padding-top: 0.4rem;
		opacity: 0.8;
	}
	.footer label {
		display: flex;
		gap: 5px;
		align-items: center;
		cursor: pointer;
	}
	.viewport {
		position: relative;
		flex: 1;
		min-width: 0;
		min-height: 0;
	}
	.camera {
		position: absolute;
		right: 8px;
		bottom: 8px;
		width: clamp(10rem, 30%, 22rem);
		aspect-ratio: 16 / 9;
		border: 1px solid #8da6c340;
		border-radius: 4px;
		overflow: hidden;
		box-shadow: 0 4px 16px #0008;
	}
</style>
