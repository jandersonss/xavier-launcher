(function (global) {
  'use strict';

  var cfg = global.LauncherConfig;
  var luna = global.LunaBridge;
  var nav = global.TVNavigation;

  var state = {
    tvName: cfg.DEFAULT_SETTINGS.tvName,
    tvSubtitle: cfg.DEFAULT_SETTINGS.tvSubtitle,
    accentId: cfg.DEFAULT_SETTINGS.accentId,
    bgCategory: cfg.DEFAULT_SETTINGS.bgCategory,
    bgIndex: cfg.DEFAULT_SETTINGS.bgIndex,
    customBgUrl: cfg.DEFAULT_SETTINGS.customBgUrl,
    bgIntervalMin: cfg.DEFAULT_SETTINGS.bgIntervalMin,
    volume: 28,
    muted: false,
    backlight: 80,
    shortcutIds: null,
    installedApps: []
  };


  var ICON_CACHE_KEY = "xavier_icon_cache_v1";
  var iconCache = {};
  try {
    var rawCache = localStorage.getItem(ICON_CACHE_KEY);
    if (rawCache) iconCache = JSON.parse(rawCache) || {};
  } catch (e) {}

  function saveIconCache() {
    try {
      localStorage.setItem(ICON_CACHE_KEY, JSON.stringify(iconCache));
    } catch (e) {}
  }

  var iconQueue = [];
  var iconInFlight = 0;

  function processIconQueue() {
    while (iconInFlight < 4 && iconQueue.length > 0) {
      var next = iconQueue.shift();
      if (iconCache[next.cacheKey]) {
        next.onLoaded(iconCache[next.cacheKey]);
        continue;
      }
      (function (task) {
        iconInFlight++;
        luna.readIconDataUrl(task.rawPath, function (err, dataUrl) {
          iconInFlight--;
          if (!err && dataUrl) {
            iconCache[task.cacheKey] = dataUrl;
            saveIconCache();
            task.onLoaded(dataUrl);
          }
          processIconQueue();
        });
      })(next);
    }
  }

  var activeBgLayer = 'a';
  var toastTimer = null;
  var bgRotateTimer = null;

  function getSvgIcon(type) {
    var icons = {
      youtube: '<svg viewBox="0 0 24 24"><path d="M22.54 6.42a2.78 2.78 0 0 0-1.94-2C18.88 4 12 4 12 4s-6.88 0-8.6.46a2.78 2.78 0 0 0-1.94 2A29 29 0 0 0 1 11.75a29 29 0 0 0 .46 5.33A2.78 2.78 0 0 0 3.4 19c1.72.46 8.6.46 8.6.46s6.88 0 8.6-.46a2.78 2.78 0 0 0 1.94-2 29 29 0 0 0 .46-5.25 29 29 0 0 0-.46-5.33z"/><polygon points="9.75 15.02 15.5 11.75 9.75 8.48 9.75 15.02"/></svg>',
      tv: '<svg viewBox="0 0 24 24"><rect x="2" y="7" width="20" height="15" rx="2" ry="2"/><polyline points="17 2 12 7 7 2"/></svg>',
      kodi: '<svg viewBox="0 0 24 24"><polygon points="12 2 22 12 12 22 2 12 12 2"/><circle cx="12" cy="12" r="3"/></svg>',
      gamepad: '<svg viewBox="0 0 24 24"><line x1="6" y1="12" x2="10" y2="12"/><line x1="8" y1="10" x2="8" y2="14"/><line x1="15" y1="13" x2="15.01" y2="13"/><line x1="18" y1="11" x2="18.01" y2="11"/><rect x="2" y="6" width="20" height="12" rx="6"/></svg>',
      hdmi: '<svg viewBox="0 0 24 24"><path d="M4 7h16v6l-2 4H6l-2-4V7z"/><line x1="8" y1="11" x2="16" y2="11"/></svg>',
      antenna: '<svg viewBox="0 0 24 24"><path d="M2 12h20"/><path d="M12 2v20"/><circle cx="12" cy="12" r="4"/></svg>',
      terminal: '<svg viewBox="0 0 24 24"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>'
    };
    return icons[type] || icons.tv;
  }

  function showToast(msg) {
    var el = document.getElementById('toast');
    if (!el) return;
    el.textContent = msg;
    el.classList.add('show');
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(function () {
      el.classList.remove('show');
    }, 2400);
  }

  function getAccentPreset(id) {
    for (var i = 0; i < cfg.ACCENT_PRESETS.length; i++) {
      if (cfg.ACCENT_PRESETS[i].id === id) return cfg.ACCENT_PRESETS[i];
    }
    return cfg.ACCENT_PRESETS[0];
  }

  function loadState() {
    try {
      var raw = localStorage.getItem(cfg.STORAGE_KEY);
      if (raw) {
        var p = JSON.parse(raw);
        if (typeof p.tvName === 'string' && p.tvName) state.tvName = p.tvName;
        if (typeof p.tvSubtitle === 'string') state.tvSubtitle = p.tvSubtitle;
        if (typeof p.accentId === 'string') state.accentId = p.accentId;
        if (p.bgCategory && cfg.WALLPAPERS[p.bgCategory]) state.bgCategory = p.bgCategory;
        if (typeof p.bgIndex === 'number') state.bgIndex = p.bgIndex;
        if (typeof p.customBgUrl === 'string') state.customBgUrl = p.customBgUrl;
        if (typeof p.bgIntervalMin === 'number') state.bgIntervalMin = p.bgIntervalMin;
        if (Array.isArray(p.shortcutIds)) state.shortcutIds = p.shortcutIds;
      }
    } catch (e) {}
  }

  function saveState() {
    try {
      localStorage.setItem(
        cfg.STORAGE_KEY,
        JSON.stringify({
          tvName: state.tvName,
          tvSubtitle: state.tvSubtitle,
          accentId: state.accentId,
          bgCategory: state.bgCategory,
          bgIndex: state.bgIndex,
          customBgUrl: state.customBgUrl,
          bgIntervalMin: state.bgIntervalMin,
          shortcutIds: state.shortcutIds
        })
      );
    } catch (e) {}
  }

  function applyTheme() {
    var preset = getAccentPreset(state.accentId);
    document.documentElement.style.setProperty('--accent', preset.color);
    document.documentElement.style.setProperty('--accent-glow', preset.glow);

    document.getElementById('tv-name').textContent = state.tvName || cfg.DEFAULT_SETTINGS.tvName;
    document.getElementById('tv-subtitle').textContent = state.tvSubtitle || '';

    var catBtns = document.querySelectorAll('[data-bg-cat]');
    for (var j = 0; j < catBtns.length; j++) {
      catBtns[j].classList.toggle('active', catBtns[j].getAttribute('data-bg-cat') === state.bgCategory);
    }

    var intBtns = document.querySelectorAll('[data-bg-interval]');
    for (var k = 0; k < intBtns.length; k++) {
      intBtns[k].classList.toggle('active', parseInt(intBtns[k].getAttribute('data-bg-interval'), 10) === state.bgIntervalMin);
    }

    var swatches = document.querySelectorAll('[data-accent-id]');
    for (var m = 0; m < swatches.length; m++) {
      swatches[m].classList.toggle('active', swatches[m].getAttribute('data-accent-id') === state.accentId);
    }
  }

  function renderSwatches() {
    var wrap = document.getElementById('accent-swatches');
    wrap.innerHTML = '';
    for (var i = 0; i < cfg.ACCENT_PRESETS.length; i++) {
      (function (preset) {
        var btn = document.createElement('button');
        btn.className = 'swatch-btn';
        btn.setAttribute('data-focusable', 'true');
        btn.setAttribute('data-accent-id', preset.id);
        btn.innerHTML = '<span class="swatch-dot" style="background:' + preset.color + '"></span>' + preset.name;
        btn.addEventListener('click', function () {
          state.accentId = preset.id;
          saveState();
          applyTheme();
          showToast('Cor alterada: ' + preset.name);
        });
        wrap.appendChild(btn);
      })(cfg.ACCENT_PRESETS[i]);
    }
  }

  function setupBgRotation() {
    if (bgRotateTimer) {
      clearInterval(bgRotateTimer);
      bgRotateTimer = null;
    }
    if (state.bgIntervalMin > 0) {
      bgRotateTimer = setInterval(nextWallpaper, state.bgIntervalMin * 60000);
    }
  }

  function applyWallpaper() {
    var url = state.customBgUrl;
    var caption = 'Fundo: Personalizado';

    if (!url) {
      var list = cfg.WALLPAPERS[state.bgCategory] || cfg.WALLPAPERS.nature;
      var idx = state.bgIndex % list.length;
      url = list[idx].url;
      caption = 'Fundo: ' + list[idx].title;
    }

    document.getElementById('bg-caption').textContent = caption;

    var imgA = document.getElementById('bg-layer-a');
    var imgB = document.getElementById('bg-layer-b');
    var nextLayer = activeBgLayer === 'a' ? imgB : imgA;
    var prevLayer = activeBgLayer === 'a' ? imgA : imgB;

    var loader = new Image();
    loader.onload = function () {
      nextLayer.src = url;
      nextLayer.classList.add('active');
      prevLayer.classList.remove('active');
      activeBgLayer = activeBgLayer === 'a' ? 'b' : 'a';
    };
    loader.onerror = function () {
      prevLayer.classList.remove('active');
      nextLayer.classList.remove('active');
    };
    loader.src = url;
  }

  function nextWallpaper() {
    state.customBgUrl = '';
    var list = cfg.WALLPAPERS[state.bgCategory] || cfg.WALLPAPERS.nature;
    state.bgIndex = (state.bgIndex + 1) % list.length;
    saveState();
    applyWallpaper();
    showToast('Fundo alterado: ' + list[state.bgIndex].title);
  }

  var MAX_SHORTCUTS = 6;

  function findInstalled(id) {
    for (var i = 0; i < state.installedApps.length; i++) {
      if (state.installedApps[i].id === id) return state.installedApps[i];
    }
    return null;
  }

  function getSuggestedIds() {
    var ids = [];
    for (var i = 0; i < cfg.DEFAULT_SHORTCUTS.length; i++) {
      var sc = cfg.DEFAULT_SHORTCUTS[i];
      var candidates = [sc.appId].concat(sc.fallbackAppIds || []);
      for (var j = 0; j < candidates.length; j++) {
        if (findInstalled(candidates[j]) && ids.indexOf(candidates[j]) === -1) {
          ids.push(candidates[j]);
          break;
        }
      }
    }
    return ids.slice(0, MAX_SHORTCUTS);
  }

  function getShortcutApps() {
    var ids = state.shortcutIds === null ? getSuggestedIds() : state.shortcutIds;
    var out = [];
    for (var i = 0; i < ids.length && out.length < MAX_SHORTCUTS; i++) {
      var app = findInstalled(ids[i]);
      if (app) out.push(app);
    }
    return out;
  }

  function glowColor(app) {
    var c = app.iconColor || '';
    if (/^#[0-9a-fA-F]{6}$/.test(c) && c.toLowerCase() !== '#ffffff' && c.toLowerCase() !== '#000000') return c;
    return getAccentPreset(state.accentId).color;
  }

  function buildIconBox(app, extraClass) {
    var box = document.createElement('div');
    box.className = 'app-icon-box' + (extraClass ? ' ' + extraClass : '');

    var initial = document.createElement('span');
    initial.textContent = (app.title || '?').charAt(0).toUpperCase();

    var img = document.createElement('img');
    img.alt = '';
    img.style.display = 'none';

    var cacheKey = app.id + '|' + (app.rawIconPath || '');
    var cachedUrl = iconCache[cacheKey];

    function showImg(url) {
      img.src = url;
      img.style.display = 'block';
      initial.style.display = 'none';
      box.style.background = app.bgColor || 'rgba(255,255,255,0.08)';
    }

    box.style.background = app.iconColor || '#1e293b';
    if (cachedUrl) {
      showImg(cachedUrl);
    } else if (app.rawIconPath && luna.isWebOS && !luna.isSimulator) {
      iconQueue.push({ cacheKey: cacheKey, rawPath: app.rawIconPath, onLoaded: showImg });
    } else if (app.icon) {
      img.onload = function () {
        img.style.display = 'block';
        initial.style.display = 'none';
        box.style.background = app.bgColor || 'rgba(255,255,255,0.08)';
      };
      img.src = app.icon;
    }

    box.appendChild(img);
    box.appendChild(initial);
    return box;
  }

  function renderShortcuts() {
    var container = document.getElementById('shortcuts-row');
    container.innerHTML = '';

    var apps = getShortcutApps();
    for (var i = 0; i < apps.length; i++) {
      (function (app) {
        var btn = document.createElement('button');
        btn.className = 'shortcut-card';
        btn.setAttribute('data-focusable', 'true');

        var glow = document.createElement('div');
        glow.className = 'shortcut-glow';
        glow.style.background = 'radial-gradient(circle,' + glowColor(app) + ' 0%,transparent 70%)';
        btn.appendChild(glow);
        btn.appendChild(buildIconBox(app, 'shortcut-icon-box'));

        var title = document.createElement('div');
        title.className = 'shortcut-title';
        title.textContent = app.title;
        btn.appendChild(title);

        btn.addEventListener('click', function () {
          showToast('Abrindo ' + app.title + '...');
          luna.launchApp(app.id);
        });
        container.appendChild(btn);
      })(apps[i]);
    }

    if (apps.length < MAX_SHORTCUTS) {
      var add = document.createElement('button');
      add.className = 'shortcut-card shortcut-add';
      add.setAttribute('data-focusable', 'true');
      add.innerHTML = '<span class="plus">+</span><span>Adicionar app</span>';
      add.addEventListener('click', openPicker);
      container.appendChild(add);
    }
    processIconQueue();
  }

  function renderAppsGrid(err) {
    var container = document.getElementById('apps-grid');
    var countEl = document.getElementById('apps-count');
    container.innerHTML = '';

    var apps = state.installedApps;
    countEl.textContent = apps.length + (apps.length === 1 ? ' app' : ' apps');

    if (apps.length === 0) {
      var empty = document.createElement('div');
      empty.className = 'apps-empty';
      empty.textContent = err
        ? 'Não foi possível listar os apps instalados via Luna Service neste modo de permissão.'
        : 'Nenhum app instalado encontrado.';
      container.appendChild(empty);
      return;
    }

    for (var i = 0; i < apps.length; i++) {
      (function (app) {
        var btn = document.createElement('button');
        btn.className = 'app-card';
        btn.setAttribute('data-focusable', 'true');
        btn.appendChild(buildIconBox(app));

        var titleEl = document.createElement('div');
        titleEl.className = 'app-title';
        titleEl.textContent = app.title;
        btn.appendChild(titleEl);

        btn.addEventListener('click', function () {
          showToast('Abrindo ' + app.title + '...');
          luna.launchApp(app.id);
        });
        container.appendChild(btn);
      })(apps[i]);
    }
    processIconQueue();
  }

  /* ---------- Shortcut picker ---------- */
  function currentShortcutIds() {
    if (state.shortcutIds !== null) return state.shortcutIds.slice();
    return getSuggestedIds();
  }

  function renderPicker() {
    var grid = document.getElementById('picker-grid');
    grid.innerHTML = '';
    var selected = currentShortcutIds();
    document.getElementById('picker-count').textContent = selected.length;

    for (var i = 0; i < state.installedApps.length; i++) {
      (function (app) {
        var btn = document.createElement('button');
        btn.className = 'app-card' + (selected.indexOf(app.id) !== -1 ? ' selected' : '');
        btn.setAttribute('data-focusable', 'true');
        btn.appendChild(buildIconBox(app));
        var t = document.createElement('div');
        t.className = 'app-title';
        t.textContent = app.title;
        btn.appendChild(t);
        if (selected.indexOf(app.id) !== -1) {
          var badge = document.createElement('span');
          badge.className = 'pick-badge';
          badge.textContent = '\u2713';
          btn.appendChild(badge);
        }
        btn.addEventListener('click', function () {
          var ids = currentShortcutIds();
          var idx = ids.indexOf(app.id);
          if (idx !== -1) {
            ids.splice(idx, 1);
          } else {
            if (ids.length >= MAX_SHORTCUTS) {
              showToast('Máximo de ' + MAX_SHORTCUTS + ' atalhos');
              return;
            }
            ids.push(app.id);
          }
          state.shortcutIds = ids;
          saveState();
          renderShortcuts();
          var keepId = app.id;
          renderPicker();
          var again = document.querySelectorAll('#picker-grid .app-card');
          for (var k = 0; k < again.length; k++) {
            if (again[k].getAttribute('data-app-id') === keepId) {
              nav.focusElement(again[k], true);
              break;
            }
          }
        });
        btn.setAttribute('data-app-id', app.id);
        grid.appendChild(btn);
      })(state.installedApps[i]);
    }
    processIconQueue();
  }

  function openPicker() {
    closeModal();
    var m = document.getElementById('picker-modal');
    m.classList.add('open');
    m.setAttribute('aria-hidden', 'false');
    renderPicker();
    nav.focusElement(document.getElementById('btn-close-picker'), true);
  }

  function closePicker() {
    var m = document.getElementById('picker-modal');
    if (!m.classList.contains('open')) return;
    m.classList.remove('open');
    m.setAttribute('aria-hidden', 'true');
    focusFirstShortcut();
  }

  /* ---------- Running apps manager ---------- */
  var HIDDEN_RUNNING = ['com.usexavier.launcher', 'com.webos.app.home', 'com.webos.app.fullhome', 'com.webos.app.googleassistant', 'com.webos.app.volume', 'com.webos.app.notificationcenter'];

  function isUserRunning(item) {
    if (!item || !item.id) return false;
    if (HIDDEN_RUNNING.indexOf(item.id) !== -1) return false;
    if (item.defaultWindowType === 'home' || item.defaultWindowType === 'overlay') return false;
    return true;
  }

  function renderRunning() {
    var list = document.getElementById('running-list');
    list.innerHTML = '<div class="apps-empty">Carregando...</div>';
    luna.listRunning(function (err, running) {
      var items = [];
      for (var i = 0; i < (running || []).length; i++) {
        if (isUserRunning(running[i])) items.push(running[i]);
      }
      list.innerHTML = '';
      document.getElementById('btn-close-all-running').style.display = items.length ? '' : 'none';

      if (items.length === 0) {
        list.innerHTML = '<div class="apps-empty">Nenhum app aberto no momento.</div>';
        nav.focusElement(document.getElementById('btn-close-running'), true);
        return;
      }

      for (var j = 0; j < items.length; j++) {
        (function (item) {
          var known = findInstalled(item.id) || { id: item.id, title: item.title || item.id };
          var row = document.createElement('div');
          row.className = 'running-row';
          row.appendChild(buildIconBox(known));

          var t = document.createElement('div');
          t.className = 'running-title';
          t.textContent = known.title;
          row.appendChild(t);

          var openBtn = document.createElement('button');
          openBtn.className = 'opt-btn';
          openBtn.setAttribute('data-focusable', 'true');
          openBtn.textContent = 'Abrir';
          openBtn.addEventListener('click', function () {
            closeRunning();
            luna.launchApp(item.id);
          });

          var closeBtn = document.createElement('button');
          closeBtn.className = 'opt-btn danger';
          closeBtn.setAttribute('data-focusable', 'true');
          closeBtn.textContent = 'Fechar';
          closeBtn.addEventListener('click', function () {
            luna.closeApp(item.id, function () {
              showToast(known.title + ' fechado');
              setTimeout(renderRunning, 500);
            });
          });

          row.appendChild(openBtn);
          row.appendChild(closeBtn);
          list.appendChild(row);
        })(items[j]);
      }
      processIconQueue();
      var firstBtn = list.querySelector('[data-focusable="true"]');
      if (firstBtn) nav.focusElement(firstBtn, true);
    });
  }

  function openRunning() {
    var m = document.getElementById('running-modal');
    m.classList.add('open');
    m.setAttribute('aria-hidden', 'false');
    nav.focusElement(document.getElementById('btn-close-running'), true);
    renderRunning();
  }

  function closeRunning() {
    var m = document.getElementById('running-modal');
    if (!m.classList.contains('open')) return;
    m.classList.remove('open');
    m.setAttribute('aria-hidden', 'true');
    focusFirstShortcut();
  }

  function focusFirstShortcut() {
    var first = document.querySelector('.shortcut-card');
    if (first) nav.focusElement(first, true);
  }

  function updateClock() {
    var now = new Date();
    var h = now.getHours();
    var m = now.getMinutes();
    var hh = (h < 10 ? '0' : '') + h;
    var mm = (m < 10 ? '0' : '') + m;
    document.getElementById('clock-time').textContent = hh + ':' + mm;

    try {
      var dateStr = now.toLocaleDateString('pt-BR', {
        weekday: 'short',
        day: 'numeric',
        month: 'long'
      });
      document.getElementById('clock-date').textContent = dateStr;
    } catch (e) {}
  }

  function updateAudioUI() {
    var muteBtn = document.getElementById('btn-mute');
    var volLabel = document.getElementById('vol-label');
    if (state.muted) {
      muteBtn.classList.add('is-muted');
      volLabel.textContent = 'Mudo';
    } else {
      muteBtn.classList.remove('is-muted');
      volLabel.textContent = state.volume + '%';
    }
  }

  function updateBrightnessUI() {
    document.getElementById('brightness-label').textContent = state.backlight + '%';
  }

  function refreshSystemStatus() {
    luna.getAudioStatus(function (err, res) {
      if (!err && res) {
        state.volume = res.volume;
        state.muted = res.muted;
        updateAudioUI();
      }
    });

    luna.getBacklight(function (err, val) {
      if (!err && typeof val === 'number') {
        state.backlight = val;
        updateBrightnessUI();
      }
    });

    luna.getNetworkStatus(function (err, net) {
      var dot = document.querySelector('#net-pill .net-dot');
      var label = document.getElementById('net-label');
      if (net && net.connected) {
        dot.classList.remove('offline');
        label.textContent = net.type === 'wired' ? 'Cabo Conectado' : (net.ssid || 'Wi-Fi Conectado');
      } else {
        dot.classList.add('offline');
        label.textContent = 'Offline';
      }
    });
  }

  function loadApps() {
    luna.listApps(function (err, apps) {
      state.installedApps = apps || [];
      renderShortcuts();
      renderAppsGrid(err);
      if (!nav.getCurrent()) {
        var firstShortcut = document.querySelector('.shortcut-card');
        if (firstShortcut) nav.focusElement(firstShortcut, true);
      }
    });
  }

  function openModal() {
    var modal = document.getElementById('settings-modal');
    modal.classList.add('open');
    modal.setAttribute('aria-hidden', 'false');
    document.getElementById('tv-name-input').value = state.tvName || '';
    document.getElementById('tv-sub-input').value = state.tvSubtitle || '';
    document.getElementById('custom-bg-input').value = state.customBgUrl || '';
    applyTheme();
    var closeBtn = document.getElementById('btn-close-modal');
    nav.focusElement(closeBtn, true);
  }

  function closeModal() {
    var modal = document.getElementById('settings-modal');
    if (!modal.classList.contains('open')) return;
    modal.classList.remove('open');
    modal.setAttribute('aria-hidden', 'true');
    var firstShortcut = document.querySelector('.shortcut-card');
    if (firstShortcut) nav.focusElement(firstShortcut, true);
  }

  function bindEvents() {
    document.getElementById('btn-brand').addEventListener('click', openModal);
    document.getElementById('btn-next-bg').addEventListener('click', nextWallpaper);
    document.getElementById('btn-settings').addEventListener('click', openModal);
    document.getElementById('btn-close-modal').addEventListener('click', closeModal);
    document.getElementById('btn-close-picker').addEventListener('click', closePicker);
    document.getElementById('btn-close-running').addEventListener('click', closeRunning);
    document.getElementById('btn-edit-shortcuts').addEventListener('click', openPicker);
    document.getElementById('btn-auto-shortcuts').addEventListener('click', function () {
      state.shortcutIds = null;
      saveState();
      renderShortcuts();
      showToast('Acesso rápido automático');
    });
    document.getElementById('btn-close-all-running').addEventListener('click', function () {
      luna.listRunning(function (err, running) {
        var n = 0;
        for (var i = 0; i < (running || []).length; i++) {
          if (isUserRunning(running[i])) {
            n++;
            luna.closeApp(running[i].id);
          }
        }
        showToast(n + ' app(s) fechado(s)');
        setTimeout(renderRunning, 700);
      });
    });

    document.getElementById('btn-save-identity').addEventListener('click', function () {
      var name = document.getElementById('tv-name-input').value.trim();
      var sub = document.getElementById('tv-sub-input').value.trim();
      if (name) state.tvName = name;
      state.tvSubtitle = sub;
      saveState();
      applyTheme();
      showToast('Identificação salva');
    });

    document.getElementById('btn-vol-up').addEventListener('click', function () {
      luna.volumeUp(function () {
        state.volume = Math.min(100, state.volume + 5);
        state.muted = false;
        updateAudioUI();
        showToast('Volume: ' + state.volume + '%');
      });
    });

    document.getElementById('btn-vol-down').addEventListener('click', function () {
      luna.volumeDown(function () {
        state.volume = Math.max(0, state.volume - 5);
        updateAudioUI();
        showToast('Volume: ' + state.volume + '%');
      });
    });

    document.getElementById('btn-mute').addEventListener('click', function () {
      var nextMute = !state.muted;
      luna.setMuted(nextMute, function () {
        state.muted = nextMute;
        updateAudioUI();
        showToast(nextMute ? 'Áudio silenciado' : 'Áudio restaurado');
      });
    });

    document.getElementById('btn-brightness').addEventListener('click', function () {
      var steps = [100, 80, 50, 25];
      var idx = steps.indexOf(state.backlight);
      var nextVal = steps[(idx + 1) % steps.length];
      luna.setBacklight(nextVal, function () {
        state.backlight = nextVal;
        updateBrightnessUI();
        showToast('Brilho da tela: ' + nextVal + '%');
      });
    });

    document.getElementById('btn-screen-off').addEventListener('click', function () {
      showToast('Desligando painel...');
      luna.turnOffScreen();
    });

    var catBtns = document.querySelectorAll('[data-bg-cat]');
    for (var j = 0; j < catBtns.length; j++) {
      catBtns[j].addEventListener('click', function () {
        state.bgCategory = this.getAttribute('data-bg-cat');
        state.bgIndex = 0;
        state.customBgUrl = '';
        saveState();
        applyTheme();
        applyWallpaper();
      });
    }

    var intBtns = document.querySelectorAll('[data-bg-interval]');
    for (var k = 0; k < intBtns.length; k++) {
      intBtns[k].addEventListener('click', function () {
        state.bgIntervalMin = parseInt(this.getAttribute('data-bg-interval'), 10);
        saveState();
        applyTheme();
        setupBgRotation();
        showToast(state.bgIntervalMin === 0 ? 'Troca automática desligada' : 'Troca a cada ' + state.bgIntervalMin + ' min');
      });
    }

    document.getElementById('btn-apply-custom-bg').addEventListener('click', function () {
      var url = document.getElementById('custom-bg-input').value.trim();
      if (!url) return;
      state.customBgUrl = url;
      saveState();
      applyWallpaper();
      showToast('Fundo personalizado aplicado');
    });

    document.getElementById('btn-clear-custom-bg').addEventListener('click', function () {
      state.customBgUrl = '';
      document.getElementById('custom-bg-input').value = '';
      saveState();
      applyWallpaper();
      showToast('Fundo padrão restaurado');
    });

    document.getElementById('btn-webos-settings').addEventListener('click', function () {
      closeModal();
      luna.launchApp('com.palm.app.settings');
    });

    document.getElementById('btn-refresh-apps').addEventListener('click', function () {
      loadApps();
      showToast('Lista de apps atualizada');
    });

    document.getElementById('btn-reset-prefs').addEventListener('click', function () {
      try { localStorage.removeItem(cfg.STORAGE_KEY); } catch (e) {}
      state.tvName = cfg.DEFAULT_SETTINGS.tvName;
      state.tvSubtitle = cfg.DEFAULT_SETTINGS.tvSubtitle;
      state.accentId = cfg.DEFAULT_SETTINGS.accentId;
      state.bgCategory = cfg.DEFAULT_SETTINGS.bgCategory;
      state.bgIndex = 0;
      state.customBgUrl = '';
      state.bgIntervalMin = cfg.DEFAULT_SETTINGS.bgIntervalMin;
      state.shortcutIds = null;
      renderShortcuts();
      document.getElementById('tv-name-input').value = state.tvName;
      document.getElementById('tv-sub-input').value = state.tvSubtitle;
      document.getElementById('custom-bg-input').value = '';
      applyTheme();
      applyWallpaper();
      setupBgRotation();
      showToast('Padrões restaurados');
    });

    nav.init({
      onBack: function () {
        if (document.getElementById('picker-modal').classList.contains('open')) { closePicker(); return; }
        if (document.getElementById('running-modal').classList.contains('open')) { closeRunning(); return; }
        if (document.getElementById('settings-modal').classList.contains('open')) { closeModal(); return; }
        openRunning();
      },
      onRed: function () { document.getElementById('btn-mute').click(); },
      onGreen: nextWallpaper,
      onYellow: function () {
        loadApps();
        showToast('Lista de apps atualizada');
      },
      onBlue: openModal
    });
  }

  var DESIGN_WIDTH = 1920;

  function fitScreen() {
    var w = global.innerWidth || DESIGN_WIDTH;
    var scale = w / DESIGN_WIDTH;
    var root = document.documentElement;
    if (Math.abs(scale - 1) < 0.02) {
      root.style.zoom = '';
    } else {
      root.style.zoom = String(scale);
    }
  }

  function init() {
    fitScreen();
    global.addEventListener('resize', fitScreen);
    loadState();
    renderSwatches();
    applyTheme();
    applyWallpaper();
    renderShortcuts();
    updateClock();
    updateAudioUI();
    updateBrightnessUI();
    bindEvents();
    refreshSystemStatus();
    loadApps();
    setupBgRotation();

    setInterval(updateClock, 15000);
  }

  document.addEventListener('DOMContentLoaded', init);
})(window);
