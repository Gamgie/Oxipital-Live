// Inspector rules of Golden Oxipital (presentation only, like MapGyver2's parameter-visibility): a component shows
// only the sections that matter for its current type, and the Cameras object shows projection, controller and the
// active type's rig only.
import { appState, registerNodeInspectorMatcher, type UiNodeDto } from 'golden_ui';
import CameraInspector from './CameraInspector.svelte';
import GroupInspector from './GroupInspector.svelte';
import { groupComponent } from './groups.svelte';

const node = (id: number | string | bigint) => appState.session?.getNodeData(id as never) ?? null;

function parentOf(child: UiNodeDto) {
	const id = appState.session?.graph.state.parentById.get(child.node_id);
	return id == null ? null : node(id);
}

/** Value of a field of a component, whether it sits on top or in a section. */
export function componentValue(component: UiNodeDto, field: string): unknown {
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
	const type = componentValue(component, 'forceType');
	if (typeof type !== 'string' || type === 'Standard' || !(type in FORCE_SECTIONS)) return true;
	const header = child.decl_id.slice(4);
	return header === 'General Parameters' || header === FORCE_SECTIONS[type];
}

const children = (n: UiNodeDto) => n.children.map((id) => node(id)).filter((c): c is UiNodeDto => c != null);
const isComponent = (n: UiNodeDto, name: string) => n.decl_id === `oxn:${name}`;

// CameraController.CameraMovementType → component of its rig
export const CAMERA_RIGS: Record<string, string> = {
	Orbital: 'OrbitalMovement',
	Spaceship: 'SpaceshipMovement',
	Sensor: 'SensorMovement',
	Spline: 'SplineMovement',
	Manual: 'ManualMovement'
};
const RIG_COMPONENTS = new Set(Object.values(CAMERA_RIGS));

export interface CameraParts {
	videoInputs: UiNodeDto[];
	projection: UiNodeDto | null;
	controller: UiNodeDto | null;
	controllerObject: UiNodeDto | null;
	rigs: Map<string, UiNodeDto>;
	rigObjects: UiNodeDto[];
}

/** The camera components found on the children objects of a Cameras object. */
export function cameraParts(cameras: UiNodeDto): CameraParts {
	const parts: CameraParts = { videoInputs: [], projection: null, controller: null, controllerObject: null, rigs: new Map(), rigObjects: [] };
	for (const object of children(cameras)) {
		for (const component of children(object)) {
			const name = component.decl_id.slice(4);
			if (!component.decl_id.startsWith('oxn:')) continue;
			if (name === 'VideoInput') parts.videoInputs.push(component);
			else if (name === 'CameraProjection') parts.projection ??= component;
			else if (name === 'CameraController') {
				parts.controller = component;
				parts.controllerObject = object;
			} else if (RIG_COMPONENTS.has(name)) {
				parts.rigs.set(name, component);
				parts.rigObjects.push(object);
			}
		}
	}
	return parts;
}

const hasCameraController = (n: UiNodeDto) =>
	n.node_type === 'folder' && n.decl_id.startsWith('oxn:') &&
	children(n).some((object) => children(object).some((c) => isComponent(c, 'CameraController')));

// CameraProjection.ProjectionMode → its own sections ([Header]s); Output and Common show in every mode
const PROJECTION_SECTIONS: Record<string, string[]> = {
	Standard: ['Test Card (Standard, Room)'],
	Dome180: ['Dome'],
	Dome210: ['Dome'],
	Equirectangular: [],
	Cylinder: ['Cylinder'],
	Room: ['Room', 'Test Card (Standard, Room)'],
	DomeWarp: ['Dome', 'Dome Warp']
};
const PROJECTION_COMMON = ['Output', 'Common'];

function projectionChildVisible(child: UiNodeDto) {
	if (!child.decl_id.startsWith('oxs:')) return true;
	const component = parentOf(child);
	const mode = component ? componentValue(component, 'mode') : null;
	if (typeof mode !== 'string' || !(mode in PROJECTION_SECTIONS)) return true;
	const header = child.decl_id.slice(4);
	return PROJECTION_COMMON.includes(header) || PROJECTION_SECTIONS[mode].includes(header);
}

function controllerChildVisible(child: UiNodeDto) {
	// Drives nothing (kept for Chataigne sessions)
	if (child.decl_id === 'oxp:renderMainWindow') return false;
	if (child.decl_id === 'oxs:Xwing') {
		const component = parentOf(child);
		return !component || componentValue(component, 'cameraType') === 'Spaceship';
	}
	return true;
}

// VideoInput (Oxipital Core, with KlakNDI): the NDI source only matters in NDI
function videoInputChildVisible(child: UiNodeDto) {
	const container = child.decl_id.startsWith('oxp:') ? parentOf(child) : null;
	if (child.decl_id !== 'oxp:ndiName' || !container) return true;
	const component = container.decl_id.startsWith('oxs:') ? parentOf(container) : container;
	return !component || componentValue(component, 'source') === 'Ndi';
}

export function registerOxipitalInspectors() {
	registerNodeInspectorMatcher(
		'oxipital.video-input-section',
		(n) => n.node_type === 'folder' && n.decl_id === 'oxs:Video Input',
		{ childFilter: videoInputChildVisible }
	);
	registerNodeInspectorMatcher(
		'oxipital.video-input',
		(n) => n.node_type === 'folder' && isComponent(n, 'VideoInput'),
		{ childFilter: videoInputChildVisible }
	);
	// Orb, force and light groups: Pattern + Shared Orb / Force / Light, in categories (MapGyver2-like)
	registerNodeInspectorMatcher('oxipital.dancer-group', (n) => n.node_type === 'folder' && groupComponent(n) != null, {
		component: GroupInspector
	});
	registerNodeInspectorMatcher('oxipital.cameras', hasCameraController, { component: CameraInspector });
	registerNodeInspectorMatcher(
		'oxipital.camera-projection',
		(n) => n.node_type === 'folder' && isComponent(n, 'CameraProjection'),
		{ childFilter: projectionChildVisible }
	);
	registerNodeInspectorMatcher(
		'oxipital.camera-controller',
		(n) => n.node_type === 'folder' && isComponent(n, 'CameraController'),
		{ childFilter: controllerChildVisible }
	);
	// Each rig's own type field is set by the rig itself
	registerNodeInspectorMatcher(
		'oxipital.camera-rig',
		(n) => n.node_type === 'folder' && RIG_COMPONENTS.has(n.decl_id.slice(4)) && n.decl_id.startsWith('oxn:'),
		{ childFilter: (c) => c.decl_id !== 'oxp:type' }
	);

	registerNodeInspectorMatcher(
		'oxipital.force-type',
		(n) => n.node_type === 'folder' && n.decl_id === 'oxn:StandardForceGroup',
		{ childFilter: forceSectionVisible }
	);
}
