(function (global) {
  'use strict';

  var STORAGE_KEY = 'xavier_launcher_config_v2';

  var ACCENT_PRESETS = [
    { id: 'cyan', name: 'Ciano', color: '#38bdf8', glow: 'rgba(56, 189, 248, 0.42)' },
    { id: 'violet', name: 'Violeta', color: '#a78bfa', glow: 'rgba(167, 139, 250, 0.42)' },
    { id: 'emerald', name: 'Esmeralda', color: '#34d399', glow: 'rgba(52, 211, 153, 0.42)' },
    { id: 'amber', name: 'Âmbar', color: '#fbbf24', glow: 'rgba(251, 191, 36, 0.42)' },
    { id: 'rose', name: 'Rosa', color: '#fb7185', glow: 'rgba(251, 113, 133, 0.42)' },
    { id: 'red', name: 'Rubi', color: '#f87171', glow: 'rgba(248, 113, 113, 0.42)' }
  ];

  var DEFAULT_SETTINGS = {
    tvName: 'Xavier TV',
    tvSubtitle: 'webOS Launcher',
    accentId: 'cyan',
    bgCategory: 'nature',
    bgIndex: 0,
    customBgUrl: '',
    bgIntervalMin: 10,
    hiddenAppIds: []
  };

  var DEFAULT_SHORTCUTS = [
    {
      id: 'youtube-adfree',
      title: 'YouTube AdFree',
      subtitle: 'Sem anúncios',
      appId: 'youtube.leanback.v4',
      fallbackAppIds: ['com.webos.app.youtube'],
      iconType: 'youtube',
      color: '#ef4444'
    },
    {
      id: 'iptv',
      title: 'IPTV',
      subtitle: 'Canais & Filmes',
      appId: 'com.ottplayer.app',
      fallbackAppIds: ['com.siptv.app', 'ssiptv.app', 'com.webos.app.iptv'],
      iconType: 'tv',
      color: '#06b6d4'
    },
    {
      id: 'kodi',
      title: 'Kodi',
      subtitle: 'Media Center',
      appId: 'org.xbmc.kodi',
      fallbackAppIds: [],
      iconType: 'kodi',
      color: '#0284c7'
    },
    {
      id: 'moonlight',
      title: 'Moonlight',
      subtitle: 'PC Game Stream',
      appId: 'com.limelight.webos',
      fallbackAppIds: ['org.webosbrew.moonlight'],
      iconType: 'gamepad',
      color: '#8b5cf6'
    },
    {
      id: 'hdmi1',
      title: 'HDMI 1',
      subtitle: 'Entrada Externa',
      appId: 'com.webos.app.hdmi1',
      fallbackAppIds: ['com.webos.app.externalinput.hdmi1'],
      iconType: 'hdmi',
      color: '#10b981'
    },
    {
      id: 'livetv',
      title: 'TV ao Vivo',
      subtitle: 'Sinal Digital',
      appId: 'com.webos.app.livetv',
      fallbackAppIds: [],
      iconType: 'antenna',
      color: '#f59e0b'
    }
  ];

  var WALLPAPERS = {
    nature: [
      {
        title: 'Montanhas ao Amanhecer',
        url: 'https://images.unsplash.com/photo-1506744038136-46273834b3fb?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Aurora Boreal',
        url: 'https://images.unsplash.com/photo-1531366936337-7c912a4589a7?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Floresta Nebulosa',
        url: 'https://images.unsplash.com/photo-1448375240586-882707db888b?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Costa Oceânica',
        url: 'https://images.unsplash.com/photo-1507525428034-b723cf961d3e?auto=format&fit=crop&w=1920&q=85'
      }
    ],
    space: [
      {
        title: 'Nebulosa Profunda',
        url: 'https://images.unsplash.com/photo-1462331940025-496dfbfc7564?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Via Láctea',
        url: 'https://images.unsplash.com/photo-1419242902214-272b3f66ee7a?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Horizonte Cósmico',
        url: 'https://images.unsplash.com/photo-1451187580459-43490279c0fa?auto=format&fit=crop&w=1920&q=85'
      }
    ],
    architecture: [
      {
        title: 'Tóquio Noturna',
        url: 'https://images.unsplash.com/photo-1540959733332-eab4deabeeaf?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Linhas Modernas',
        url: 'https://images.unsplash.com/photo-1486406146926-c627a92ad1ab?auto=format&fit=crop&w=1920&q=85'
      }
    ],
    minimal: [
      {
        title: 'Ondas Escuras',
        url: 'https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?auto=format&fit=crop&w=1920&q=85'
      },
      {
        title: 'Gradiente Abstrato',
        url: 'https://images.unsplash.com/photo-1557683316-973673baf926?auto=format&fit=crop&w=1920&q=85'
      }
    ]
  };

  global.LauncherConfig = {
    STORAGE_KEY: STORAGE_KEY,
    ACCENT_PRESETS: ACCENT_PRESETS,
    DEFAULT_SETTINGS: DEFAULT_SETTINGS,
    DEFAULT_SHORTCUTS: DEFAULT_SHORTCUTS,
    WALLPAPERS: WALLPAPERS
  };
})(window);
