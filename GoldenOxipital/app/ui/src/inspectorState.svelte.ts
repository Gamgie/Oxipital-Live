// Inspector state kept across reloads: which pattern shapes are on screen (a shape at weight 0 stays until its × is
// clicked) and whether the Advanced section is open.
const KEY = 'oxipital.groupInspector';
const saved = (() => {
	try {
		return JSON.parse(localStorage.getItem(KEY) ?? '{}') as { shapes?: Record<string, boolean>; advanced?: boolean };
	} catch {
		return {};
	}
})();

export const shapeShown = $state<Record<string, boolean>>(saved.shapes ?? {});
export const advancedOpen = $state({ open: saved.advanced ?? false });

function save() {
	localStorage.setItem(KEY, JSON.stringify({ shapes: shapeShown, advanced: advancedOpen.open }));
}
export function setShapeShown(key: string, value: boolean) {
	shapeShown[key] = value;
	save();
}
$effect.root(() => {
	$effect(() => {
		void advancedOpen.open;
		save();
	});
});
