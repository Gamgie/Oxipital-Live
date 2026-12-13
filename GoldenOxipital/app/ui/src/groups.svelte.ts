// MapGyver2-like groups. In the console an orb group is "Orb 1" with three children, Pattern (where its members are),
// Emitter (how particles are born and move) and Rendering (how they look); the Orb itself holds the simulation
// settings (emitting, capacity, reset, bounds). A force is "Force 1" (its force settings) with a Pattern; a light is
// "Light 1" (its light) with a Pattern and Effects. Unity keeps its fields and addresses (dancers, OrbGroup...):
// only the presentation changes. Each part shows short sections, with clear labels and tooltips, and the fields that
// only matter in some modes (Lit material, bounds, master...) show only then.
import { appState, type UiNodeDto } from 'golden_ui';

export type GroupKind = 'orbs' | 'forces' | 'lights';
/** 'root' = the group itself (Orb 1: simulation; Force 1: the force; Light 1: the light). */
export type GroupPart = 'root' | 'pattern' | 'emitter' | 'rendering' | 'effects';

/** Which part of which group the Particle Editor asked the Inspector to show. */
export const groupFocus = $state<{ node: number | null; part: GroupPart }>({ node: null, part: 'root' });

export const GROUP_COMPONENTS: Record<string, GroupKind> = {
	OrbGroup: 'orbs',
	FakeOrbGroup: 'orbs',
	StandardForceGroup: 'forces',
	LightGroup: 'lights'
};

export const PARTS: Record<GroupKind, { part: GroupPart; label: string; icon: string }[]> = {
	orbs: [
		{ part: 'emitter', label: 'Emitter', icon: '✺' },
		{ part: 'rendering', label: 'Rendering', icon: '◐' },
		{ part: 'pattern', label: 'Pattern', icon: '◇' }
	],
	forces: [{ part: 'pattern', label: 'Pattern', icon: '◇' }],
	lights: [
		{ part: 'pattern', label: 'Pattern', icon: '◇' },
		{ part: 'effects', label: 'Effects', icon: '∿' }
	]
};
export const KIND_ICON: Record<GroupKind, string> = { orbs: '●', forces: '➹', lights: '✹' };
export const ROOT_LABEL: Record<GroupKind, string> = { orbs: 'Orb', forces: 'Force', lights: 'Light' };

/** "Orb Group 1" → "Orb 1" (Unity keeps its names). */
export const displayName = (label: string) => label.replace(/^(Orb|Force|Light) Group (\d+)$/, '$1 $2');

type Values = (field: string) => unknown;
interface Spec {
	part: GroupPart;
	section: string;
	label?: string;
	tip?: string;
	/** Shown only when this returns true. */
	when?: (v: Values) => boolean;
}
const HIDDEN = 'hidden';
/** Folded section at the end of the Pattern. */
export const ADVANCED = 'Advanced';

const LIT = new Set(['LitCube', 'LitSphere', 'LitMesh']);
const masterOn = (v: Values) => typeof v('targetMasterBallet') === 'string' && v('targetMasterBallet') !== 'None';
const boundsOn = (v: Values) => v('boundsMode') != null && v('boundsMode') !== 'Off';

/** Fields of DancerGroup / BaseManager, common to orbs, forces and lights: the Pattern. */
const PATTERN: Record<string, Omit<Spec, 'part'>> = {
	count: { section: 'Pattern', label: 'Members', tip: 'Number of members (dancers) of the group. Member Fade sets how long each one takes to appear or leave.' },
	countTransition: { section: 'Pattern', label: 'Member Fade', tip: 'Seconds to go from one member to the next when Members changes (0 = at once).' },
	patternSize: { section: 'Pattern', label: 'Size', tip: 'Size of the pattern (circle radius, line length...).' },
	patternSpeed: { section: 'Animation', label: 'Animation Speed', tip: 'Speed of the choreography (negative = backwards, 0 = still).' },
	ResetPattern: { section: 'Animation', label: 'Reset Pattern', tip: 'Brings the choreography back to its start (the members glide there over Reset Transition).' },
	dancerIntensity: { section: 'Members', label: 'Intensity', tip: 'Intensity of every member (light, force strength).' },
	dancerSize: { section: 'Members', label: 'Member Size', tip: 'Size of each member (emitter size, force radius, light mesh).' },
	dancerHyperSize: { section: 'Members', label: 'Hyper Size', tip: 'Makes the members much bigger (size x (1 + 100 x this)).' },
	dancerRotation: { section: 'Member Orientation', label: 'Rotation', tip: 'Rotation of each member (degrees).' },
	targetMasterBallet: { section: 'Follow', label: 'Follow Group', tip: 'Another group this one follows: its member i goes where the leader\'s member i is. None = free.' },
	masterBalletTransition: { section: 'Follow', label: 'Transition', tip: 'Seconds to move onto the leader, or back to its own pattern.', when: masterOn },
	masterSyncIntensity: { section: 'Follow', label: 'Sync Intensity', tip: 'The members also take the intensity of their leader member.', when: masterOn },
	masterSyncSize: { section: 'Follow', label: 'Sync Size', tip: 'The members also take the size of their leader member.', when: masterOn },
	// Folded by default (Clément, 2026-12-13)
	patternSizeSpread: { section: ADVANCED, label: 'Size Spread', tip: 'Spreads the members away from or towards the centre, member by member.' },
	patternAxisSpread: { section: ADVANCED, label: 'Axis Spread', tip: 'Spreads the members along the pattern axis.' },
	patternSpeedRandom: { section: ADVANCED, label: 'Speed Random', tip: 'Each member moves at a slightly different speed.' },
	patternTimeOffset: { section: ADVANCED, label: 'Phase', tip: 'Offset of the choreography in time (0 to 1 = one cycle).' },
	resetTransition: { section: ADVANCED, label: 'Reset Transition', tip: 'Seconds for the members to glide back when the pattern is reset.' },
	dancerSizeSpread: { section: ADVANCED, label: 'Member Size Spread', tip: 'Random size difference between members.' },
	dancerWeightSizeFactor: { section: ADVANCED, label: 'Fade Size', tip: 'How much a member appearing or leaving grows from / shrinks to nothing (0 = fades in intensity only).' },
	dancerLookAtMode: { section: ADVANCED, label: 'Look At Mode', tip: 'No LookAt: the members keep the group\'s rotation. LookAt Local: they face Look At Target in the group\'s space. LookAt World: in world space.' },
	dancerLookAt: { section: ADVANCED, label: 'Look At Target', tip: 'The point the members face (see Look At Mode).', when: (v) => Number(v('dancerLookAtMode')) > 0 || (typeof v('dancerLookAtMode') === 'string' && v('dancerLookAtMode') !== 'No LookAt') },
	countDeadZone: { section: HIDDEN },
	Remove: { section: HIDDEN },
	UpdateDancers: { section: HIDDEN }
};

/** OrbGroup's own fields: Orb (simulation), Emitter, Rendering. */
const ORB: Record<string, Spec> = {
	emitting: { part: 'root', section: 'Simulation', label: 'Emitting', tip: 'Off: no new particle is born (the living ones finish their life; in infinite life they stay).' },
	ResetParticles: { part: 'root', section: 'Simulation', label: 'Reset', tip: 'Restarts the particles of this orb.' },
	maxInfiniteParticles: { part: 'root', section: 'Simulation', label: 'Capacity', tip: 'Maximum number of particles of this orb in infinite life.' },
	boundsMode: { part: 'root', section: 'Bounds', label: 'Bounds', tip: 'Keeps the particles in a box. Wall: they bounce. Soft: pulled back in. Wrap: back in through the opposite face.' },
	boundsSize: { part: 'root', section: 'Bounds', label: 'Size', tip: 'Size of the box (world units).', when: boundsOn },
	boundsStrength: { part: 'root', section: 'Bounds', label: 'Strength', tip: 'Wall: bounce (0 = slide, 1 = elastic). Soft: how hard they are pulled back.', when: boundsOn },
	boundsCenter: { part: 'root', section: 'Bounds', label: 'Center', tip: 'Offset of the box centre from the orb (world axes).', when: boundsOn },

	dancerIntensity: { part: 'emitter', section: 'Emission', label: 'Rate', tip: 'Emission rate (infinite life: share of the capacity kept alive).' },
	dancerSize: { part: 'emitter', section: 'Emission', label: 'Emitter Size', tip: 'Size of each emitter (member): the particles are born in this size.' },
	dancerHyperSize: { part: 'emitter', section: 'Emission', label: 'Emitter Hyper Size', tip: 'Makes the emitters much bigger (size x (1 + 100 x this)).' },
	life: { part: 'emitter', section: 'Emission', label: 'Life', tip: 'Lifetime of a particle (seconds).' },
	infiniteLife: { part: 'emitter', section: 'Emission', label: 'Infinite Life', tip: 'Particles never die: Rate x Capacity particles stay alive.' },
	emitterShape: { part: 'emitter', section: 'Emission', label: 'Shape', tip: 'Shape the particles are born on or in.' },
	emitterScale: { part: 'emitter', section: 'Emission', label: 'Shape Scale', tip: 'Scale of the emitter shape on each axis.' },
	emitterSurfaceFactor: { part: 'emitter', section: 'Emission', label: 'Surface', tip: 'Share of particles born on the surface of the shape.' },
	emitterVolumeFactor: { part: 'emitter', section: 'Emission', label: 'Volume', tip: 'Share of particles born inside the shape.' },
	emitterPositionNoise: { part: 'emitter', section: 'Emission', label: 'Position Noise', tip: 'Moves the birth positions with a noise, relative to the member size (0.5 = half its size).' },
	emitterPositionNoiseFrequency: { part: 'emitter', section: 'Emission', label: 'Noise Frequency', tip: 'Frequency of the position noise.', when: (v) => Number(v('emitterPositionNoise')) > 0 },
	emitterPositionNoiseRadius: { part: 'emitter', section: 'Emission', label: 'Noise Radius', tip: 'Where the noise applies: 1 = the whole member, less = only near its centre.', when: (v) => Number(v('emitterPositionNoise')) > 0 },
	forceWeight: { part: 'emitter', section: 'Physics', label: 'Force Weight', tip: 'How much the forces move these particles.' },
	drag: { part: 'emitter', section: 'Physics', label: 'Drag', tip: 'Slows the particles down.' },
	velocityDrag: { part: 'emitter', section: 'Physics', label: 'Velocity Drag', tip: 'Drag growing with the speed.' },
	noisyDrag: { part: 'emitter', section: 'Physics', label: 'Noisy Drag', tip: 'Drag varying in space with a noise.' },
	noisyDragFrequency: { part: 'emitter', section: 'Physics', label: 'Noisy Drag Frequency', tip: 'Frequency of the noisy drag.', when: (v) => Number(v('noisyDrag')) > 0 },
	activateCollision: { part: 'emitter', section: 'Physics', label: 'Collision', tip: 'Collision of the particles (not active in the engine yet).' },

	color: { part: 'rendering', section: 'Color', label: 'Color', tip: 'Main colour of the particles (HDR).' },
	alpha: { part: 'rendering', section: 'Color', label: 'Alpha', tip: 'Opacity of the particles.' },
	hdrMultiplier: { part: 'rendering', section: 'Color', label: 'Glow', tip: 'HDR boost of the colours (bloom).' },
	lightIntensity: { part: 'rendering', section: 'Color', label: 'Light Intensity', tip: 'Intensity of the lights carried by the members, if any.' },
	colorOverLife: { part: 'rendering', section: 'Color Over Life', label: 'Color Over Life', tip: 'Colour of a particle from its birth (left) to its death (right).' },
	colorLifeBlend: { part: 'rendering', section: 'Color Over Life', label: 'Blend', tip: 'How much the colour over life replaces the main colour (0 = not at all).' },
	colorOverSpeed: { part: 'rendering', section: 'Color Over Speed', label: 'Color Over Speed', tip: 'Colour of a particle from still (left) to Max Speed (right).' },
	colorSpeedBlend: { part: 'rendering', section: 'Color Over Speed', label: 'Blend', tip: 'How much the colour over speed replaces the colour (0 = not at all, 1 = only the gradient).' },
	colorMaxSpeed: { part: 'rendering', section: 'Color Over Speed', label: 'Max Speed', tip: 'Speed reaching the right end of the gradient.', when: (v) => Number(v('colorSpeedBlend')) > 0 },
	alphaSpeedThreshold: { part: 'rendering', section: 'Color Over Speed', label: 'Alpha Speed Threshold', tip: 'Particles slower than this fade out (0 = off).' },
	renderType: { part: 'rendering', section: 'Particles', label: 'Render Type', tip: 'Unlit: glowing points (opaque or additive). Lit: cubes, spheres or a mesh lit by the scene lights.' },
	particleSize: { part: 'rendering', section: 'Particles', label: 'Size', tip: 'Size of a particle.' },
	particleHyperSize: { part: 'rendering', section: 'Particles', label: 'Hyper Size', tip: 'Makes the particles much bigger (size x (1 + 100 x this)).' },
	meshOpacity: { part: 'rendering', section: 'Particles', label: 'Mesh Opacity', tip: 'Opacity of the emitter mesh drawn with the particles.' },
	meshColorIntensity: { part: 'rendering', section: 'Particles', label: 'Mesh Color Intensity', tip: 'Brightness of the emitter mesh.' },
	metallic: { part: 'rendering', section: 'Particles', label: 'Metallic', tip: '0 = plastic, 1 = metal (reflects its surroundings).', when: (v) => LIT.has(String(v('renderType'))) },
	smoothness: { part: 'rendering', section: 'Particles', label: 'Smoothness', tip: '0 = rough, 1 = mirror (sharp highlights).', when: (v) => LIT.has(String(v('renderType'))) },

	// Set aside for now (textures, custom mesh, optical flow goes to the forces, grid emission does not exist yet),
	// legacy colours replaced by the gradients, values Unity computes itself
	// Freeze of the VFX (Unity's paused): the console's Simulation shows Emitting instead (Clément, 2026-12-13)
	paused: { part: 'root', section: HIDDEN },
	// Same as Reset (Chataigne's "Kill All Particle")
	killAllParticle: { part: 'root', section: HIDDEN },
	textureOpacity: { part: 'root', section: HIDDEN },
	textureFolderPath: { part: 'root', section: HIDDEN },
	textureName: { part: 'root', section: HIDDEN },
	useSpoutTexture: { part: 'root', section: HIDDEN },
	customMeshName: { part: 'root', section: HIDDEN },
	opticalFlowWeight: { part: 'root', section: HIDDEN },
	gridDimension: { part: 'root', section: HIDDEN },
	gridDensity: { part: 'root', section: HIDDEN },
	colorLife: { part: 'root', section: HIDDEN },
	colorLifeRange: { part: 'root', section: HIDDEN },
	colorSpeed: { part: 'root', section: HIDDEN },
	colorSpeedRange: { part: 'root', section: HIDDEN },
	infiniteCount: { part: 'root', section: HIDDEN },
	particleSizeOut: { part: 'root', section: HIDDEN },
	sizeOverLife: { part: 'rendering', section: 'Particles', label: 'Size Over Life' }
};

/** Light group: the light, then the effects. Unlisted fields keep their [Header] in the root part. */
const LIGHT_EFFECT_HEADERS = new Set(['Oscillation', 'Beat', 'Colour noise']);

/** Pattern components on a group's GameObject: the shapes, stacked like modifiers. */
export const SHAPES: { component: string; label: string; icon: string; tip: string }[] = [
	{ component: 'CircleDancePattern', label: 'Circle', icon: '○', tip: 'Members on a circle (group local XY plane).' },
	{ component: 'LineDancePattern', label: 'Line', icon: '─', tip: 'Members on a line, with an optional oscillation across it.' },
	{ component: 'NoiseDancePattern', label: 'Noise', icon: '≈', tip: 'Each member wanders around its place.' },
	{ component: 'ManualDancePattern', label: 'Manual', icon: '✥', tip: 'Members placed by hand.' },
	{ component: 'NBodyProblemPattern', label: 'Gravity', icon: '☍', tip: 'Members attract each other (n-body).' }
];
const SHAPE_FIELDS: Record<string, { label: string; tip: string; section?: string }> = {
	weight: { label: 'Weight', tip: 'How much this shape applies (0 = no effect; the shape stays until its × is clicked).' },
	blendMode: { label: 'Blend', tip: 'Add: adds to the shapes above. Multiply: scales them. Replace: replaces them.' },
	speedWeight: { label: 'Speed', tip: 'Speed of this shape\'s own animation.' },
	oscilatingDirection: { label: 'Oscillation', tip: 'Oscillation across the line.' },
	oscilatingSize: { label: 'Oscillation Size', tip: 'Size of the oscillation.' },
	lineAxis: { label: 'Line Axis', tip: 'Direction of the line (pattern space). Z with a Circle makes a helix.' },
	oscillationAxis: { label: 'Oscillation Axis', tip: 'Direction of the oscillation across the line.' },
	amplitude: { label: 'Amplitude', tip: 'How far each member wanders (group units).' },
	frequency: { label: 'Frequency', tip: 'How fast it wanders (Hz).' },
	axes: { label: 'Axes', tip: 'Wandering on each axis (0 = none on that axis).' },
	seed: { label: 'Seed', tip: 'Another seed gives other paths.' },
	G: { label: 'Gravity', tip: 'Gravitational constant.' },
	bodyMass: { label: 'Mass', tip: 'Mass of each member.' }
};

const node = (id: number | string | bigint) => appState.session?.getNodeData(id as never) ?? null;
export const childrenOf = (n: UiNodeDto | null | undefined) =>
	(n?.children ?? []).map((id) => node(id)).filter((c): c is UiNodeDto => c != null);

/** A parameter with the console's label and tooltip (Unity's [Tooltip] wins when it has one). */
export interface Item {
	node: UiNodeDto;
	label: string | null;
	tip: string | null;
}
function relabel(param: UiNodeDto, label?: string, tip?: string): Item {
	return { node: param, label: label ?? null, tip: param.meta.description || tip || null };
}

export interface Section {
	key: string;
	label: string;
	params: Item[];
}

export interface Shape {
	label: string;
	icon: string;
	tip: string;
	component: UiNodeDto;
	weight: UiNodeDto | null;
	active: boolean;
	params: Item[];
}

export interface GroupView {
	kind: GroupKind;
	name: string;
	component: UiNodeDto;
	sections: Record<GroupPart, Section[]>;
	shapes: Shape[];
	transform: Item[];
}

/** The group component of a group's GameObject folder, if it has one. */
export function groupComponent(object: UiNodeDto): UiNodeDto | null {
	if (!object.decl_id.startsWith('oxn:')) return null;
	return childrenOf(object).find((c) => c.decl_id.startsWith('oxn:') && c.decl_id.slice(4) in GROUP_COMPONENTS) ?? null;
}

/** Fields (and triggers) of a component with their C# [Header] ('' when none). */
function fields(component: UiNodeDto): [UiNodeDto, string][] {
	const out: [UiNodeDto, string][] = [];
	for (const child of childrenOf(component)) {
		if (child.decl_id.startsWith('oxp:')) out.push([child, '']);
		else if (child.decl_id.startsWith('oxs:'))
			for (const p of childrenOf(child)) if (p.decl_id.startsWith('oxp:')) out.push([p, child.decl_id.slice(4)]);
	}
	return out;
}

const paramValue = (p: UiNodeDto | undefined): unknown =>
	p?.data.kind === 'parameter' ? (p.data.param.value as { value?: unknown } | undefined)?.value : undefined;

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

export function groupView(object: UiNodeDto): GroupView | null {
	const component = groupComponent(object);
	if (!component) return null;
	const kind = GROUP_COMPONENTS[component.decl_id.slice(4)];
	const all = fields(component);
	const byName = new Map(all.map(([p]) => [p.decl_id.slice(4), p]));
	const values: Values = (f) => paramValue(byName.get(f));
	const sections: Record<GroupPart, Map<string, Section>> = {
		root: new Map(),
		pattern: new Map(),
		emitter: new Map(),
		rendering: new Map(),
		effects: new Map()
	};
	// Section order: as first declared in the tables, then as met
	const add = (part: GroupPart, section: string, p: UiNodeDto, label?: string, tip?: string) => {
		const map = sections[part];
		if (!map.has(section)) map.set(section, { key: section, label: section, params: [] });
		map.get(section)!.params.push(relabel(p, label, tip));
	};
	const order = (part: GroupPart, specs: [string, { section: string; part?: GroupPart }][]) => {
		for (const [, s] of specs)
			if ((s.part ?? 'pattern') === part && s.section !== HIDDEN && !sections[part].has(s.section))
				sections[part].set(s.section, { key: s.section, label: s.section, params: [] });
	};
	order('pattern', Object.entries(PATTERN));
	if (kind === 'orbs') for (const part of ['root', 'emitter', 'rendering'] as GroupPart[]) order(part, Object.entries(ORB));

	let sectionVisible = (_h: string) => true;
	if (kind === 'forces') {
		const type = values('forceType');
		if (typeof type === 'string' && type in FORCE_SECTIONS)
			sectionVisible = (h) => h === 'General Parameters' || h === FORCE_SECTIONS[type];
	}
	for (const [p, header] of all) {
		const name = p.decl_id.slice(4);
		const own = kind === 'orbs' ? ORB[name] : undefined;
		const common = PATTERN[name];
		// An orb's intensity is its emission rate
		const spec: Spec | undefined = own ?? (common ? { part: 'pattern', ...common } : undefined);
		if (spec) {
			if (spec.section === HIDDEN || (spec.when && !spec.when(values))) continue;
			add(spec.part, spec.section, p, spec.label, spec.tip);
			continue;
		}
		if (!sectionVisible(header)) continue;
		const part: GroupPart = kind === 'lights' && LIGHT_EFFECT_HEADERS.has(header) ? 'effects' : 'root';
		add(part, header || 'General', p);
	}

	const objects = childrenOf(object).filter((c) => c.decl_id.startsWith('oxn:'));
	const shapes: Shape[] = [];
	for (const s of SHAPES) {
		const c = objects.find((o) => o.decl_id === `oxn:${s.component}`);
		if (!c) continue;
		const shapeFields = fields(c);
		const weight = shapeFields.find(([p]) => p.decl_id === 'oxp:weight')?.[0] ?? null;
		shapes.push({
			...s,
			component: c,
			weight,
			active: Number(paramValue(weight ?? undefined) ?? 1) > 0,
			params: shapeFields.map(([p]) => {
					const f = SHAPE_FIELDS[p.decl_id.slice(4)];
					return relabel(p, f?.label, f?.tip);
				})
		});
	}
	const transformNode = objects.find((o) => o.decl_id === 'oxn:Transform');
	const transform = childrenOf(transformNode)
		.filter((p) => p.decl_id.startsWith('oxp:') && !/scale/i.test(p.decl_id))
		.map((p) => relabel(p, /rot/i.test(p.decl_id) ? 'Rotation' : /pos/i.test(p.decl_id) ? 'Position' : undefined));

	const done = (m: Map<string, Section>) => [...m.values()].filter((s) => s.params.length);
	return {
		kind,
		name: displayName(object.meta.label),
		component,
		sections: {
			root: done(sections.root),
			pattern: done(sections.pattern),
			emitter: done(sections.emitter),
			rendering: done(sections.rendering),
			effects: done(sections.effects)
		},
		shapes,
		transform
	};
}
