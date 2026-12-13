import { mount } from 'svelte';
import MainWindow from 'golden_ui/components/app/MainWindow.svelte';
import { appState, type PanelSpawnRequest, type UserPanelDefinitionMap } from 'golden_ui';
import type { UiDiscoveryDto } from 'golden_ui/generated/rust_protocol/UiDiscoveryDto';
import PresetsPanel from './PresetsPanel.svelte';
import CameraPanel from './CameraPanel.svelte';
import ParticleEditor from './ParticleEditor.svelte';
import { registerOxipitalInspectors } from './inspector';
import particlesIcon from './icons/particles.svg';
import cameraIcon from './icons/camera.svg';
import presetsIcon from './icons/presets.svg';

registerOxipitalInspectors();

const rootElement = document.querySelector<HTMLElement>('#app')!;
rootElement.style.cssText = 'position:fixed;inset:0';

const discovery: UiDiscoveryDto = await (await fetch('/.well-known/golden-ui')).json();
const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

// Title and icon only in the panel menu (Clément, 2026-12-13). The 3D view lives inside the Particle Editor.
const userPanels: UserPanelDefinitionMap = {
	oxipitalParticles: { title: 'Particle Editor', icon: particlesIcon, component: ParticleEditor },
	oxipitalCamera: { title: 'Camera', icon: cameraIcon, component: CameraPanel },
	oxipitalPresets: { title: 'Presets', icon: presetsIcon, component: PresetsPanel }
};

// The standalone "3D View" panel is gone: close its tab when an older saved layout (or a project) brings it back.
setInterval(() => {
	for (let i = 0; i < 8; i++) {
		const old = appState.panels?.getPanelByType('oxipitalView');
		if (!old) break;
		old.close();
	}
}, 1000);

// Golden's default workbench, plus the Oxipital panels next to the dashboard. `required` panels are added back to a
// saved layout that lacks them (a layout saved by an older version).
const initialPanels: PanelSpawnRequest[] = [
	{ panelId: 'outliner', panelType: 'outliner', initialWidth: 16 * rem, maximumWidth: 30 * rem },
	{ panelId: 'particles', panelType: 'oxipitalParticles', required: true, position: { referencePanelId: 'outliner', direction: 'right' } },
	{ panelId: 'camera', panelType: 'oxipitalCamera', required: true, position: { referencePanelId: 'particles', direction: 'within' }, inactive: true },
	{ panelId: 'presets', panelType: 'oxipitalPresets', required: true, position: { referencePanelId: 'particles', direction: 'within' }, inactive: true },
	{ panelId: 'dashboard', panelType: 'dashboard', position: { referencePanelId: 'particles', direction: 'within' }, inactive: true },
	{
		panelId: 'logger',
		panelType: 'logger',
		initialHeight: 14 * rem,
		minimumHeight: 8 * rem,
		position: { referencePanelId: 'particles', direction: 'below' }
	},
	{ panelId: 'warnings', panelType: 'warnings', position: { referencePanelId: 'logger', direction: 'within' }, inactive: true },
	{
		panelId: 'inspector',
		panelType: 'inspector',
		initialWidth: 30 * rem,
		minimumWidth: 22 * rem,
		position: { referencePanelId: 'particles', direction: 'right' }
	}
] as PanelSpawnRequest[];

mount(MainWindow, {
	target: rootElement,
	props: {
		application: discovery.application,
		appIcon: './golden-oxipital-icon.png',
		httpBaseUrl: `${location.origin}/api/ui`,
		wsUrl: `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/ui/ws`,
		userPanels,
		initialPanels
	}
});
