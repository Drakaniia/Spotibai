// Ported from OpenTune (GPL-3.0): web/app/src/lib/keyboardFocus.test.ts. Modified for Spotibai, 2026-12-05.
// No DOM environment here: the root is a stand-in with its own window to listen on.
import { afterEach, expect, it } from 'vitest';
import { installKeyboardFocus } from './keyboardFocus';

let uninstall: (() => void) | null = null;
afterEach(() => {
	uninstall?.();
	uninstall = null;
});

function fakeRoot() {
	const view = new EventTarget();
	const root = { dataset: {} as DOMStringMap, ownerDocument: { defaultView: view } };
	return { root, view, el: root as unknown as HTMLElement };
}

const key = (view: EventTarget, k: string, init: Partial<KeyboardEventInit> = {}) =>
	view.dispatchEvent(Object.assign(new Event('keydown'), { key: k, metaKey: false, ctrlKey: false, altKey: false, ...init }));

it('shows focus for the keyboard and hides it again for the pointer', () => {
	const { root, view, el } = fakeRoot();
	uninstall = installKeyboardFocus(el);
	expect(root.dataset.keyboard).toBeUndefined();
	key(view, 'Tab');
	expect(root.dataset.keyboard).toBe('true');
	view.dispatchEvent(new Event('pointerdown'));
	expect(root.dataset.keyboard).toBeUndefined();
	key(view, 'ArrowDown');
	expect(root.dataset.keyboard).toBe('true');
});

it('ignores typing and shortcuts', () => {
	const { root, view, el } = fakeRoot();
	uninstall = installKeyboardFocus(el);
	key(view, 'a');
	key(view, ' ');
	key(view, 'ArrowRight', { ctrlKey: true });
	expect(root.dataset.keyboard).toBeUndefined();
});
