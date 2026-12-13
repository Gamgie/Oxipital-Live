// Reading the Oxipital Engine nodes from the Golden session graph (host, port, stream rate, scene folders).
import { appState } from 'golden_ui/store/workbench.svelte';

type AnyNode = {
	node_id: number;
	decl_id: string;
	node_type: string;
	meta: { label: string };
	children?: number[];
	data: { kind: string; param?: { value: Record<string, unknown> } };
};

export interface EngineInfo {
	id: number;
	label: string;
	host: string;
	port: number;
	streamRate: number;
	connected: boolean;
}

const session = () => appState.session;

function nodes(): Map<number, AnyNode> | undefined {
	return session()?.graph.state.nodesById as unknown as Map<number, AnyNode> | undefined;
}

function paramValue(node: AnyNode | undefined): unknown {
	if (!node) return undefined;
	const live = (session()?.graph.state as unknown as { paramsById?: Map<number, { value: Record<string, unknown> }> })
		.paramsById?.get(node.node_id);
	const value = live?.value ?? node.data.param?.value;
	if (!value) return undefined;
	if ('kind' in value && 'value' in value) return value.value;
	return Object.values(value)[0];
}

function childByDecl(all: Map<number, AnyNode>, parent: AnyNode | undefined, decl: string): AnyNode | undefined {
	for (const id of parent?.children ?? []) {
		const child = all.get(id);
		if (child?.decl_id === decl) return child;
	}
	return undefined;
}

export function listEngines(): EngineInfo[] {
	const all = nodes();
	if (!all) return [];
	const result: EngineInfo[] = [];
	for (const node of all.values()) {
		if (node.node_type !== 'oxipital_engine') continue;
		const connection = childByDecl(all, node, 'connection');
		const view = childByDecl(all, node, 'view');
		result.push({
			id: node.node_id,
			label: node.meta.label,
			host: String(paramValue(childByDecl(all, connection, 'connection/host')) ?? '127.0.0.1'),
			port: Number(paramValue(childByDecl(all, connection, 'connection/port')) ?? 9020),
			streamRate: Number(paramValue(childByDecl(all, view, 'view/stream_rate')) ?? 30),
			connected: Boolean(paramValue(childByDecl(all, connection, 'connection/connected')))
		});
	}
	return result;
}

/** The Golden folder mirroring a Unity address (e.g. /Ballet/Orb_Groups/Orb_Group_1), if it exists. */
export function nodeForPath(engineId: number, path: string): number | undefined {
	const all = nodes();
	if (!all) return undefined;
	let current = childByDecl(all, all.get(engineId), 'scene');
	for (const segment of path.split('/').filter(Boolean)) {
		current = childByDecl(all, current, `oxn:${segment}`);
		if (!current) return undefined;
	}
	return current?.node_id;
}

export function selectNode(nodeId: number): void {
	session()?.selectNode(nodeId);
}

/** Latest dancer positions of an engine, relayed by Golden (see `oxipital.stream` in lib.rs). */
export async function pollStream(
	engineId: number,
	since: number
): Promise<{ groups: string[]; sequence: number; frame: string; connected: boolean } | null> {
	const s = session() as unknown as {
		invokeAppOperation?: (request: unknown, applied?: unknown, options?: unknown) => Promise<unknown>;
	};
	if (!s?.invokeAppOperation) return null;
	const value = await s.invokeAppOperation(
		{ kind: 'invokeAppOperation', namespace: 'oxipital', operation: 'stream', payload: { engine: engineId, since } },
		undefined,
		{ activity: 'background' }
	);
	return value as { groups: string[]; sequence: number; frame: string; connected: boolean };
}

/** Latest camera image of an engine (see `oxipital.preview` in lib.rs); polling keeps Unity sending images. */
export async function pollPreview(
	engineId: number,
	since: number
): Promise<{ sequence: number; jpeg: string; width: number; height: number; connected: boolean; rate: number } | null> {
	return (await appQuery('preview', { engine: engineId, since })) as {
		sequence: number;
		jpeg: string;
		width: number;
		height: number;
		connected: boolean;
		rate: number;
	} | null;
}

// ---------------------------------------------------------------- presets panel

async function appQuery(operation: string, payload: unknown): Promise<unknown> {
	const s = session() as unknown as {
		invokeAppOperation?: (request: unknown, applied?: unknown, options?: unknown) => Promise<unknown>;
	};
	if (!s?.invokeAppOperation) return null;
	return s.invokeAppOperation(
		{ kind: 'invokeAppOperation', namespace: 'oxipital', operation, payload },
		undefined,
		{ activity: 'background' }
	);
}

export interface PresetEntry {
	name: string;
	scope: string;
	saved: string;
	thumbnail?: string;
}

export interface PresetShelf {
	connected: boolean;
	selected: string;
	time: number;
	folders: string[];
	presets: PresetEntry[];
}

export const queryPresets = (engineId: number) => appQuery('presets', { engine: engineId }) as Promise<PresetShelf | null>;

export const queryThumbnail = (engineId: number, name: string) =>
	appQuery('thumbnail', { engine: engineId, name }) as Promise<{ stamp: string; jpeg: string } | null>;

/** Node id of a parameter of an engine's Presets folder (`preset`, `time`, `new_name`, `load`, ...). */
export function presetParam(engineId: number, key: string): number | undefined {
	const all = nodes();
	if (!all) return undefined;
	return childByDecl(all, childByDecl(all, all.get(engineId), 'presets'), `presets/${key}`)?.node_id;
}
