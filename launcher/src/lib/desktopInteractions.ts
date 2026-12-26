/** Keep browser page actions out of the desktop shell, preserving normal text editing. */
export function installDesktopInteractions(target: Window, desktop: boolean): () => void {
  if (!desktop) return () => {};
  const contextMenu = (event: MouseEvent) => {
    const element = event.target;
    // Inputs keep the OS edit menu (undo/cut/copy/paste/select all). Application
    // menus still receive the event: preventing a browser default does not stop it.
    if (
      element instanceof Element &&
      element.closest(
        'input:not([type="button"]):not([type="submit"]), textarea, [contenteditable="true"]',
      )
    )
      return;
    event.preventDefault();
  };
  const browserShortcut = (event: KeyboardEvent) => {
    const key = event.key.toLowerCase();
    if (key === 'f5' || ((event.ctrlKey || event.metaKey) && ['r', 'p', 's'].includes(key))) {
      event.preventDefault();
    }
  };
  target.addEventListener('contextmenu', contextMenu, true);
  target.addEventListener('keydown', browserShortcut, true);
  return () => {
    target.removeEventListener('contextmenu', contextMenu, true);
    target.removeEventListener('keydown', browserShortcut, true);
  };
}
