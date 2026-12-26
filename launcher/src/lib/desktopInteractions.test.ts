import { afterEach, describe, expect, it } from 'vitest';
import { installDesktopInteractions } from './desktopInteractions';

let remove = () => {};
afterEach(() => {
  remove();
  document.body.replaceChildren();
});
describe('desktop page interactions', () => {
  it('suppresses browser page menus without swallowing application context handlers', () => {
    remove = installDesktopInteractions(window, true);
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    let reached = false;
    document.body.addEventListener(
      'contextmenu',
      () => {
        reached = true;
      },
      { once: true },
    );
    document.body.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(reached).toBe(true);
  });
  it('keeps text editing context menus and copy/paste shortcuts', () => {
    remove = installDesktopInteractions(window, true);
    const input = document.createElement('input');
    document.body.append(input);
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    input.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    for (const key of ['c', 'v', 'x', 'a', 'z']) {
      const edit = new KeyboardEvent('keydown', {
        key,
        ctrlKey: true,
        bubbles: true,
        cancelable: true,
      });
      input.dispatchEvent(edit);
      expect(edit.defaultPrevented).toBe(false);
    }
  });
  it('blocks page reload, print and save-page shortcuts in the desktop shell', () => {
    remove = installDesktopInteractions(window, true);
    for (const [key, ctrlKey] of [
      ['F5', false],
      ['r', true],
      ['p', true],
      ['s', true],
    ] as const) {
      const event = new KeyboardEvent('keydown', { key, ctrlKey, cancelable: true });
      window.dispatchEvent(event);
      expect(event.defaultPrevented).toBe(true);
    }
  });
  it('does not change browser behavior outside the Tauri application', () => {
    remove = installDesktopInteractions(window, false);
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
    document.body.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });
});
