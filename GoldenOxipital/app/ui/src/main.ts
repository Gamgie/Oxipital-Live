import { mount } from 'svelte';
import MainWindow from 'golden_ui/components/app/MainWindow.svelte';
import type { PanelSpawnRequest, UserPanelDefinitionMap } from 'golden_ui';
import type { UiDiscoveryDto } from 'golden_ui/generated/rust_protocol/UiDiscoveryDto';
import View3D from './View3D.svelte';
import PresetsPanel from './PresetsPanel.svelte';
import CameraPanel from './CameraPanel.svelte';
import { registerOxipitalInspectors } from './inspector';

registerOxipitalInspectors();

const rootElement = document.querySelector<HTMLElement>('#app')!;
rootElement.style.cssText = 'position:fixed;inset:0';

const discovery: UiDiscoveryDto = await (await fetch('/.well-known/golden-ui')).json();
const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

const userPanels: UserPanelDefinitionMap = {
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

// Golden's default workbench, plus the 3D view next to the dashboard
const initialPanels: PanelSpawnRequest[] = [
	{ panelId: 'outliner', panelType: 'outliner', initialWidth: 16 * rem, maximumWidth: 30 * rem },
	{ panelId: 'view3d', panelType: 'oxipitalView', position: { referencePanelId: 'outliner', direction: 'right' } },
	{ panelId: 'camera', panelType: 'oxipitalCamera', position: { referencePanelId: 'view3d', direction: 'within' }, inactive: true },
	{ panelId: 'presets', panelType: 'oxipitalPresets', position: { referencePanelId: 'view3d', direction: 'within' }, inactive: true },
	{ panelId: 'dashboard', panelType: 'dashboard', position: { referencePanelId: 'view3d', direction: 'within' }, inactive: true },
	{
		panelId: 'logger',
		panelType: 'logger',
		initialHeight: 14 * rem,
		minimumHeight: 8 * rem,
		position: { referencePanelId: 'view3d', direction: 'below' }
	},
	{ panelId: 'warnings', panelType: 'warnings', position: { referencePanelId: 'logger', direction: 'within' }, inactive: true },
	{
		panelId: 'inspector',
		panelType: 'inspector',
		initialWidth: 30 * rem,
		minimumWidth: 22 * rem,
		position: { referencePanelId: 'view3d', direction: 'right' }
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
