// Small coloured icons of the Particle Editor (like MapGyver2's outliner): one per kind of item, one per force type.
// 16 x 16 viewBox, stroked paths (dots are tiny closed paths with a round cap).
export interface BalletIcon {
	color: string;
	path: string;
	fill?: boolean;
}

const ORB = '#4fd1c5';
const FORCE = '#a78bfa';
const LIGHT = '#f6c34a';

export const BALLET_ICONS: Record<string, BalletIcon> = {
	orb: { color: ORB, path: 'M8 8h.01M3.5 5h.01M12.5 4.5h.01M3 11.5h.01M12.5 11.5h.01M8 3h.01M8 13h.01', fill: false },
	light: { color: LIGHT, path: 'M8 2.5a3.6 3.6 0 0 0-2 6.6V11h4V9.1A3.6 3.6 0 0 0 8 2.5zM6.3 13.2h3.4' },
	Standard: { color: FORCE, path: 'M9.5 1.8 4.5 9h3.2l-1.2 5.2L11.5 7H8.3z' },
	Radial: { color: FORCE, path: 'M8 1.8v4M8 10.2v4M1.8 8h4M10.2 8h4M6.3 3.5 8 1.8l1.7 1.7M6.3 12.5 8 14.2l1.7-1.7M3.5 6.3 1.8 8l1.7 1.7M12.5 6.3 14.2 8l-1.7 1.7' },
	Axial: { color: FORCE, path: 'M8 2v12M5.8 4.2 8 2l2.2 2.2M5.8 11.8 8 14l2.2-2.2' },
	Linear: { color: '#f6a04a', path: 'M2 8h11M9.5 4.5 13 8l-3.5 3.5' },
	Orthoradial: { color: FORCE, path: 'M12.6 5.4A5.3 5.3 0 1 0 13.3 9M12.8 2.4v3.2H9.6' },
	Curl: { color: FORCE, path: 'M11.5 3.5C9.5 1.5 4.5 2 4.5 5.2S11.5 7.8 11.5 11 6.5 14.5 4.5 12.5' },
	Perlin: { color: FORCE, path: 'M1.8 9.5c1.4-3.2 2.8-3.2 4.2 0s2.8 3.2 4.2 0 2.8-3.2 4-1' },
	Orthoaxial: { color: FORCE, path: 'M8 2.5v11M2.2 8h3.6M10.2 8h3.6M4 6.2 2.2 8 4 9.8M12 6.2 13.8 8 12 9.8' },
	Spiral: { color: FORCE, path: 'M8 8.2c.8 0 1-1.2.2-1.6-1.4-.6-2.8.8-2.3 2.4.7 2 3.6 2.2 4.9.3 1.6-2.4-.2-5.8-3.2-5.8-3.6 0-5.5 4.2-3.6 7.2' }
};

export function balletIcon(kind: string, type?: string): BalletIcon {
	if (kind === 'orbs') return BALLET_ICONS.orb;
	if (kind === 'lights') return BALLET_ICONS.light;
	return BALLET_ICONS[type ?? 'Standard'] ?? BALLET_ICONS.Standard;
}
