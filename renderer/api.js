// Ponte com o backend Rust (Tauri). Mesma interface `window.api` da versão Electron.
(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const on = (ev, cb) => listen(ev, e => cb(e.payload));
  window.api = {
    list: () => invoke('list'),
    save: r => invoke('save_cmd', { r }),
    remove: id => invoke('remove', { id }),
    restore: r => invoke('restore', { r }),
    clearDone: () => invoke('clear_done'),
    settings: () => invoke('settings'),
    setLogin: on => invoke('set_login_cmd', { on }),
    testPopup: () => invoke('test_popup'),
    onChanged: cb => on('changed', cb),
    onSettings: cb => on('settings', cb),
    about: () => invoke('about'),
    notices: () => invoke('notices'),
    openLink: which => invoke('open_link', { which }),
    onAbout: cb => on('about', cb),
    // popup: pega os avisos pendentes ao abrir e depois escuta os novos
    onAlerts: cb => { on('alerts', cb); invoke('alerts').then(a => a.length && cb(a)); },
    popupSize: h => invoke('popup_size', { h }),
    popupAction: (key, action, minutes) => invoke('popup_action', { key, action, minutes: Math.round(minutes) })
  };

  // botões da janela (sem moldura nativa)
  document.addEventListener('DOMContentLoaded', () => {
    const ctl = document.getElementById('win-ctl');
    if (!ctl) return;
    const w = window.__TAURI__.window.getCurrentWindow();
    ctl.addEventListener('click', e => {
      const b = e.target.closest('[data-win]');
      if (!b) return;
      if (b.dataset.win === 'min') w.minimize();
      else if (b.dataset.win === 'max') w.toggleMaximize();
      else w.close();
    });
  });
})();
