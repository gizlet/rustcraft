// The handheld shell publishes backing-pixel dimensions on gizlet:resize.
addToLibrary({
  rustcraft_guest_active() { return Number(!document.hidden && globalThis.gizletInput.active()); },
  rustcraft_watch_activity(suspend, state) {
    const pause = () => {{{ makeDynCall('vp', 'suspend') }}}(state);
    const check = () => { if (document.hidden || !globalThis.gizletInput.active()) pause(); };
    // A hidden tab may never run its next animation frame. Its child frames
    // inherit document visibility even when the outer player owns the focus.
    document.addEventListener('visibilitychange', check);
    window.addEventListener('pagehide', pause);
    if (globalThis.gizletInput.hosted) {
      // guest() installed its message handler before Rust started.
      window.addEventListener('message', event => { if (event.source === parent) check(); });
    } else {
      window.addEventListener('blur', pause);
    }
  },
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
