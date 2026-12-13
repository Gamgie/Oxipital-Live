import { mount } from 'svelte';
import MainWindow from 'golden_ui/components/app/MainWindow.svelte';
import type { PanelSpawnRequest, UserPanelDefinitionMap } from 'golden_ui';
import type { UiDiscoveryDto } from 'golden_ui/generated/rust_protocol/UiDiscoveryDto';
import View3D from './View3D.svelte';
import PresetsPanel from './PresetsPanel.svelte';
import CameraPanel from './CameraPanel.svelte';
import ParticleEditor from './ParticleEditor.svelte';
import { registerOxipitalInspectors } from './inspector';

registerOxipitalInspectors();

const rootElement = document.querySelector<HTMLElement>('#app')!;
rootElement.style.cssText = 'position:fixed;inset:0';

const discovery: UiDiscoveryDto = await (await fetch('/.well-known/golden-ui')).json();
const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

const userPanels: UserPanelDefinitionMap = {
	oxipitalParticles: {
		title: 'Particle Editor',
		description: 'Orbs, forces and lights of the ballet, with the 3D view (like MapGyver2).',
		component: ParticleEditor
	},
	oxipitalView: {
		title: '3D View',
		description: 'Dancers of the Oxipital scene, live from Unity.',
		component: View3D
	},
	oxipitalCamera: {
		title: 'Camera',
		description: "What Unity's camera renders, small and a few times a second.",
		component: CameraPanel
	},
	oxipitalPresets: {
		title: 'Presets',
		description: 'Presets of the Oxipital scene, with thumbnails and folders.',
		component: PresetsPanel
	}
};

// Golden's default workbench, plus the Oxipital panels next to the dashboard. `required` panels are added back to a
// saved layout that lacks them (a layout saved by an older version). The 3D view lives inside the Particle Editor;
// the standalone "3D View" panel type stays registered so older layouts still open (close its tab).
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
