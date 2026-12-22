(function (global) {
  'use strict';

  var isWebOS = typeof global.PalmServiceBridge !== 'undefined';
  var href = (global.location && global.location.href) || '';
  var onDevicePath = href.indexOf('/media/developer') !== -1 || href.indexOf('/media/cryptofs') !== -1 || href.indexOf('/usr/palm') !== -1;
  var isSimulator = (global.navigator && global.navigator.userAgent || '').indexOf('webos-simulator') !== -1 ||
    (href.indexOf('file:') === 0 && !onDevicePath);

  var MOCK_APPS = [
    { id: 'youtube.leanback.v4', title: 'YouTube AdFree', iconColor: '#ef4444', bgColor: '#2a1215' },
    { id: 'com.ottplayer.app', title: 'IPTV Player', iconColor: '#06b6d4', bgColor: '#0f252e' },
    { id: 'org.xbmc.kodi', title: 'Kodi', iconColor: '#0284c7', bgColor: '#0d2233' },
    { id: 'com.limelight.webos', title: 'Moonlight', iconColor: '#8b5cf6', bgColor: '#1e1633' },
    { id: 'org.webosbrew.hbchannel', title: 'Homebrew Channel', iconColor: '#ec4899', bgColor: '#2d1223' },
    { id: 'com.webos.app.hdmi1', title: 'HDMI 1', iconColor: '#10b981', bgColor: '#0d261f' },
    { id: 'com.webos.app.livetv', title: 'TV ao Vivo', iconColor: '#f59e0b', bgColor: '#291f0c' },
    { id: 'com.palm.app.settings', title: 'Configurações', iconColor: '#94a3b8', bgColor: '#1e2430' }
  ];

  var mockAudio = { volume: 28, muted: false, backlight: 80 };

  function callLunaRaw(uri, params, onSuccess, onError) {
    if (!isWebOS) {
      if (onError) onError({ errorText: 'Not running on webOS' });
      return;
    }

    try {
      var bridge = new global.PalmServiceBridge();
      bridge.onservicecallback = function (raw) {
        try {
          var res = JSON.parse(raw);
          if (res.returnValue === false) {
            if (onError) onError(res);
          } else {
            if (onSuccess) onSuccess(res);
          }
        } catch (err) {
          if (onError) onError(err);
        }
      };
      bridge.call(uri, JSON.stringify(params || {}));
    } catch (e) {
      if (onError) onError(e);
    }
  }

  function callLuna(uri, params, onSuccess, onError) {
    callLunaRaw(
      uri,
      params,
      onSuccess,
      function (err) {
        if (!isWebOS || isSimulator) {
          if (onError) onError(err);
          return;
        }
        // Fallback via Homebrew Channel root exec service for ACG-restricted Luna APIs
        var payload = JSON.stringify(params || {}).replace(/'/g, "'\\''");
        var cmd = 'luna-send -n 1 ' + uri + " '" + payload + "'";
        callLunaRaw(
          'luna://org.webosbrew.hbchannel.service/exec',
          { command: cmd },
          function (execRes) {
            if (execRes && execRes.stdoutString) {
              try {
                var parsed = JSON.parse(execRes.stdoutString);
                if (parsed.returnValue === false) {
                  if (onError) onError(parsed);
                } else {
                  if (onSuccess) onSuccess(parsed);
                }
                return;
              } catch (parseErr) {}
            }
            if (onError) onError(err);
          },
          function () {
            if (onError) onError(err);
          }
        );
      }
    );
  }

  function resolveIconUrl(item) {
    var raw = item.largeIcon || item.icon || item.mediumLargeIcon || item.miniicon || '';
    if (!raw) return '';
    if (raw.indexOf('file://') === 0 || raw.indexOf('http://') === 0 || raw.indexOf('https://') === 0 || raw.indexOf('data:') === 0) {
      return raw;
    }
    if (raw.charAt(0) === '/') {
      return 'file://' + raw;
    }
    if (item.folderPath) {
      var base = item.folderPath;
      if (base.charAt(base.length - 1) !== '/') base += '/';
      if (base.charAt(0) === '/') base = 'file://' + base;
      return base + raw;
    }
    return raw;
  }

  function normalizeAppList(rawList) {
    var apps = [];
    var seen = {};
    for (var i = 0; i < rawList.length; i++) {
      var p = rawList[i];
      if (!p || !p.id) continue;
      if (p.id === 'com.usexavier.launcher') continue;
      if (p.visible === false) continue;
      if (seen[p.id]) continue;
      seen[p.id] = true;

      apps.push({
        id: p.id,
        title: p.title || p.menuName || p.id,
        icon: resolveIconUrl(p),
        rawIconPath: p.largeIcon || p.icon || p.mediumLargeIcon || p.miniicon || '',
        iconColor: p.iconColor || '#1e293b',
        bgColor: p.bgColor || 'rgba(255, 255, 255, 0.08)'
      });
    }
    return apps;
  }

  function listApps(callback) {
    if (!isWebOS) {
      callback(null, MOCK_APPS.slice());
      return;
    }

    callLuna(
      'luna://com.webos.applicationManager/listLaunchPoints',
      {},
      function (res) {
        var points = res.launchPoints || [];
        var apps = normalizeAppList(points);
        if (apps.length > 0 || !isSimulator) {
          callback(null, apps);
        } else {
          callback(null, MOCK_APPS.slice());
        }
      },
      function () {
        callLuna(
          'luna://com.webos.applicationManager/listApps',
          {},
          function (res2) {
            var list = res2.apps || [];
            var apps2 = normalizeAppList(list);
            if (apps2.length > 0 || !isSimulator) {
              callback(null, apps2);
            } else {
              callback(null, MOCK_APPS.slice());
            }
          },
          function (err2) {
            if (isSimulator) {
              callback(null, MOCK_APPS.slice());
            } else {
              callback(err2, []);
            }
          }
        );
      }
    );
  }

  function launchApp(appId, callback) {
    if (!isWebOS) {
      if (callback) callback(null, { launched: appId, mock: true });
      return;
    }

    callLuna(
      'luna://com.webos.applicationManager/launch',
      { id: appId },
      function (res) {
        if (callback) callback(null, res);
      },
      function (err) {
        if (callback) callback(err);
      }
    );
  }

  function getAudioStatus(callback) {
    if (!isWebOS) {
      callback(null, { volume: mockAudio.volume, muted: mockAudio.muted });
      return;
    }

    callLuna(
      'luna://com.webos.audio/getStatus',
      {},
      function (res) {
        var vol = typeof res.volume === 'number' ? res.volume : 0;
        var muted = Boolean(res.mute || res.muted);
        callback(null, { volume: vol, muted: muted });
      },
      function (err) {
        callback(err, { volume: 0, muted: false });
      }
    );
  }

  function volumeUp(callback) {
    if (!isWebOS) {
      mockAudio.volume = Math.min(100, mockAudio.volume + 5);
      mockAudio.muted = false;
      if (callback) callback(null, mockAudio);
      return;
    }
    callLuna('luna://com.webos.audio/volumeUp', {}, function (res) {
      if (callback) callback(null, res);
    }, callback);
  }

  function volumeDown(callback) {
    if (!isWebOS) {
      mockAudio.volume = Math.max(0, mockAudio.volume - 5);
      if (callback) callback(null, mockAudio);
      return;
    }
    callLuna('luna://com.webos.audio/volumeDown', {}, function (res) {
      if (callback) callback(null, res);
    }, callback);
  }

  function setMuted(muted, callback) {
    if (!isWebOS) {
      mockAudio.muted = Boolean(muted);
      if (callback) callback(null, mockAudio);
      return;
    }
    callLuna('luna://com.webos.audio/setMuted', { muted: Boolean(muted) }, function (res) {
      if (callback) callback(null, res);
    }, callback);
  }

  function getBacklight(callback) {
    if (!isWebOS) {
      callback(null, mockAudio.backlight);
      return;
    }
    callLuna(
      'luna://com.webos.settingsservice/getSystemSettings',
      { category: 'picture', keys: ['backlight'] },
      function (res) {
        var val = res.settings && res.settings.backlight ? parseInt(res.settings.backlight, 10) : 80;
        callback(null, isNaN(val) ? 80 : val);
      },
      function () {
        callback(null, 80);
      }
    );
  }

  function setBacklight(value, callback) {
    var clamped = Math.max(10, Math.min(100, value));
    if (!isWebOS) {
      mockAudio.backlight = clamped;
      if (callback) callback(null, clamped);
      return;
    }
    callLuna(
      'luna://com.webos.settingsservice/setSystemSettings',
      { category: 'picture', settings: { backlight: String(clamped) } },
      function () {
        if (callback) callback(null, clamped);
      },
      function (err) {
        if (callback) callback(err);
      }
    );
  }

  function turnOffScreen(callback) {
    if (!isWebOS) {
      if (callback) callback(null, { mock: true });
      return;
    }
    callLuna(
      'luna://com.webos.service.tvpower/power/turnOffScreen',
      { standbyMode: 'active' },
      function (res) {
        if (callback) callback(null, res);
      },
      function (err) {
        if (callback) callback(err);
      }
    );
  }

  function getNetworkStatus(callback) {
    if (!isWebOS) {
      callback(null, { connected: true, type: 'wifi', ssid: 'Rede Local' });
      return;
    }
    callLuna(
      'luna://com.webos.service.connectionmanager/getStatus',
      {},
      function (res) {
        var wifi = res.wifi && res.wifi.state === 'connected';
        var wired = res.wired && res.wired.state === 'connected';
        callback(null, {
          connected: Boolean(res.isInternetConnectionAvailable || wifi || wired),
          type: wired ? 'wired' : wifi ? 'wifi' : 'offline',
          ssid: (res.wifi && res.wifi.ssid) || ''
        });
      },
      function () {
        callback(null, {
          connected: global.navigator ? global.navigator.onLine !== false : true,
          type: 'wifi',
          ssid: 'Rede Local'
        });
      }
    );
  }


  function readIconDataUrl(rawPath, callback) {
    if (!isWebOS || isSimulator || !rawPath) {
      if (callback) callback(null, "");
      return;
    }
    var cleanPath = rawPath.indexOf("file://") === 0 ? rawPath.slice(7) : rawPath;
    if (cleanPath.charAt(0) !== "/" || cleanPath.indexOf("'") !== -1) {
      if (callback) callback(null, "");
      return;
    }
    var ext = cleanPath.toLowerCase().slice(-4);
    var mime = ext === ".jpg" || ext === "jpeg" ? "image/jpeg" : ext === ".svg" ? "image/svg+xml" : "image/png";
    callLunaRaw(
      "luna://org.webosbrew.hbchannel.service/exec",
      { command: "base64 '" + cleanPath + "' | tr -d '\n'" },
      function (res) {
        var b64 = (res && res.stdoutString) ? res.stdoutString.trim() : "";
        if (b64) {
          callback(null, "data:" + mime + ";base64," + b64);
        } else {
          callback(new Error("Empty icon"), "");
        }
      },
      function (err) {
        if (callback) callback(err, "");
      }
    );
  }


  var MOCK_RUNNING = [
    { id: 'netflix', title: 'Netflix' },
    { id: 'youtube.leanback.v4', title: 'YouTube' }
  ];

  function listRunning(callback) {
    if (!isWebOS || isSimulator) {
      callback(null, MOCK_RUNNING.slice());
      return;
    }
    callLuna(
      'luna://com.webos.applicationManager/running',
      {},
      function (res) {
        callback(null, res.running || []);
      },
      function (err) {
        callback(err, []);
      }
    );
  }

  function closeApp(appId, callback) {
    if (!isWebOS || isSimulator) {
      if (callback) callback(null, { mock: true });
      return;
    }
    callLuna(
      'luna://com.webos.applicationManager/closeByAppId',
      { id: appId },
      function (res) {
        if (callback) callback(null, res);
      },
      function (err) {
        if (callback) callback(err);
      }
    );
  }

  global.LunaBridge = {
    isWebOS: isWebOS,
    isSimulator: isSimulator,
    listApps: listApps,
    listRunning: listRunning,
    closeApp: closeApp,
    readIconDataUrl: readIconDataUrl,
    launchApp: launchApp,
    getAudioStatus: getAudioStatus,
    volumeUp: volumeUp,
    volumeDown: volumeDown,
    setMuted: setMuted,
    getBacklight: getBacklight,
    setBacklight: setBacklight,
    turnOffScreen: turnOffScreen,
    getNetworkStatus: getNetworkStatus
  };
})(window);
