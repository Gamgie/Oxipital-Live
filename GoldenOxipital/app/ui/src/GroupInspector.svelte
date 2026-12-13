<script lang="ts">
	// Inspector of a dancer group (orb, force or light group), MapGyver2-like: "Pattern" (where the dancers are) and
	// "Shared Orb / Force / Light" (what each dancer is), each split into clear categories. The Particle Editor's
	// Pattern / Shared rows show one part only.
	import { appState, NodeInspector, type NodeInspectorComponentProps, type UiNodeDto } from 'golden_ui';
	import { groupFocus, groupParts } from './groups.svelte';

	let { node, level, collapsed, defaultHeader }: NodeInspectorComponentProps = $props();

	let session = $derived(appState.session);
	let live: UiNodeDto = $derived(session?.graph.state.nodesById.get(node.node_id) ?? node);
	let parts = $derived(groupParts(live));
	let part = $derived(groupFocus.node === node.node_id ? groupFocus.part : 'all');
	let folded = $state<Record<string, boolean>>({});

	const isFolded = (key: string, initial = false) => folded[key] ?? initial;
	const toggle = (key: string, initial = false) => (folded = { ...folded, [key]: !isFolded(key, initial) });
</script>

{@render defaultHeader?.()}
{#if parts && (level === 0 || !collapsed)}
	<div class="ox-group">
		{#if part !== 'shared'}
			{#if part === 'all'}
				<button class="ox-part" onclick={() => toggle('pattern')}>
					<span class="chev" class:open={!isFolded('pattern')}>▸</span><span class="icon">◈</span> Pattern
				</button>
			{/if}
			{#if part === 'pattern' || !isFolded('pattern')}
				{#each parts.pattern as cat (cat.key)}
					{@const key = `p:${cat.key}`}
					<button class="ox-cat" onclick={() => toggle(key, cat.folded)}>
						<span class="chev" class:open={!isFolded(key, cat.folded)}>▸</span>{cat.label}
					</button>
					{#if !isFolded(key, cat.folded)}
						<div class="ox-params"><NodeInspector nodes={cat.params} level={level + 2} /></div>
					{/if}
				{/each}
				{#each parts.patterns as pattern (pattern.node_id)}
					<NodeInspector nodes={[pattern]} level={level + 1} />
				{/each}
			{/if}
		{/if}
		{#if part !== 'pattern'}
			{#if part === 'all'}
				<button class="ox-part" onclick={() => toggle('shared')}>
					<span class="chev" class:open={!isFolded('shared')}>▸</span><span class="icon">✦</span> {parts.sharedLabel}
				</button>
			{/if}
			{#if part === 'shared' || !isFolded('shared')}
				{#each parts.shared as cat (cat.key)}
					{@const key = `s:${cat.key}`}
					<button class="ox-cat" onclick={() => toggle(key, cat.folded)}>
						<span class="chev" class:open={!isFolded(key, cat.folded)}>▸</span>{cat.label}
					</button>
					{#if !isFolded(key, cat.folded)}
						<div class="ox-params"><NodeInspector nodes={cat.params} level={level + 2} /></div>
					{/if}
				{/each}
			{/if}
		{/if}
		{#if part === 'all' && parts.others.length}
			<button class="ox-part dim" onclick={() => toggle('others', true)}>
				<span class="chev" class:open={!isFolded('others', true)}>▸</span> Other components
			</button>
			{#if !isFolded('others', true)}
				<NodeInspector nodes={parts.others} level={level + 1} />
			{/if}
		{/if}
	</div>
{/if}

<style>
	.ox-group {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	button {
		display: flex;
		align-items: center;
		gap: 6px;
		background: none;
		border: none;
		color: inherit;
		font: inherit;
		cursor: pointer;
		text-align: left;
	}
	.ox-part {
		margin-top: 0.5rem;
		padding: 5px 6px;
		font-weight: 600;
		font-size: 0.8rem;
		border-bottom: 1px solid #8da6c333;
	}
	.ox-part.dim {
		opacity: 0.6;
		font-weight: 400;
	}
	.icon {
		color: var(--gc-color-selection, #c06bff);
	}
	.ox-cat {
		margin: 4px 0 0 10px;
		padding: 3px 8px;
		align-self: flex-start;
		font-size: 0.75rem;
		border-radius: 4px;
		background: color-mix(in srgb, var(--gc-color-text, #fff) 8%, transparent);
	}
	.ox-cat:hover,
	.ox-part:hover {
		background: color-mix(in srgb, var(--gc-color-text, #fff) 14%, transparent);
	}
	.ox-params {
		margin-left: 10px;
		padding-left: 6px;
		border-left: 1px solid #8da6c326;
	}
	.chev {
		display: inline-block;
		font-size: 0.7em;
		transition: transform 0.1s;
	}
	.chev.open {
		transform: rotate(90deg);
	}
</style>
