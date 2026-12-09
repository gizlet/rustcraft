// The handheld shell publishes backing-pixel dimensions on gizlet:resize.
addToLibrary({
  rustcraft_guest_active() { return Number(globalThis.gizletInput.active()); },
  rustcraft_screen_pixels(axis) {
    const view = window.gizletViewport;
    return axis === 0 ? view.pixelWidth : view.pixelHeight;
  },
  rustcraft_status_error(message) {
    const status = document.querySelector('#status');
    status.hidden = false;
    status.textContent = UTF8ToString(message);
  },
});
