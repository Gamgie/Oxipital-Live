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

// ---------------------------------------------------------------- particle editor (ballet outline)

export type BalletKind = 'orbs' | 'forces' | 'lights';

export interface BalletItem {
	/** Golden folder of the Unity GameObject (selecting it opens the inspector on it). */
	id: number;
	label: string;
	/** Unity address, as in the position stream: /Ballet/Force_Groups/Force_Group_1 */
	path: string;
	/** Force type (Standard, Radial...), forces only. */
	type?: string;
	/** Number of dancers of the group. */
	dancers?: number;
	/** The group's own "Remove" trigger (removes this group, not only the last one). */
	remove?: number;
	/** Console name: "Orb 1", a force by its type ("Radial Force", "Curl Force 2" when several). */
	display: string;
}

export interface BalletCategory {
	kind: BalletKind;
	label: string;
	/** Golden folder of the manager GameObject. */
	managerId: number;
	path: string;
	add?: number;
	remove?: number;
	/** "Add Radial"... triggers: [type, trigger node id]. */
	typed: [string, number][];
	items: BalletItem[];
}

/** Manager component short class name → category. */
const MANAGER_KINDS: Record<string, [BalletKind, string]> = {
	OrbManager: ['orbs', 'Orbs'],
	StandardForceManager: ['forces', 'Forces'],
	LightManager: ['lights', 'Lights']
};
const ITEM_COMPONENTS: Record<BalletKind, string[]> = {
	orbs: ['OrbGroup', 'FakeOrbGroup'],
	forces: ['StandardForceGroup'],
	lights: ['LightGroup']
};

function childNodes(all: Map<number, AnyNode>, node: AnyNode | undefined): AnyNode[] {
	const out: AnyNode[] = [];
	for (const id of node?.children ?? []) {
		const child = all.get(id);
		if (child) out.push(child);
	}
	return out;
}

/** First parameter named `name` in a component folder, its sections included. */
function findParam(all: Map<number, AnyNode>, component: AnyNode | undefined, name: string): AnyNode | undefined {
	for (const child of childNodes(all, component)) {
		if (child.decl_id === `oxp:${name}`) return child;
		if (child.decl_id.startsWith('oxs:')) {
			const found = findParam(all, child, name);
			if (found) return found;
		}
	}
	return undefined;
}

/** The orbs, forces and lights of an engine's scene, found by their manager components. */
export function balletOutline(engineId: number): BalletCategory[] {
	const all = nodes();
	if (!all) return [];
	const result: BalletCategory[] = [];
	const visit = (node: AnyNode, path: string, depth: number) => {
		const kids = childNodes(all, node);
		const manager = kids.find((k) => k.decl_id.startsWith('oxn:') && MANAGER_KINDS[k.decl_id.slice(4)]);
		if (manager) {
			const [kind, label] = MANAGER_KINDS[manager.decl_id.slice(4)];
			const components = ITEM_COMPONENTS[kind];
			const category: BalletCategory = {
				kind,
				label,
				managerId: node.node_id,
				path,
				add: kids.find((k) => k.decl_id === 'ox_add')?.node_id,
				remove: kids.find((k) => k.decl_id === 'ox_remove')?.node_id,
				typed: kids
					.filter((k) => k.decl_id.startsWith('ox_add_type:'))
					.map((k) => [k.decl_id.slice('ox_add_type:'.length), k.node_id] as [string, number]),
				items: []
			};
			for (const item of kids) {
				if (!item.decl_id.startsWith('oxn:')) continue;
				const component = childNodes(all, item).find((c) => components.includes(c.decl_id.slice(4)));
				if (!component) continue;
				const entry: BalletItem = {
					id: item.node_id,
					label: item.meta.label,
					path: `${path}/${item.decl_id.slice(4)}`,
					remove: findParam(all, component, 'Remove')?.node_id,
					display: item.meta.label.replace(/^(Orb|Force|Light) Group (\d+)$/, '$1 $2')
				};
				if (kind === 'forces') {
					const type = paramValue(findParam(all, component, 'forceType'));
					if (typeof type === 'string') entry.type = type;
				}
				const dancers = Number(paramValue(findParam(all, component, 'count')));
				if (Number.isFinite(dancers)) entry.dancers = dancers;
				category.items.push(entry);
			}
			if (kind === 'forces') {
				// A force is named after its type; a number only when several share it
				const seen = new Map<string, number>();
				const total = new Map<string, number>();
				for (const i of category.items) total.set(i.type ?? 'Standard', (total.get(i.type ?? 'Standard') ?? 0) + 1);
				for (const i of category.items) {
					const t = i.type ?? 'Standard';
					const n = (seen.get(t) ?? 0) + 1;
					seen.set(t, n);
					i.display = `${t} Force${(total.get(t) ?? 0) > 1 ? ` ${n}` : ''}`;
				}
			}
			result.push(category);
			return;
		}
		if (depth >= 6) return;
		for (const child of kids) {
			if (child.decl_id.startsWith('oxn:')) visit(child, `${path}/${child.decl_id.slice(4)}`, depth + 1);
		}
	};
	const scene = childByDecl(all, all.get(engineId), 'scene');
	if (scene) visit(scene, '', 0);
	const order: BalletKind[] = ['orbs', 'forces', 'lights'];
	return result.sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
}

/** Parent chain of a node, the node first. */
export function ancestors(nodeId: number | null | undefined): number[] {
	const state = session()?.graph.state as unknown as { parentById?: Map<number, number> } | undefined;
	const out: number[] = [];
	let id = nodeId ?? null;
	while (id != null && out.length < 64) {
		out.push(id);
		id = state?.parentById?.get(id) ?? null;
	}
	return out;
}

export const selectedNodeId = (): number | null =>
	(session() as unknown as { selectedNodeId?: number | null })?.selectedNodeId ?? null;
