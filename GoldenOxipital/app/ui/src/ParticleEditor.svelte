<script lang="ts">
	// Particle Editor (like MapGyver2's): the ballet's orbs, forces and lights in a list next to the 3D view.
	// One "+" at the top adds an orb, a force of a given type (Standard, Radial, Axial...) or a light; clicking a row
	// opens the group in the Inspector (its parts are the Inspector's tabs) and highlights its dancers in the 3D view. Everything goes through the
	// engine's mirrored nodes (Add / Add <Type> / Remove triggers), so the outliner, MIDI mappings and this panel agree.
	import { onDestroy, onMount } from 'svelte';
	import { sendSetParamIntent } from 'golden_ui/store/ui-intents';
	import View3D from './View3D.svelte';
	import CameraPanel from './CameraPanel.svelte';
	import { displayName, groupFocus, type GroupPart } from './groups.svelte';
	import { balletIcon, type BalletIcon } from './balletIcons';
	import Icon from './Icon.svelte';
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
	let menu = $state(false);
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
		menu = false;
		await sendSetParamIntent(id as never, { kind: 'trigger' }, 'Coalesce');
	}

	/** The "+" menu: every kind of item the ballet's managers can add. */
	let addItems = $derived.by(() => {
		const out: { label: string; icon: BalletIcon; id: number }[] = [];
		for (const c of categories) {
			if (c.kind === 'forces') {
				if (c.add != null) out.push({ label: 'Standard Force', icon: balletIcon('forces', 'Standard'), id: c.add });
				for (const [type, id] of c.typed) out.push({ label: `${type} Force`, icon: balletIcon('forces', type), id });
			} else if (c.add != null) {
				out.push({ label: c.kind === 'orbs' ? 'Orb' : 'Light', icon: balletIcon(c.kind), id: c.add });
			}
		}
		const order = (l: string) => (l === 'Orb' ? 0 : l === 'Light' ? 2 : 1);
		return out.sort((a, b) => order(a.label) - order(b.label));
	});

	function openItem(item: BalletItem, part: GroupPart) {
		groupFocus.node = item.id;
		groupFocus.part = part;
		selectNode(item.id);
	}

	function toggle(kind: string) {
		collapsed = collapsed.includes(kind) ? collapsed.filter((k) => k !== kind) : [...collapsed, kind];
	}

	function closeMenu(event: MouseEvent) {
		if (!(event.target as Element).closest?.('.add-menu, .add')) menu = false;
	}
</script>

<svelte:window onclick={closeMenu} />

<section class="editor">
	<aside class="outliner" aria-label="Ballet">
		<div class="top">
			<input class="search" type="search" placeholder="Search ballet…" bind:value={query} />
			<button class="add" title="Add an orb, a force or a light" disabled={!addItems.length} onclick={() => (menu = !menu)}>+</button>
			{#if menu}
				<div class="add-menu" role="menu">
					{#each addItems as entry (entry.label)}
						<button role="menuitem" onclick={() => fire(entry.id)}><Icon icon={entry.icon} />{entry.label}</button>
					{/each}
				</div>
			{/if}
		</div>
		{#if !categories.length}
			<p class="empty">
				{connected ? 'No orb, force or light manager in the scene.' : 'Unity not connected (Play mode?).'}
			</p>
		{/if}
		{#each categories as category (category.kind)}
			{@const open = !collapsed.includes(category.kind)}
			<div class="category">
				<button class="fold" onclick={() => toggle(category.kind)} aria-expanded={open}>
					<span class="chevron" class:open>›</span>
					<span class="cat-name">{category.label}</span>
					{#if category.kind === 'forces'}
						<span
							class="slots"
							class:full={category.items.length > FORCE_SLOTS}
							title="The orbs' VFX reads {FORCE_SLOTS} force groups: the next ones act on no particle">
							{Math.min(category.items.length, FORCE_SLOTS)}/{FORCE_SLOTS}
						</span>
					{:else}
						<span class="count">{category.items.length}</span>
					{/if}
				</button>
				{#if open}
					<ul role="tree">
						{#each category.items as item, index (item.id)}
							{#if matches(item)}
								{@const noSlot = category.kind === 'forces' && index >= FORCE_SLOTS}
								{@const last = index === category.items.length - 1}
								<li
									role="treeitem"
									aria-selected={selectedItem?.id === item.id}
									class="row"
									class:selected={selectedItem?.id === item.id}
									class:noslot={noSlot}>
									<button
										class="label"
										onclick={() => openItem(item, 'root')}
										title={noSlot
											? `${displayName(item.label)}: no force slot left in the orbs' VFX (${FORCE_SLOTS} max), it acts on no particle`
											: `${displayName(item.label)}${item.type ? ` (${item.type})` : ''}: open in the Inspector`}>
										<span class="dot" style:background={color(item.path)} title="Its colour in the 3D view"></span>
										<Icon icon={balletIcon(category.kind, item.type)} />
										<span class="name">{displayName(item.label)}</span>
										{#if noSlot}<span class="warn">⚠</span>{/if}
										{#if item.dancers !== undefined}
											<span class="dancers" title="Members">{Math.round(item.dancers)}</span>
										{/if}
									</button>
									{#if last && category.remove != null}
										<button class="remove" title="Remove {displayName(item.label)}" onclick={() => fire(category.remove)}>×</button>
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
		font: 13px/1.35 Inter, 'Segoe UI', system-ui, sans-serif;
		color: #d6dbe4;
	}
	.outliner {
		display: flex;
		flex-direction: column;
		gap: 2px;
		width: clamp(12rem, 28%, 18rem);
		flex: none;
		min-height: 0;
		overflow: auto;
		padding: 6px;
		background: var(--gc-color-panel, #15151c);
		border-right: 1px solid #8da6c326;
	}
	.top {
		position: relative;
		display: flex;
		gap: 6px;
		align-items: center;
		margin-bottom: 4px;
	}
	.search {
		flex: 1;
		min-width: 0;
		box-sizing: border-box;
		font: inherit;
		padding: 4px 8px;
		border-radius: 5px;
		border: 1px solid #8da6c340;
		background: #0006;
		color: inherit;
	}
	button {
		font: inherit;
		color: inherit;
		background: none;
		border: none;
		cursor: pointer;
		padding: 0;
		border-radius: 4px;
	}
	button:disabled {
		opacity: 0.3;
		cursor: default;
	}
	.add {
		flex: none;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		background: var(--gc-color-selection, #c044b8);
		color: #fff;
		font-size: 16px;
		line-height: 22px;
		font-weight: 600;
	}
	.add:hover:not(:disabled) {
		filter: brightness(1.2);
	}
	.add-menu {
		position: absolute;
		right: 0;
		top: 28px;
		z-index: 20;
		display: flex;
		flex-direction: column;
		min-width: 12rem;
		padding: 4px;
		background: #1e1e26;
		border: 1px solid #8da6c340;
		border-radius: 6px;
		box-shadow: 0 6px 20px #000a;
	}
	.add-menu button {
		display: flex;
		align-items: center;
		justify-content: flex-start;
		gap: 10px;
		text-align: left;
		padding: 5px 10px;
	}
	.add-menu button:hover,
	.fold:hover,
	.row:hover {
		background: color-mix(in srgb, var(--gc-color-text, #fff) 9%, transparent);
	}
	.empty {
		opacity: 0.6;
		margin: 0.5rem 0.2rem;
	}
	.fold {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 6px;
		padding: 4px 4px;
		margin-top: 4px;
		text-align: left;
		font-weight: 500;
		color: #9aa6b8;
	}
	.cat-name {
		flex: 1;
	}
	.chevron {
		display: inline-block;
		width: 10px;
		font-size: 14px;
		line-height: 1;
		transition: transform 0.1s;
	}
	.chevron.open {
		transform: rotate(90deg);
	}
	.count,
	.dancers {
		color: #7d8798;
		font-size: 12px;
	}
	.slots {
		font-size: 11px;
		padding: 0 5px;
		border-radius: 3px;
		background: #ffffff14;
	}
	.slots.full {
		background: #c8641e55;
	}
	ul {
		list-style: none;
		margin: 0 0 0 9px;
		padding: 0 0 0 6px;
		border-left: 1px solid #8da6c32a;
	}
	.row {
		display: flex;
		align-items: center;
		border-radius: 5px;
		min-height: 28px;
	}
	.row.selected {
		background: color-mix(in srgb, var(--gc-color-selection, #c044b8) 30%, transparent);
		box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--gc-color-selection, #c044b8) 70%, transparent);
	}
	.label {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 4px 6px;
		text-align: left;
	}
	.dot {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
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
	.remove {
		flex: none;
		width: 22px;
		height: 22px;
		margin-right: 3px;
		font-size: 15px;
		color: #9aa6b8;
		visibility: hidden;
	}
	.row:hover .remove {
		visibility: visible;
	}
	.remove:hover {
		color: #fff;
		background: #ff5a5a44;
	}
	.warn {
		color: #f0a040;
	}
	.footer {
		margin-top: auto;
		padding-top: 0.4rem;
		color: #9aa6b8;
	}
	.footer label {
		display: flex;
		gap: 6px;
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
