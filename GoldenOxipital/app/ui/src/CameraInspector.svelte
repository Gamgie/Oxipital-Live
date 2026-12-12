<script lang="ts">
	// Inspector of the Cameras object (MapGyver2-like): projection mode on top (common to every camera type), then
	// the camera controller (type, lens, transition), then only the active type's rig, then the video input (Spout / NDI)
	// of the camera object. The rest stays below, folded.
	import { appState, NodeInspector, type NodeInspectorComponentProps, type UiNodeDto } from 'golden_ui';
	import { CAMERA_RIGS, cameraParts, componentValue } from './inspector';

	let { node, level, collapsed, defaultHeader, defaultChildren }: NodeInspectorComponentProps = $props();

	let session = $derived(appState.session);
	let live: UiNodeDto = $derived(session?.graph.state.nodesById.get(node.node_id) ?? node);
	let parts = $derived(cameraParts(live));
	let type = $derived(parts.controller ? componentValue(parts.controller, 'cameraType') : null);
	let rig = $derived(typeof type === 'string' ? parts.rigs.get(CAMERA_RIGS[type] ?? '') ?? null : null);
	let shown = $derived(new Set([parts.controllerObject, ...parts.rigObjects].filter((n) => n != null).map((n) => n!.node_id)));
	let othersOpen = $state(false);
</script>

{@render defaultHeader?.()}
{#if level === 0 || !collapsed}
	<div class="ox-camera">
		{#if parts.projection}
			<NodeInspector nodes={[parts.projection]} level={level + 1} />
		{/if}
		{#if parts.controller}
			<NodeInspector nodes={[parts.controller]} level={level + 1} />
		{/if}
		{#if rig}
			<NodeInspector nodes={[rig]} level={level + 1} />
		{:else if typeof type === 'string'}
			<div class="ox-note">No {type} camera in this scene.</div>
		{/if}
		{#each parts.videoInputs as input (input.node_id)}
			<NodeInspector nodes={[input]} level={level + 1} />
		{/each}
		<button class="ox-others" onclick={() => (othersOpen = !othersOpen)}>{othersOpen ? '▾' : '▸'} Other objects</button>
		{#if othersOpen}
			{@render defaultChildren?.('', (child: UiNodeDto) => !shown.has(child.node_id))}
		{/if}
	</div>
{/if}

<style>
	.ox-camera {
		display: flex;
		flex-direction: column;
	}
	.ox-note {
		padding: 0.6rem;
		opacity: 0.7;
	}
	.ox-others {
		margin-top: 0.8rem;
		align-self: flex-start;
		background: none;
		border: none;
		color: inherit;
		opacity: 0.7;
		cursor: pointer;
		font-size: 0.7rem;
	}
</style>
