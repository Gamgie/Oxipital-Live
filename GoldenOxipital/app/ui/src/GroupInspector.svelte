<script lang="ts">
	// Inspector of an orb, force or light group (MapGyver2-like). It shows one part at a time: the group itself
	// (Orb: simulation and bounds; Force: the force; Light: the light), its Pattern (members, size, animation, then
	// the shapes stacked like modifiers: Circle, + Line, + Noise...), an orb's Emitter and Rendering, a light's Effects.
	// The Particle Editor's tree picks the part; the chips on top switch it too.
	import { appState, NodeInspector, type NodeInspectorComponentProps, type UiNodeDto } from 'golden_ui';
	import { sendSetParamIntent } from 'golden_ui/store/ui-intents';
	import { ADVANCED, groupFocus, groupView, KIND_ICON, PARTS, ROOT_LABEL, type GroupPart, type Item, type Shape } from './groups.svelte';
	import { shapeShown, setShapeShown, advancedOpen } from './inspectorState.svelte';
	import { balletOutline, listEngines } from './engines';

	let { node, level, collapsed, defaultHeader }: NodeInspectorComponentProps = $props();

	let session = $derived(appState.session);
	let live: UiNodeDto = $derived(session?.graph.state.nodesById.get(node.node_id) ?? node);
	let view = $derived(groupView(live));
	let part: GroupPart = $derived(groupFocus.node === node.node_id ? groupFocus.part : 'root');
	let parts = $derived(view ? [{ part: 'root' as GroupPart, label: ROOT_LABEL[view.kind], icon: KIND_ICON[view.kind] }, ...PARTS[view.kind]] : []);
	let shapeMenu = $state(false);
	// The Particle Editor's name ("Radial Force", "Orb 1"), refreshed with the type
	let title = $state('');
	$effect(() => {
		const refresh = () => {
			const engine = listEngines()[0];
			const item = engine ? balletOutline(engine.id).flatMap((c) => c.items).find((i) => i.id === node.node_id) : undefined;
			title = item?.display ?? view?.name ?? '';
		};
		refresh();
		const timer = setInterval(refresh, 500);
		return () => clearInterval(timer);
	});
	// A shape stays on screen at weight 0: only its × takes it away (Clément, 2026-12-13)
	const shapeKey = (shape: Shape) => `${view?.name}/${shape.label}`;
	const visible = (shape: Shape) => shapeShown[shapeKey(shape)] ?? shape.active;
	// Once seen active, a shape is remembered as shown (sticky), so weight 0 does not hide it
	$effect(() => {
		for (const shape of view?.shapes ?? []) if (shape.active && shapeShown[shapeKey(shape)] !== true) setShapeShown(shapeKey(shape), true);
	});
	let shown = $derived(view?.shapes.filter((s) => visible(s)) ?? []);
	let inactive = $derived(view?.shapes.filter((s) => !visible(s) && s.weight) ?? []);
	let mainSections = $derived(view?.sections[part].filter((s) => s.key !== ADVANCED) ?? []);
	let advanced = $derived(view?.sections[part].find((s) => s.key === ADVANCED) ?? null);

	function show(next: GroupPart) {
		groupFocus.node = node.node_id;
		groupFocus.part = next;
	}

	async function setWeight(shape: Shape, value: number) {
		shapeMenu = false;
		setShapeShown(shapeKey(shape), value > 0);
		if (shape.weight) await sendSetParamIntent(shape.weight.node_id as never, { kind: 'float', value }, 'Coalesce');
	}
</script>

{#snippet items(list: Item[])}
	{#each list as item (item.node.node_id)}
		<div class="item" title={item.tip ?? undefined}>
			<NodeInspector nodes={[item.node]} level={level + 2} labelOverride={item.label} />
		</div>
	{/each}
{/snippet}

{#if level !== 0}
	{@render defaultHeader?.()}
{/if}
{#if view && (level === 0 || !collapsed)}
	<div class="ox-group">
		{#if level === 0}
			<div class="title">
				<span class="kind">{KIND_ICON[view.kind]}</span>
				<span class="name">{title || view.name}</span>
				{#if part !== 'root'}<span class="sep">›</span><span class="part">{parts.find((p) => p.part === part)?.label}</span>{/if}
			</div>
			<div class="chips" role="tablist">
				{#each parts as p (p.part)}
					<button role="tab" aria-selected={part === p.part} class:on={part === p.part} onclick={() => show(p.part)}>
						<span class="icon">{p.icon}</span>{p.label}
					</button>
				{/each}
			</div>
		{/if}

		{#if part === 'pattern' && view.transform.length}
			<div class="section">Placement</div>
			{@render items(view.transform)}
		{/if}
		{#each mainSections as section (section.key)}
			<div class="section">{section.label}</div>
			{@render items(section.params)}
		{/each}

		{#if part === 'pattern' && view.shapes.length}
			<div class="section shapes-title">
				Shapes
				<span class="spacer"></span>
				<div class="add-wrap">
					<button class="add" disabled={!inactive.length} onclick={() => (shapeMenu = !shapeMenu)} title="Add a shape on top of the others">+ Shape</button>
					{#if shapeMenu}
						<div class="menu" role="menu">
							{#each inactive as shape (shape.label)}
								<button role="menuitem" title={shape.tip} onclick={() => setWeight(shape, 1)}>
									<span class="icon">{shape.icon}</span>{shape.label}
								</button>
							{/each}
						</div>
					{/if}
				</div>
			</div>
			{#each shown as shape (shape.label)}
				<div class="shape">
					<div class="shape-head" title={shape.tip}>
						<span class="icon">{shape.icon}</span>{shape.label}
						<span class="spacer"></span>
						<button class="remove" title="Remove this shape" onclick={() => setWeight(shape, 0)}>×</button>
					</div>
					{@render items(shape.params)}
				</div>
			{:else}
				<div class="note">No shape: the members stay at the group centre. Add one with “+ Shape”.</div>
			{/each}
		{/if}

		{#if advanced}
			<button class="section fold" aria-expanded={advancedOpen.open} onclick={() => (advancedOpen.open = !advancedOpen.open)}>
				<span class="chev" class:open={advancedOpen.open}>›</span>{advanced.label}
			</button>
			{#if advancedOpen.open}{@render items(advanced.params)}{/if}
		{/if}

		{#if !view.sections[part].length && !(part === 'pattern')}
			<div class="note">Nothing to set here.</div>
		{/if}
	</div>
{/if}

<style>
	.ox-group {
		display: flex;
		flex-direction: column;
		gap: 2px;
		padding-bottom: 1rem;
	}
	.title {
		display: flex;
		align-items: baseline;
		gap: 6px;
		padding: 2px 6px 6px;
		font-size: 0.95rem;
		font-weight: 600;
	}
	.kind,
	.icon {
		color: var(--gc-color-selection, #c06bff);
		width: 1.1em;
		text-align: center;
		display: inline-block;
	}
	.sep {
		opacity: 0.5;
	}
	.part {
		font-weight: 500;
	}
	.chips {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
		padding: 0 6px 6px;
		border-bottom: 1px solid #8da6c326;
	}
	button {
		font: inherit;
		color: inherit;
		background: none;
		border: none;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		gap: 4px;
	}
	.chips button {
		padding: 3px 9px;
		border-radius: 999px;
		font-size: 0.75rem;
		background: color-mix(in srgb, var(--gc-color-text, #fff) 7%, transparent);
	}
	.chips button.on {
		background: color-mix(in srgb, var(--gc-color-selection, #c06bff) 35%, transparent);
	}
	.chips button:hover:not(.on) {
		background: color-mix(in srgb, var(--gc-color-text, #fff) 14%, transparent);
	}
	.section {
		display: flex;
		align-items: center;
		margin: 10px 6px 2px;
		font-size: 0.7rem;
		font-weight: 600;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		/* dimmed by colour, not opacity: an opacity made the + Shape menu translucent and kept it under the cards below */
		color: color-mix(in srgb, var(--gc-color-text, #fff) 60%, transparent);
	}
	.shapes-title {
		position: relative;
		z-index: 20;
	}
	.spacer {
		flex: 1;
	}
	.add-wrap {
		position: relative;
		text-transform: none;
		letter-spacing: 0;
	}
	.add {
		padding: 2px 8px;
		border-radius: 4px;
		background: color-mix(in srgb, var(--gc-color-text, #fff) 10%, transparent);
		font-weight: 500;
	}
	.add:disabled {
		opacity: 0.4;
		cursor: default;
	}
	.menu {
		position: absolute;
		right: 0;
		top: 1.6rem;
		z-index: 20;
		display: flex;
		flex-direction: column;
		min-width: 8rem;
		padding: 3px;
		background: var(--gc-color-panel, #1c1c26);
		border: 1px solid #8da6c340;
		border-radius: 5px;
		box-shadow: 0 4px 16px #0008;
		color: var(--gc-color-text, #fff);
	}
	.menu button {
		padding: 4px 8px;
		border-radius: 3px;
		font-size: 0.8rem;
		font-weight: 400;
		opacity: 1;
	}
	.menu button:hover {
		background: color-mix(in srgb, var(--gc-color-text, #fff) 12%, transparent);
	}
	.shape {
		margin: 4px 6px;
		padding: 2px 0 4px;
		border: 1px solid #8da6c333;
		border-radius: 6px;
	}
	.shape-head {
		display: flex;
		align-items: center;
		gap: 4px;
		padding: 4px 8px;
		font-weight: 600;
		font-size: 0.8rem;
	}
	.remove {
		width: 1.6rem;
		height: 1.6rem;
		justify-content: center;
		border-radius: 50%;
		font-size: 1.05rem;
		font-weight: 600;
		color: #ff8a8a;
		background: #ff5a5a26;
	}
	.remove:hover {
		color: #fff;
		background: #ff5a5a88;
	}
	.fold {
		width: auto;
		gap: 6px;
		cursor: pointer;
		background: none;
		border: none;
		text-align: left;
	}
	.chev {
		display: inline-block;
		font-size: 0.9rem;
		transition: transform 0.1s;
	}
	.chev.open {
		transform: rotate(90deg);
	}
	.note {
		padding: 0.6rem;
		opacity: 0.6;
		font-size: 0.8rem;
	}
</style>
