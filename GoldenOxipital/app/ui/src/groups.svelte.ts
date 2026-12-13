// MapGyver2-like groups: a dancer group (orbs, forces, lights) shows as two parts, its Pattern (where its dancers
// are: count, patterns, size, orientation, master) and its Shared Orb / Force / Light (what each dancer is). The
// fields stay where Unity has them (same addresses); only the presentation regroups them into clear categories.
import { appState, type UiNodeDto } from 'golden_ui';

export type GroupPart = 'all' | 'pattern' | 'shared';

/** Which part of which group the Particle Editor asked the Inspector to show. */
export const groupFocus = $state<{ node: number | null; part: GroupPart }>({ node: null, part: 'all' });

/** Group component short class name → its kind and the label of its shared part. */
export const GROUP_COMPONENTS: Record<string, { kind: 'orbs' | 'forces' | 'lights'; shared: string }> = {
	OrbGroup: { kind: 'orbs', shared: 'Shared Orb' },
	FakeOrbGroup: { kind: 'orbs', shared: 'Shared Orb' },
	StandardForceGroup: { kind: 'forces', shared: 'Shared Force' },
	LightGroup: { kind: 'lights', shared: 'Shared Light' }
};

/** [Header]s of DancerGroup (common to every group): they belong to the pattern. */
const PATTERN_HEADERS = new Set(['Patterns', 'Animation', 'Dancer', 'Master']);
/** Pattern components on a group's GameObject. */
const PATTERN_COMPONENTS = new Set([
	'CircleDancePattern',
	'LineDancePattern',
	'ManualDancePattern',
	'NBodyProblemPattern',
	'NoiseDancePattern'
]);

export interface Category {
	key: string;
	label: string;
	params: UiNodeDto[];
	/** Folded when first shown. */
	folded?: boolean;
}

/** Categories of the pattern part, by field. Fields not listed keep their C# [Header]. */
const PATTERN_CATEGORIES: [string, string[]][] = [
	['Dancers', ['count', 'dancerIntensity', 'dancerSize', 'dancerHyperSize', 'dancerSizeSpread', 'dancerWeightSizeFactor', 'countDeadZone']],
	['Pattern Shape', ['patternSize', 'patternSizeSpread', 'patternAxisSpread']],
	['Pattern Motion', ['patternSpeed', 'patternSpeedRandom', 'patternTimeOffset']],
	['Orientation', ['dancerRotation', 'dancerLookAt', 'dancerLookAtMode']],
	['Master', ['targetMasterBallet', 'masterBalletTransition', 'masterSyncIntensity', 'masterSyncSize']]
];

/** Categories of an orb group's own fields (OrbGroup has 30 fields under "Appearance" alone). */
const ORB_CATEGORIES: [string, string[]][] = [
	['Emitter', ['life', 'emitterShape', 'emitterScale', 'emitterSurfaceFactor', 'emitterVolumeFactor']],
	['Emitter Noise', ['emitterPositionNoise', 'emitterPositionNoiseFrequency', 'emitterPositionNoiseRadius']],
	['Infinite Life', ['infiniteLife', 'infiniteCount', 'maxInfiniteParticles']],
	['Color', ['color', 'alpha', 'hdrMultiplier']],
	['Color Over Life', ['colorLife', 'colorOverLife', 'colorLifeRange', 'colorLifeBlend']],
	['Color By Speed', ['colorSpeed', 'colorOverSpeed', 'colorSpeedRange', 'colorSpeedBlend', 'colorMaxSpeed', 'alphaSpeedThreshold']],
	['Particles', ['particleSize', 'particleHyperSize', 'renderType']],
	['Mesh & Lit', ['meshOpacity', 'meshColorIntensity', 'metallic', 'smoothness', 'lightIntensity']],
	['Texture', ['textureOpacity', 'textureFolderPath', 'textureName', 'useSpoutTexture']],
	['Physics', ['forceWeight', 'drag', 'velocityDrag', 'noisyDrag', 'noisyDragFrequency', 'activateCollision', 'opticalFlowWeight']],
	['Bounds', ['boundsMode', 'boundsSize', 'boundsStrength', 'boundsCenter']]
];
/** Values the orb group computes itself or reserves (read by the VFX): shown folded under "Internal". */
const ORB_INTERNAL = new Set([
	'particleSizeOut',
	'boundsCenterOut',
	'boundsStep',
	'infiniteRankBase',
	'gridDimension',
	'gridDensity',
	'customMeshName'
]);

const node = (id: number | string | bigint) => appState.session?.getNodeData(id as never) ?? null;
export const childrenOf = (n: UiNodeDto | null | undefined) =>
	(n?.children ?? []).map((id) => node(id)).filter((c): c is UiNodeDto => c != null);

export interface GroupParts {
	component: UiNodeDto;
	componentName: string;
	sharedLabel: string;
	pattern: Category[];
	patterns: UiNodeDto[];
	shared: Category[];
	others: UiNodeDto[];
}

/** The group component of a group's GameObject folder, if it has one. */
export function groupComponent(object: UiNodeDto): UiNodeDto | null {
	if (!object.decl_id.startsWith('oxn:')) return null;
	return childrenOf(object).find((c) => c.decl_id.startsWith('oxn:') && c.decl_id.slice(4) in GROUP_COMPONENTS) ?? null;
}

/** A field with its C# [Header] ('' when it has none). */
function fields(component: UiNodeDto): [UiNodeDto, string][] {
	const out: [UiNodeDto, string][] = [];
	for (const child of childrenOf(component)) {
		if (child.decl_id.startsWith('oxp:')) out.push([child, '']);
		else if (child.decl_id.startsWith('oxs:'))
			for (const p of childrenOf(child)) if (p.decl_id.startsWith('oxp:')) out.push([p, child.decl_id.slice(4)]);
	}
	return out;
}

function categorize(
	list: [UiNodeDto, string][],
	order: [string, string[]][],
	sectionVisible: (header: string) => boolean,
	internal: Set<string>
): Category[] {
	const byName = new Map<string, string>();
	for (const [label, names] of order) for (const n of names) byName.set(n, label);
	const cats = new Map<string, Category>();
	for (const [label] of order) cats.set(label, { key: label, label, params: [] });
	const internals: Category = { key: '__internal', label: 'Internal', params: [], folded: true };
	for (const [param, header] of list) {
		const name = param.decl_id.slice(4);
		if (internal.has(name)) {
			internals.params.push(param);
			continue;
		}
		if (!sectionVisible(header)) continue;
		const label = byName.get(name) ?? (header || 'General');
		if (!cats.has(label)) cats.set(label, { key: label, label, params: [] });
		cats.get(label)!.params.push(param);
	}
	const result = [...cats.values()].filter((c) => c.params.length);
	if (internals.params.length) result.push(internals);
	return result;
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

export function groupParts(object: UiNodeDto): GroupParts | null {
	const component = groupComponent(object);
	if (!component) return null;
	const componentName = component.decl_id.slice(4);
	const all = fields(component);
	const patternFields = all.filter(([, h]) => h === '' || PATTERN_HEADERS.has(h));
	const sharedFields = all.filter(([, h]) => h !== '' && !PATTERN_HEADERS.has(h));
	let sectionVisible = (_h: string) => true;
	if (componentName === 'StandardForceGroup') {
		const type = sharedFields.concat(patternFields).find(([p]) => p.decl_id === 'oxp:forceType')?.[0];
		const value = type?.data.kind === 'parameter' ? type.data.param.value?.value : null;
		if (typeof value === 'string' && value in FORCE_SECTIONS)
			sectionVisible = (h) => h === 'General Parameters' || h === FORCE_SECTIONS[value];
	}
	const isOrb = GROUP_COMPONENTS[componentName].kind === 'orbs';
	const objects = childrenOf(object).filter((c) => c.decl_id.startsWith('oxn:') && c.node_id !== component.node_id);
	return {
		component,
		componentName,
		sharedLabel: GROUP_COMPONENTS[componentName].shared,
		pattern: categorize(patternFields, PATTERN_CATEGORIES, () => true, new Set()),
		patterns: objects.filter((c) => PATTERN_COMPONENTS.has(c.decl_id.slice(4))),
		shared: categorize(sharedFields, isOrb ? ORB_CATEGORIES : [], sectionVisible, isOrb ? ORB_INTERNAL : new Set()),
		others: objects.filter((c) => !PATTERN_COMPONENTS.has(c.decl_id.slice(4)))
	};
}
