// Inspector rules of Golden Oxipital (presentation only, like MapGyver2's parameter-visibility): a component shows
// only the sections that matter for its current type.
import { appState, registerNodeInspectorMatcher, type UiNodeDto } from 'golden_ui';

const node = (id: number | string | bigint) => appState.session?.getNodeData(id as never) ?? null;

function parentOf(child: UiNodeDto) {
	const id = appState.session?.graph.state.parentById.get(child.node_id);
	return id == null ? null : node(id);
}

/** Value of a field of a component, whether it sits on top or in a section. */
function fieldValue(component: UiNodeDto, field: string): unknown {
	for (const id of component.children) {
		const child = node(id);
		if (!child) continue;
		if (child.decl_id === `oxp:${field}` && child.data.kind === 'parameter') return child.data.param.value?.value;
		if (child.decl_id.startsWith('oxs:'))
			for (const inner of child.children) {
				const p = node(inner);
				if (p?.decl_id === `oxp:${field}` && p.data.kind === 'parameter') return p.data.param.value?.value;
			}
	}
	return null;
}

// StandardForceGroup.ForceType → the [Header] of its section
const FORCE_SECTIONS: Record<string, string> = {
	Radial: 'Radial',
	Axial: 'Axial',
	Linear: 'Linear',
	Orthoradial: 'Orthoradial',
	Curl: 'Turbulence Curl',
	Perlin: 'Perlin',
	Orthoaxial: 'Orthoaxial',
	Spiral: 'Spiral'
};

function forceSectionVisible(child: UiNodeDto) {
	if (!child.decl_id.startsWith('oxs:')) return true;
	const component = parentOf(child);
	if (!component) return true;
	const type = fieldValue(component, 'forceType');
	if (typeof type !== 'string' || type === 'Standard' || !(type in FORCE_SECTIONS)) return true;
	const header = child.decl_id.slice(4);
	return header === 'General Parameters' || header === FORCE_SECTIONS[type];
}

export function registerOxipitalInspectors() {
	registerNodeInspectorMatcher(
		'oxipital.force-type',
		(n) => n.node_type === 'folder' && n.decl_id === 'oxn:StandardForceGroup',
		{ childFilter: forceSectionVisible }
	);
}
