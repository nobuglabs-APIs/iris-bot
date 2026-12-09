/* Iris-Bot Widget IRIS Mascot v2 (~15KB gzip: ~5KB) */
(function () {
  'use strict';

  var SCRIPT = document.currentScript || (function() {
    var scripts = document.querySelectorAll('script[src*="widget.js"]');
    return scripts[scripts.length - 1] || null;
  })();
  var Q = {};
  var IRIS_SRC_VER = 'v=1';

  // Dedup de erros: o mesmo erro (mensagem + arquivo + linha) é reportado no
  // máximo 1x por janela de 24h por navegador (persistido em localStorage).
  // Sem isso, um bug real do site gera sinais "infinitos" — cada ocorrência
  // do erro vira um sinal novo.
  var _errDedup = {};
  var _ERR_DEDUP_WINDOW_MS = 24 * 60 * 60 * 1000;
  try {
    var _prev = JSON.parse(localStorage.getItem('qb_sent_errors') || '{}');
    if (_prev && typeof _prev === 'object') _errDedup = _prev;
  } catch (e) {}
  function _shouldSendError(msg, file, line) {
    var key = String(msg || '').slice(0, 120) + '|' + String(file || '') + '|' + (line || 0);
    var now = Date.now();
    var rec = _errDedup[key];
    if (rec && (now - rec.ts) < _ERR_DEDUP_WINDOW_MS) return false;
    _errDedup[key] = { ts: now };
    var keys = Object.keys(_errDedup);
    if (keys.length > 50) {
      keys.sort(function (a, b) { return _errDedup[a].ts - _errDedup[b].ts; });
      for (var i = 0; i < keys.length - 50; i++) delete _errDedup[keys[i]];
    }
    try { localStorage.setItem('qb_sent_errors', JSON.stringify(_errDedup)); } catch (e) {}
    return true;
  }
  var _recentErrors = [];    window.addEventListener('error', function (e) {
    var err = {
      message: e.message || 'Unknown error',
      filename: e.filename || 'unknown',
      lineno: e.lineno || 0,
      colno: e.colno || 0,
      ts: Date.now()
    };
    _recentErrors.push(err);
    if (_recentErrors.length > 5) _recentErrors.shift();
    if (!_shouldSendError(e.message, e.filename, e.lineno)) return;
    _collect('error', { message: e.message, filename: e.filename, lineno: e.lineno, colno: e.colno, stack: e.error && e.error.stack });
  });
  window.addEventListener('unhandledrejection', function (e) {
    var err = {
      message: (e.reason && e.reason.message) || String(e.reason) || 'Unhandled promise rejection',
      filename: 'promise_rejection',
      ts: Date.now()
    };
    _recentErrors.push(err);
    if (_recentErrors.length > 5) _recentErrors.shift();
    if (!_shouldSendError(err.message, 'promise_rejection', 0)) return;
    _collect('error', { message: (e.reason && e.reason.message) || 'Promise rejection', filename: 'promise_rejection', stack: e.reason && e.reason.stack });
  });

  // â”€â”€ Mutation Observer (Unresponsive Click detection) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  var _lastMutationTime = Date.now();
  var _observer = new MutationObserver(function (mutations) {
    var outsideWidget = false;
    for (var i = 0; i < mutations.length; i++) {
      var target = mutations[i].target;
      if (target && typeof target.closest === 'function' && !target.closest('#qb-widget')) {
        outsideWidget = true;
        break;
      }
    }
    if (outsideWidget) {
      _lastMutationTime = Date.now();
    }
  });
  // Observa apenas o body, com filtro de atributos â€” evita processar mutaÃ§Ãµes irrelevantes
  // (atributos CSS class/style sÃ£o os mais comuns em UIs React/Vue)
  _observer.observe(document.body || document.documentElement, {
    childList: true,
    subtree: true,
    attributes: true,
    attributeFilter: ['class', 'style', 'disabled', 'hidden', 'aria-hidden'],
  });

  var CFG = {
    apiUrl: '/api/v1',
    apiMode: 'hosted',
    workspaceId: '',
    apiKey: '',
    anonymousId: '',
    maxBatchSize: 20,
    position: 'right',
    theme: 'dark',
    primaryColor: '',
  };

  // Server-controlled chat settings (populated after /verify).
  // model/stream only come from the server - the client cannot override them.
  var CHAT_CFG = { model: '', stream: true };

  // 'quickbit' was the old name for the hosted API mode. Normalize it so the
  // rest of the widget only compares against 'hosted' and 'engine'.
  function _normalizeApiMode() {
    if (CFG.apiMode === 'quickbit') CFG.apiMode = 'hosted';
  }

  //  Parse script attributes at IIFE top level (before any verification) â”€â”€
  if (SCRIPT) {
    var _src = SCRIPT.getAttribute('src');
    if (_src && _src.indexOf('http') === 0) {
      var _parts = _src.split('/');
      CFG.apiUrl = _parts[0] + '//' + _parts[2] + '/api/v1';
    }
    if (SCRIPT.getAttribute('data-api-url')) CFG.apiUrl = SCRIPT.getAttribute('data-api-url');
    if (SCRIPT.getAttribute('data-api-mode')) CFG.apiMode = SCRIPT.getAttribute('data-api-mode');
    if (SCRIPT.getAttribute('data-api-key')) CFG.apiKey = SCRIPT.getAttribute('data-api-key');
    if (SCRIPT.getAttribute('data-anonymous-id')) CFG.anonymousId = SCRIPT.getAttribute('data-anonymous-id');
    if (SCRIPT.getAttribute('data-position')) CFG.position = SCRIPT.getAttribute('data-position');
    if (SCRIPT.getAttribute('data-theme')) CFG.theme = SCRIPT.getAttribute('data-theme');
    if (SCRIPT.getAttribute('data-primary-color')) CFG.primaryColor = SCRIPT.getAttribute('data-primary-color');
  }
  _normalizeApiMode();
  // Fix relative apiUrl before verification uses it
  if (CFG.apiUrl.indexOf('//') === -1) {
    var _scriptOrigin = SCRIPT && SCRIPT.src ? SCRIPT.src.match(/^https?:\/\/[^\/]+/)[0] : '';
    if (_scriptOrigin) CFG.apiUrl = _scriptOrigin + CFG.apiUrl;
  }

  // Iris config from backend (populated after verify) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  var IRIS_CFG = null;

  // State
  var S = {
    ready: false,
    visible: false,
    mode: 'mascot',
    conversationId: '',
    events: [],
    lastAnalyze: 0,
    lastInteraction: 0,
    lastDismiss: 0,
    shownThisSession: 0,
    scriptReady: false,
    apiReady: false,
    pendingDecision: null,
    readyInitialized: false,
    idleSince: 0,
    pageLoadTime: 0,
    scrollDepth: 0,
    url: '',
    title: '',
    viewport: '',
    previousInteractions: 0,
    hasDismissed: false,
    sessionStart: Date.now(),
    pageViewCount: 1,
    referrer: document.referrer || '',
    userAgent: navigator.userAgent || '',
    language: navigator.language || '',
    screen: (screen.width || 0) + 'x' + (screen.height || 0),
  };

  // DOM elements (lazy)
  var _container = null;
  var _canvas = null;
  var _bubble = null;
  var _options = null;
  var _textarea = null;
  var _closeBtn = null;
  var _sendBtn = null;
  var _sending = false; // previne envio duplicado enquanto Iris responde

  // Localization (ALL texts come from server! No hardcoded strings.) â”€â”€â”€â”€â”€
  function _getText(key) {
    var lang = _getLang();
    try {
      // server texts stored in IRIS_CFG.texts after /verify
      var byLang = IRIS_CFG && IRIS_CFG.texts && IRIS_CFG.texts[lang];
      if (byLang && byLang[key] !== undefined) return byLang[key];
      var enFallback = IRIS_CFG && IRIS_CFG.texts && IRIS_CFG.texts.en;
      if (enFallback && enFallback[key] !== undefined) return enFallback[key];
    } catch (e) {}
    return ''; // ultimate fallback (never happens widget only renders after verify)
  }

  function _getLang() {
    var l = (S.language || navigator.language || '').toLowerCase();
    if (l.indexOf('pt') === 0) return 'pt';
    if (l.indexOf('es') === 0) return 'es';
    if (l.indexOf('fr') === 0) return 'fr';
    return 'en';
  }

  function _ensureDOM() {
    if (_container) return;
    _container = document.createElement('iris-bot-widget');
    _container.id = 'qb-widget';
    _container.className = 'qb-minimized qb-show';

    var isLeft = CFG.position === 'left';
    var posStyle = isLeft ? 'left:20px;right:auto;' : 'right:20px;left:auto;';
    var overlayPosStyle = isLeft ? 'left:0;right:auto;' : 'right:0;left:auto;';

    _container.innerHTML =
      '<style>' +
      '#qb-widget{all:initial;position:fixed;z-index:2147483647;bottom:20px;' + posStyle + 'font-family:var(--qb-font,system-ui,-apple-system,sans-serif);pointer-events:none;transition:opacity .4s cubic-bezier(0.34, 1.56, 0.64, 1),transform .4s cubic-bezier(0.34, 1.56, 0.64, 1);opacity:0;transform:translateY(20px) scale(0.9)}' +
      '#qb-widget.qb-show{opacity:1;transform:translateY(0) scale(1)}' +
      '#qb-widget.qb-hide{opacity:0;transform:translateY(10px) scale(0.95);pointer-events:none}' +
      '#qb-badge{position:absolute;bottom:0;' + overlayPosStyle + 'width:56px;height:56px;border-radius:50%;background:var(--qb-primary,#8a6cff);box-shadow:0 4px 16px rgba(138,108,255,0.4);cursor:pointer;display:flex;align-items:center;justify-content:center;transition:transform .4s cubic-bezier(0.34, 1.56, 0.64, 1),opacity .3s,visibility .3s;pointer-events:auto;z-index:2;opacity:0;transform:scale(0.1);visibility:hidden}' +
      '#qb-badge:hover{transform:scale(1.1);box-shadow:0 6px 20px rgba(138,108,255,0.6)}' +
      '#qb-canvas{display:block;width:160px;height:180px;cursor:pointer;transition:transform .4s cubic-bezier(0.34, 1.56, 0.64, 1),opacity .3s,visibility .3s;opacity:0;transform:scale(0.1) translateY(100px);visibility:hidden}' +
      '#qb-overlay{position:absolute;bottom:112px;' + overlayPosStyle + 'min-width:200px;max-width:280px;background:var(--qb-bg,rgba(30,30,46,0.96));border-radius:var(--qb-radius,12px);padding:var(--qb-pad,12px);box-shadow:0 4px 20px rgba(0,0,0,0.3);border:1px solid var(--qb-primary,#8a6cff);z-index:3;transition:transform .3s cubic-bezier(0.34, 1.56, 0.64, 1),opacity .3s,visibility .3s;transform:translateY(10px);opacity:0;visibility:hidden;pointer-events:none}' +
      '#qb-overlay.qb-active{transform:translateY(0);opacity:1;visibility:visible;pointer-events:auto}' +
      '#qb-message{color:var(--qb-text,#fff);font-size:14px;line-height:1.4;margin:0 0 8px;word-wrap:break-word;max-height:160px;overflow-y:auto}' +
      '#qb-options{display:flex;flex-wrap:wrap;gap:6px}' +
      '#qb-options button{background:var(--qb-primary,#8a6cff);color:#fff;border:none;border-radius:var(--qb-radius,8px);padding:6px 14px;font-size:13px;cursor:pointer;transition:opacity .2s}' +
      '#qb-options button:hover{opacity:.8}' +
      '#qb-textarea{display:none;width:100%;margin-top:8px}' +
      '#qb-textarea.qb-active{display:block}' +
      '#qb-textarea textarea{width:100%;min-height:50px;border:1px solid var(--qb-primary,#8a6cff);border-radius:var(--qb-radius,8px);background:var(--qb-input-bg,rgba(255,255,255,0.08));color:var(--qb-text,#fff);padding:8px;font-size:13px;resize:none;outline:none;box-sizing:border-box}' +
      '#qb-textarea textarea::placeholder{color:var(--qb-placeholder,rgba(255,255,255,0.4))}' +
      '#qb-send{background:var(--qb-primary,#8a6cff);color:#fff;border:none;border-radius:var(--qb-radius,8px);padding:6px 16px;font-size:13px;cursor:pointer;margin-top:6px;float:right}' +
      '#qb-close{position:absolute;top:-8px;right:-8px;width:22px;height:22px;border-radius:50%;background:var(--qb-bg,#1e1e2e);border:1px solid var(--qb-primary,#8a6cff);color:var(--qb-primary,#8a6cff);font-size:12px;line-height:20px;text-align:center;cursor:pointer;z-index:4}' +
      '#qb-close:hover{background:var(--qb-primary,#8a6cff);color:#fff}' +
      '#qb-widget.qb-minimized #qb-badge{opacity:1;pointer-events:auto;transform:scale(1) rotate(0deg);visibility:visible}' +
      '#qb-widget.qb-minimized #qb-canvas{display:none}' +
      '#qb-widget.qb-minimized #qb-overlay{opacity:0;visibility:hidden;pointer-events:none;transform:translateY(10px)}' +
      '#qb-widget.qb-expanded #qb-badge{opacity:0;pointer-events:none;transform:scale(0.1) rotate(-90deg);visibility:hidden}' +
      '#qb-widget.qb-expanded #qb-canvas{display:block;opacity:1;pointer-events:auto;transform:scale(1) translateY(0);visibility:visible}' +
      '#qb-chat{position:absolute;bottom:112px;' + overlayPosStyle + 'width:320px;height:400px;background:var(--qb-bg,rgba(30,30,46,0.96));border-radius:var(--qb-radius,12px);box-shadow:0 4px 20px rgba(0,0,0,0.3);border:1px solid var(--qb-primary,#8a6cff);z-index:3;display:none;flex-direction:column;overflow:hidden}' +
      '#qb-chat.qb-active{display:flex}' +
      '#qb-chat-header{display:flex;justify-content:space-between;align-items:center;padding:12px;border-bottom:1px solid rgba(255,255,255,0.1)}' +
      '#qb-chat-title{color:var(--qb-text,#fff);font-size:14px;font-weight:600}' +
      '#qb-chat-close{background:none;border:none;color:var(--qb-primary,#8a6cff);font-size:18px;cursor:pointer;padding:0 4px}' +
      '#qb-chat-messages{flex:1;overflow-y:auto;padding:12px;display:flex;flex-direction:column;gap:8px}' +
      '.qb-chat-message{max-width:80%;padding:8px 12px;border-radius:12px;font-size:13px;line-height:1.4;word-wrap:break-word}' +
      '.qb-chat-user{align-self:flex-end;background:var(--qb-primary,#8a6cff);color:#fff;border-bottom-right-radius:4px}' +
      '.qb-chat-iris{align-self:flex-start;background:rgba(255,255,255,0.1);color:var(--qb-text,#fff);border-bottom-left-radius:4px}' +
      '.qb-highlight{color:#d8b4fe;font-weight:700;background:rgba(138,108,255,0.2);padding:1px 6px;border-radius:4px;display:inline-block}' +
      '.qb-emphasis{font-style:italic;color:#fde047}' +
      '.qb-code{background:rgba(0,0,0,0.35);color:#38bdf8;font-family:monospace;padding:2px 6px;border-radius:4px;font-size:12px}' +
      '#qb-chat-input-area{display:flex;padding:8px 12px;border-top:1px solid rgba(255,255,255,0.1);gap:8px}' +
      '#qb-chat-input{flex:1;background:var(--qb-input-bg,rgba(255,255,255,0.08));border:1px solid var(--qb-primary,#8a6cff);border-radius:var(--qb-radius,8px);color:var(--qb-text,#fff);padding:8px 12px;font-size:13px;outline:none}' +
      '#qb-chat-input::placeholder{color:var(--qb-placeholder,rgba(255,255,255,0.4))}' +
      '#qb-chat-send{background:var(--qb-primary,#8a6cff);color:#fff;border:none;border-radius:var(--qb-radius,8px);padding:8px 16px;font-size:13px;cursor:pointer}' +
      '.qb-chat-typing{display:flex;align-items:center;gap:4px;padding:8px 12px;align-self:flex-start}' +
      '.qb-chat-typing span{width:6px;height:6px;background:var(--qb-primary,#8a6cff);border-radius:50%;animation:qb-typing 1.4s infinite ease-in-out}' +
      '.qb-chat-typing span:nth-child(2){animation-delay:0.2s}' +
      '.qb-chat-typing span:nth-child(3){animation-delay:0.4s}' +
      '@keyframes qb-typing{0%,80%,100%{transform:scale(0.6);opacity:0.4}40%{transform:scale(1);opacity:1}}' +
      '</style>' +
      '<div id="qb-badge"><svg viewBox="0 0 100 100" width="36" height="36" style="display:block;"><circle cx="46" cy="46" r="28" stroke="#ffffff" stroke-width="13" fill="none"/><path d="M 64 60 L 78 80" stroke="#ffffff" stroke-width="9" stroke-linecap="round" fill="none"/></svg></div>' +
      '<div id="qb-overlay"><div id="qb-close">&times;</div><div id="qb-message"></div><div id="qb-options"></div><div id="qb-textarea"><textarea placeholder="' + _getText('placeholder') + '"></textarea><button id="qb-send">' + _getText('send') + '</button></div></div>' +
      '<canvas id="qb-canvas" width="140" height="160"></canvas>';
    document.body.appendChild(_container);
    _canvas = _container.querySelector('#qb-canvas');
    _bubble = _container.querySelector('#qb-message');
    _options = _container.querySelector('#qb-options');
    _textarea = _container.querySelector('#qb-textarea');
    _closeBtn = _container.querySelector('#qb-close');

    _sendBtn = _container.querySelector('#qb-send');
    _closeBtn.addEventListener('click', function (e) { e.stopPropagation(); _dismiss(); });
    _sendBtn.addEventListener('click', _sendText);
    _container.querySelector('#qb-textarea textarea').addEventListener('keydown', function (e) {
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); _sendText(); }
    });
    _canvas.addEventListener('click', function () { if (window._iris) window._iris.notice(); _toggleOverlay(); });
    _container.querySelector('#qb-badge').addEventListener('click', function (e) {
      e.stopPropagation();
      _show();
      _toggleOverlay();
    });
  }

  //CSS Adaptation
  function _adaptCSS() {
    var s = getComputedStyle(document.documentElement);
    var isLight = CFG.theme === 'light';
    var vars = {
      '--qb-primary': CFG.primaryColor || s.getPropertyValue('--primary') || s.getPropertyValue('--color-primary') || '#8a6cff',
      '--qb-bg': isLight ? '#ffffff' : (s.getPropertyValue('--bg') || s.getPropertyValue('--background') || 'rgba(30,30,46,0.96)'),
      '--qb-text': isLight ? '#2d3436' : (s.getPropertyValue('--text') || s.getPropertyValue('--color-text') || '#ffffff'),
      '--qb-radius': s.getPropertyValue('--radius') || s.getPropertyValue('--border-radius') || '12px',
      '--qb-font': s.getPropertyValue('--font') || s.getPropertyValue('--font-family') || '',
      '--qb-input-bg': isLight ? 'rgba(0,0,0,0.05)' : 'rgba(255,255,255,0.08)',
      '--qb-placeholder': isLight ? 'rgba(0,0,0,0.4)' : 'rgba(255,255,255,0.4)',
    };
    for (var k in vars) { if (vars[k]) _container.style.setProperty(k, vars[k]); }
    return vars;
  }

  //Event Collection
  var _lastClick = 0, _clickCount = 0, _clickTarget = '', _lastMousePos = { x: 0, y: 0 }, _lastMouseTime = 0;
  var _lastScroll = 0, _idleTimer = 0;

  //Iris Contextual Reactions
  function _isIrisAwake() {
    return window._iris && typeof window._iris.reactTo === 'function';
  }

  function _irisReact(type, data) {
    if (!_isIrisAwake()) return;
    var lang = _getLang();
    window._iris.reactTo(type, data, lang);
  }

  var _priorityEvents = { text_feedback: 1, rage_click: 1, unresponsive_click: 1, mouse_shake: 1, manual_show: 1, dismiss: 1, custom: 1 };

  function _collect(type, data) {
    // React locally (skip scroll)
    if (type !== 'scroll' && type !== 'deep_scroll') {
      _irisReact(type, data);
    }

    // Queue event for server processing (no client filtering)
    S.events.push({ type: type, data: data, ts: Date.now() });
    if (S.events.length > CFG.maxBatchSize * 3) S.events.splice(0, S.events.length - CFG.maxBatchSize * 3);
    if (_priorityEvents[type]) {
      _sendBatch();
    } else {
      _scheduleSend();
    }
  }

  var _sendTimer = 0;
  function _scheduleSend() {
    if (_sendTimer) return;
    _sendTimer = setTimeout(function () {
      _sendTimer = 0;
      if (S.events.length > 0) _sendBatch();
    }, 800); // 800ms debounce envia lotes sem flood
  }

  var _lastRageTime = 0;
  var _RAGE_COOLDOWN = 4000;

  function _initEvents() {
    document.addEventListener('click', function (e) {
      if (e.target.closest && e.target.closest('#qb-widget')) return;
      var now = Date.now(), target = e.target.tagName + (e.target.className ? '.' + e.target.className.split(' ').join('.') : '');
      if (target === _clickTarget && now - _lastClick < 1500) {
        _clickCount++;
        if (_clickCount >= 3) {
          // Cooldown: evitar mÃºltiplos rage_click para a mesma sÃ©rie de cliques
          if (now - _lastRageTime < _RAGE_COOLDOWN) {
            _clickCount = 0;
            return;
          }
          _lastRageTime = now;
          var clickSeriesStart = now - (_clickCount - 1) * 500;
          var capturedCount = _clickCount; // captura local para usar dentro do timeout
          setTimeout(function () {
            if (_lastMutationTime < clickSeriesStart) {
              _collect('unresponsive_click', { selector: target, count: capturedCount });
            } else {
              _collect('rage_click', { selector: target, count: capturedCount });
            }
          }, 1000);
          _clickCount = 0;
        }
      } else {
        _clickTarget = target; _clickCount = 1; _lastClick = now;
      }
    }, true);

    var _lastDx = 0;
    var _lastDirectionChange = 0;
    var _lastMouseProcTime = 0;
    var _directionChangeCount = 0;

    document.addEventListener('mousemove', function (e) {
      var now = Date.now();
      // Throttle: 30ms (~33fps) em vez de 60fps
      if (now - _lastMouseProcTime < 30) {
        _lastMousePos = { x: e.clientX, y: e.clientY };
        _lastMouseTime = now;
        return;
      }
      _lastMouseProcTime = now;

      var dx = e.clientX - _lastMousePos.x;
      var dy = e.clientY - _lastMousePos.y;
      var dt = now - _lastMouseTime;
      
      if (dt > 10 && dt < 400) {
        var dist = Math.sqrt(dx * dx + dy * dy);
        var speed = dist / (dt / 1000);

        if (Math.abs(dx) > 15 && speed > 500) {
          var direction = dx > 0 ? 1 : -1;
          if (_lastDx !== 0 && direction !== _lastDx) {
            if (now - _lastDirectionChange < 600) {
              _directionChangeCount++;
              if (_directionChangeCount >= 4) {
                _collect('mouse_shake', { intensity: _directionChangeCount, speed: Math.round(speed) });
                _directionChangeCount = 0;
              }
            } else {
              _directionChangeCount = 1;
            }
            _lastDirectionChange = now;
          }
          _lastDx = direction;
        }
      }
      _lastMousePos = { x: e.clientX, y: e.clientY };
      _lastMouseTime = now;
    }, { passive: true });

    var scrollTimer = 0;
    document.addEventListener('scroll', function () {
      // Scroll conta como atividade do usuÃ¡rio para o cÃ¡lculo de idle.
      _lastScroll = Date.now();
      if (scrollTimer) return;
      scrollTimer = setTimeout(function () {
        scrollTimer = 0;
        var d = window.scrollY / (document.documentElement.scrollHeight - window.innerHeight);
        S.scrollDepth = Math.max(S.scrollDepth, d);
        var depth = Math.round(S.scrollDepth * 100) / 100;
        if (depth > 0.8) {
          if (!S._deepScrollFired) {
            S._deepScrollFired = true;
            _collect('deep_scroll', { depth: depth });
          }
        } else {
          _collect('scroll', { depth: depth });
        }
      }, 200);
    }, { passive: true });

    document.addEventListener('visibilitychange', function () {
      if (document.visibilityState === 'hidden') { S.idleSince = Date.now(); _sendBatch(); }
      if (document.visibilityState === 'visible' && S.idleSince) {
        var idle = Date.now() - S.idleSince;
        if (idle > 5000) _collect('idle', { duration_ms: idle });
        S.idleSince = 0;
      }
    });

    if (typeof window.requestIdleCallback === 'function') {
      window.requestIdleCallback(function () { _collect('page_ready', {}); });
    } else {
      setTimeout(function () {
        _collect('page_ready', {});
        // Slow page reaction
        if (S.pageLoadTime > 3000) _irisReact('slow_page', {});
      }, 500);
    }

    setInterval(function () {
      if (document.visibilityState !== 'visible') return;
      var lastActivity = Math.max(_lastMouseTime, _lastClick, _lastScroll);
      // Sem interaÃ§Ã£o registrada ainda: nÃ£o inventar idle (evita o bug onde
      // `Date.now() - 0` viraria um timestamp gigante e geraria falso sinal).
      if (!lastActivity) return;
      var idleTime = Date.now() - lastActivity;
      // SÃ³ sinaliza idle entre 30s e 24h: menos Ã© cedo demais, mais Ã©
      // anÃ´malo (aba aberta por dias ou relÃ³gio do sistema alterado).
      if (idleTime > 30000 && idleTime < 86400000) {
        _collect('idle', { duration_ms: idleTime });
        _irisReact('long_idle', {});
      }
    }, 10000);

    _collect('page_view', {
      url: S.url, title: S.title, viewport: window.innerWidth + 'x' + window.innerHeight,
      loadTime: S.pageLoadTime,
    });
  }

  // Server Communication
  function _sendBatch(force) {
    if (!S.events.length && !force) return;
    var events = S.events.splice(0);
    
    var context = {
      url: S.url,
      title: S.title,
      viewport: S.viewport,
      pageLoadTime: S.pageLoadTime,
      previousInteractions: S.previousInteractions,
      hasDismissed: S.hasDismissed,
      pageViewCount: S.pageViewCount,
      sessionDurationMs: Date.now() - S.sessionStart,
      maxPerSession: 10,
      referrer: S.referrer,
      userAgent: S.userAgent,
      language: S.language,
      screen: S.screen,
      timestamp: new Date().toISOString(),
      recent_errors: _recentErrors,
    };
    
    _sendToServer(events, context);
  }
  
  function _sendToServer(events, context) {
    if (!events.length) return;
    if (CFG.apiMode === 'engine') {
      events.forEach(function (event) {
        if (event.type === 'page_view' || event.type === 'idle') return;
        fetch(CFG.apiUrl.replace(/\/+$/, '') + '/v1/signals', {
          method: 'POST', headers: { 'Content-Type': 'application/json', 'x-engine-key': CFG.apiKey },
          body: JSON.stringify({ content: event.type === 'error' ? (event.data && event.data.message) || 'Client error' : event.type + ': ' + JSON.stringify(event.data || {}), source: 'widget', metadata: { event_type: event.type, event_data: event.data || {}, context: context, anonymous_id: CFG.anonymousId, url: context.url } })
        }).catch(function () {});
      });
      _processDecision({ show: false });
      return;
    }
    _api('/widget/analyze', {
      workspace_id: CFG.workspaceId,
      anonymous_id: CFG.anonymousId,
      events: events,
      context: context,
    }).then(function (res) {
      if (res && res.data) {
        _processDecision(res.data);
      } else {
        _processDecision({ show: true, expression: 'neutral', message: '' });
      }
    }).catch(function () {
      _processDecision({ show: true, expression: 'neutral', message: '' });
    });
  }

  function _processDecision(d) {
    S.apiReady = true;
    S.pendingDecision = d;
    _checkReady();
  }

  function _checkReady() {
    if (!S.scriptReady || !S.apiReady) return;
    var d = S.pendingDecision;

    if (!S.readyInitialized) {
      S.readyInitialized = true;
      S.shownThisSession = (d && d.shownThisSession) || 0;

      _ensureDOM();
      _adaptCSS();
      _startIris();
      S.ready = true;
      // ComeÃ§a minimizado â€” apenas o badge Q visÃ­vel
      // A Iris sÃ³ aparece quando o servidor decidir ou o utilizador clicar
      _hide();

      // Proactive greeting: sÃ³ para primeira visita ou apÃ³s longa inatividade
      var lastGreeting = parseInt(sessionStorage.getItem('qb_greeting') || '0', 10);
      var hoursSinceLast = (Date.now() - lastGreeting) / 3600000;
      if (!lastGreeting || hoursSinceLast > 24) {
        S._proactiveTimer = setTimeout(function () {
          if (S.hasDismissed || S._greetingShown) return;
          S._greetingShown = true;
          sessionStorage.setItem('qb_greeting', String(Date.now()));
          if (window._iris) {
            _show();
            window._iris.setExpression('happy');
            window._iris.wave(3);
            window._iris.say(_getText('greeting') || _getText('possoAjudar'), 6000);
            _showOverlay('suggestion', _getText('possoAjudar'), [_getText('yes'), _getText('no')]);
          }
        }, 8000);
      }
    }

    if (d) {
      _applyDecisionDirectly(d);
    }
  }

  function _applyDecisionDirectly(d) {
    if (!_container || !d) return;

    // Se nÃ£o houver mensagem proativa para mostrar, nÃ£o altera o balÃ£o atual do utilizador
    if (d.show === false && !d.message) return;

    // Cancela saudaÃ§Ã£o automÃ¡tica se o servidor jÃ¡ tiver uma decisÃ£o
    if (S._proactiveTimer) {
      clearTimeout(S._proactiveTimer);
      S._proactiveTimer = null;
    }

    _container.style.setProperty('--qb-expression', d.expression);

    if (d.customizations) {
      if (d.customizations.skin) {
        S.activeSkin = d.customizations.skin;
        if (window._iris) window._iris.setSkin(d.customizations.skin);
      }
      if (d.customizations.primary_color) {
        CFG.primaryColor = d.customizations.primary_color;
        _adaptCSS();
      }
    }

    if (window._iris) {
      if (d.expression) window._iris.setExpression(d.expression);
      if (d.message) {
        window._iris.say(d.message, d.duration_ms || 6000);
      }
    }

    if (d.message) {
      // Expande a Iris se estiver minimizada (badge Q) para mostrar a mensagem
      if (S.visible === false) {
        _show();
      }
      S._greetingShown = true;
      S.mode = d.mode;
      _showOverlay(d.mode, d.message, d.options || []);
    }
  }

  function _api(path, body) {
    var headers = { 'Content-Type': 'application/json' };
    if (CFG.apiKey) headers['Authorization'] = 'Bearer ' + CFG.apiKey;
    return fetch(CFG.apiUrl + path, { method: 'POST', headers: headers, body: JSON.stringify(body) })
      .then(function (r) {
        if (!r.ok) return null;
        return r.json();
      })
      .catch(function () { return null; });
  }

  // â”€â”€ API Key Verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  function _verifyApiKey(callback) {
    if (CFG.apiMode === 'engine') {
      fetch(CFG.apiUrl.replace(/\/+$/, '') + '/v1/widget/verify', { method: 'POST', headers: { 'Content-Type': 'application/json', 'x-engine-key': CFG.apiKey }, body: '{}' })
        .then(function (r) { return r.ok ? r.json() : null; })
        .then(function (res) { callback(!!(res && res.valid)); }).catch(function () { callback(false); });
      return;
    }
    var headers = { 'Content-Type': 'application/json' };
    if (CFG.apiKey) headers['Authorization'] = 'Bearer ' + CFG.apiKey;
    
    fetch(CFG.apiUrl + '/widget/verify', {
      method: 'POST',
      headers: headers,
      body: '{}',
    })
    .then(function (r) { return r.json(); })
    .then(function (res) {
      if (res && res.valid) {
        // Store workspace info from verification
        if (res.workspace && res.workspace.id) {
          CFG.workspaceId = res.workspace.id;
        }
        // Store Iris config from backend (skin, colors, personality)
        if (res.iris) {
          IRIS_CFG = res.iris;
        }
        // Server-controlled chat settings (model/stream)
        if (res.settings) {
          if (res.settings.model) CHAT_CFG.model = res.settings.model;
          CHAT_CFG.stream = res.settings.stream !== false;
        }
        // Store localized texts from server (NO hardcoded strings in widget!)
        if (res.texts) {
          if (!IRIS_CFG) IRIS_CFG = {};
          IRIS_CFG.texts = res.texts;
        }
        callback(true);
      } else {
        callback(false);
      }
    })
    .catch(function () {
      callback(false);
    });
  }

  // Iris-Bot Init
  function _initIris() {
    if (!window.IrisMascot) {
      var s = document.createElement('script');
      s.src = _getStaticBase() + '/iris.js?' + IRIS_SRC_VER;
      s.onload = _startIris;
      document.head.appendChild(s);
      return;
    }
    _startIris();
  }

  function _startIris() {
    if (!window.IrisMascot) return;
    _ensureDOM();
    if (!_canvas) return;
    if (window._iris) return; // evita reinicializaÃ§Ãµes duplicadas
    var vars = _adaptCSS();

    // Merge colors: backend config > theme detection > defaults
    var irisColors = IRIS_CFG && IRIS_CFG.colors;
    var skinName = (IRIS_CFG && IRIS_CFG.skin) || S.activeSkin || 'default';
    CFG.primaryColor = CFG.primaryColor || (irisColors && irisColors.primary) || vars['--qb-primary'];

    var colors = {
      primary: CFG.primaryColor || (irisColors && irisColors.primary) || vars['--qb-primary'],
      primaryDark: (irisColors && irisColors.primaryDark) || '#6b4fd1',
      body: (irisColors && irisColors.body) || (CFG.theme === 'light' ? '#2d3436' : '#ffffff'),
      screen: (irisColors && irisColors.screen) || (CFG.theme === 'light' ? '#f0f0fd' : '#08080d'),
      screenGlow: (irisColors && irisColors.screenGlow) || (CFG.theme === 'light' ? 'rgba(138,108,255,0.05)' : 'rgba(138,108,255,0.10)'),
      shadow: (irisColors && irisColors.shadow) || 'rgba(20,10,40,0.15)',
      groundShadow: (irisColors && irisColors.groundShadow) || 'rgba(20,10,40,0.10)',
      pink: (irisColors && irisColors.pink) || '#ff4081',
      yellow: (irisColors && irisColors.yellow) || '#ffd93d',
      orange: (irisColors && irisColors.orange) || '#ff6b35',
    };

    window._iris = new window.IrisMascot({ x: 70, y: 115, scale: 0.55, colors: colors, skin: skinName });
    window._iris.attach(_canvas);

    // Pass reaction texts from server to Iris (replaces hardcoded reactions)
    if (IRIS_CFG && IRIS_CFG.texts) {
      window._iris.setReactionTexts(IRIS_CFG.texts);
    }

    // Set default mood from config, fallback to 'happy'
    var defaultMood = (IRIS_CFG && IRIS_CFG.mood_default) || 'happy';
    window._iris.setExpression(defaultMood);

    // Use configured greeting if available
    if (IRIS_CFG && IRIS_CFG.personality && IRIS_CFG.personality.greeting) {
      window._iris.say(IRIS_CFG.personality.greeting, 6000);
    }

    // â”€â”€ Interaction listeners to wake Iris from sleep â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    var _wakeIris = function () {
      if (window._iris) window._iris.wake();
    };
    // Debounced version for mousemove (don't wake on every pixel)
    var _wakeDebounced = null;
    var _wakeIrisDebounced = function () {
      if (_wakeDebounced) return;
      _wakeDebounced = setTimeout(function () {
        _wakeDebounced = null;
        if (window._iris) window._iris.wake();
      }, 300);
    };

    document.addEventListener('mousedown', _wakeIris);
    document.addEventListener('touchstart', _wakeIris, { passive: true });
    document.addEventListener('keydown', _wakeIris);
    document.addEventListener('mousemove', _wakeIrisDebounced, { passive: true });
    document.addEventListener('scroll', _wakeIrisDebounced, { passive: true });
  }

  // Show / Hide / Overlay â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  function _show() {
    _ensureDOM();
    _container.classList.remove('qb-minimized');
    _container.classList.add('qb-expanded');
    _container.classList.remove('qb-hide');
    _container.classList.add('qb-show');
    S.visible = true;
    if (window._iris) window._iris.wave(2.5);
  }

  // Define _hide properly
  function _hide() {
    if (!_container) return;
    _container.classList.remove('qb-expanded');
    _container.classList.add('qb-minimized');
    _container.classList.remove('qb-hide');
    _container.classList.add('qb-show');
    _hideOverlay();
    S.visible = false;
  }

  function _toggleOverlay() {
    if (window._iris) window._iris.notice();
    var o = _container.querySelector('#qb-overlay');
    if (o && o.classList.contains('qb-active')) {
      _hideOverlay();
      return;
    }
    // Abre diretamente a área de input para conversar com a Iris
    var welcomeMsg = _getText('welcome') || _getText('possoAjudar') || 'Hello! How can I help you?';
    if (window._iris) {
      window._iris.setExpression('happy');
      window._iris.wave(2);
    }
    _showOverlay('textarea', welcomeMsg);
  }

  function _showOverlay(mode, message, options) {
    var o = _container.querySelector('#qb-overlay');
    if (!o) return;
    _bubble.textContent = message || '';
    _options.innerHTML = '';
    _textarea.classList.remove('qb-active');
    if (options && options.length) {
      options.forEach(function (opt) {
        var btn = document.createElement('button');
        btn.textContent = opt;
        btn.addEventListener('click', function () { _handleOption(opt); });
        _options.appendChild(btn);
      });
    }
    if (mode === 'textarea') {
      _textarea.classList.add('qb-active');
      var ta = _textarea.querySelector('textarea');
      if (ta) {
        setTimeout(function () {
          ta.focus();
        }, 120);
      }
    }
    o.classList.add('qb-active');
  }

  function _hideOverlay() {
    var o = _container && _container.querySelector('#qb-overlay');
    if (o) o.classList.remove('qb-active');
  }

  function _handleOption(opt) {
    if (window._iris) window._iris.notice();
    S.previousInteractions++;
    _collect('interaction', { type: 'option', value: opt });
    
    var optLower = (opt || '').toLowerCase().trim();

    // Semântica flexível para qualquer intenção afirmativa em qualquer idioma
    var isAffirmative = (
      optLower.indexOf('sim') !== -1 ||
      optLower.indexOf('yes') !== -1 ||
      optLower.indexOf('ajud') !== -1 ||
      optLower.indexOf('falar') !== -1 ||
      optLower.indexOf('help') !== -1 ||
      optLower.indexOf('iris') !== -1 ||
      optLower.indexOf('talk') !== -1 ||
      optLower.indexOf('escrev') !== -1 ||
      optLower.indexOf('write') !== -1 ||
      optLower.indexOf('explica') !== -1 ||
      optLower.indexOf('tell') !== -1 ||
      optLower.indexOf('quero') !== -1 ||
      optLower.indexOf('claro') !== -1 ||
      optLower.indexOf('sure') !== -1 ||
      optLower === _getText('yes').toLowerCase()
    );

    var isNegative = (
      optLower.indexOf('não') !== -1 ||
      optLower.indexOf('nao') !== -1 ||
      optLower.indexOf('not') !== -1 ||
      optLower.indexOf('no') === 0 ||
      optLower.indexOf('obrigad') !== -1 ||
      optLower.indexOf('bem') !== -1 ||
      optLower.indexOf('fine') !== -1 ||
      optLower.indexOf('navegar') !== -1 ||
      optLower.indexOf('browse') !== -1 ||
      optLower.indexOf('later') !== -1 ||
      optLower.indexOf('dispensa') !== -1 ||
      optLower === _getText('no').toLowerCase()
    );

    if (isAffirmative) {
      // Resposta afirmativa: abre imediatamente a caixa de texto e foca no input
      var askMore = _getText('askMore') || _getText('possoAjudar') || 'Claro! Conte-me o que está a acontecer.';
      if (window._iris) {
        window._iris.setExpression('thinking');
        window._iris.say(askMore, 5000);
      }
      _showOverlay('textarea', askMore);
    } else if (isNegative) {
      // Resposta negativa: agradece educadamente e recolhe sem insistir
      var okThen = _getText('okThen') || 'Tudo bem, estou por aqui se precisar!';
      if (window._iris) {
        window._iris.setExpression('happy');
        window._iris.say(okThen, 2800);
      }
      _hideOverlay();
      setTimeout(function () { if (window._iris) window._iris.setExpression('neutral'); }, 3000);
    } else {
      _showOverlay('textarea', opt);
    }
  }

  function _setSendingState(active) {
    _sending = active;
    if (_sendBtn) {
      _sendBtn.disabled = active;
      _sendBtn.style.opacity = active ? '0.5' : '1';
      _sendBtn.style.cursor = active ? 'not-allowed' : 'pointer';
    }
  }

  function _showToolStatus(state) {
    var key = {
      started: 'toolRunning',
      awaiting_confirmation: 'toolAwaitingConfirmation',
      completed: 'toolCompleted',
      failed: 'toolFailed',
    }[state];
    if (!key) return;
    var message = _getText(key);
    if (!message) return;
    if (window._iris) {
      window._iris.setExpression(state === 'failed' ? 'sad' : 'thinking');
      window._iris.say(message, 3500);
    }
    _showOverlay('textarea', message);
  }

  function _sendText() {
    if (_sending) return; // â† bloqueia envio enquanto Iris estÃ¡ a responder
    if (window._iris) window._iris.notice();
    var ta = _container && _container.querySelector('#qb-textarea textarea');
    if (!ta || !ta.value.trim()) return;
    var content = ta.value.trim();
    if (content.length < 2) return;
    var isRepeated = /(.)\1{4,}/.test(content);
    if (isRepeated) {
      if (window._iris) {
        window._iris.setExpression('thinking');
        window._iris.say(_getText('testRepeated'), 4000);
      }
      return;
    }
    S.previousInteractions++;
    ta.value = '';

    if (window._iris) {
      window._iris.setExpression('thinking');
      window._iris.say(_getText('thinking'), 3000);
    }

    var history = S._chatHistory || [];
    history.push({ role: 'user', content: content });

    // Desativa o botÃ£o de enviar enquanto espera resposta
    _setSendingState(true);

    // Build browser context for signal metadata
    var browserCtx = {
      url: S.url,
      title: S.title,
      viewport: S.viewport,
      language: S.language,
      screen: S.screen,
      userAgent: S.userAgent,
      referrer: S.referrer,
      pageViewCount: S.pageViewCount,
      sessionDurationMs: Date.now() - S.sessionStart,
    };

    if (CHAT_CFG.stream || CFG.apiMode === 'engine') {
      _chatStream(content, history, browserCtx);
    } else {
      _api('/widget/chat', {
        project_id: CFG.projectId || CFG.workspaceId || '',
        message: content,
        history: history.slice(-5),
        context: browserCtx,
      }).then(function (res) {
        if (res && res.reply) {
          var cleanReply = res.reply.replace(/\[SIGNAL\]\{.*?\}/g, '').trim();
          history.push({ role: 'assistant', content: cleanReply });
          S._chatHistory = history;
          if (window._iris) {
            window._iris.setExpression(res.expression || 'happy');
            window._iris.say(cleanReply, 9000);
          }
          _showOverlay('textarea', cleanReply);
        }
      }).catch(function () {
        _setSendingState(false);
        if (window._iris) {
          window._iris.setExpression('neutral');
          window._iris.say(_getText('thanksFeedback'), 4000);
        }
      }).then(function () {
        _setSendingState(false); // reativa em caso de sucesso ou erro
      });
    }
  }

  function _dismiss() {
    S.hasDismissed = true;
    S.lastDismiss = Date.now();
    if (S._proactiveTimer) {
      clearTimeout(S._proactiveTimer);
      S._proactiveTimer = null;
    }
    _hide();
    if (CFG.apiMode === 'engine') {
      fetch(CFG.apiUrl.replace(/\/+$/, '') + '/v1/signals', { method: 'POST', headers: { 'Content-Type': 'application/json', 'x-engine-key': CFG.apiKey }, body: JSON.stringify({ content: 'Widget dismissed', source: 'widget', metadata: { event_type: 'dismiss', anonymous_id: CFG.anonymousId, url: S.url } }) }).catch(function () {});
    } else {
      _api('/widget/analyze', {
        workspace_id: CFG.workspaceId,
        anonymous_id: CFG.anonymousId,
        events: [{ type: 'dismiss', data: {}, ts: Date.now() }],
        context: { hasDismissed: true },
      }).catch(function () {});
    }
  }

  // â”€â”€ SPA Navigation Support â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  var _lastUrl = '';
  function _checkUrl() {
    var u = window.location.href;
    if (u !== _lastUrl) {
      S.pageViewCount++;
      S.scrollDepth = 0;
      S._deepScrollFired = false;
      _lastUrl = u;
      S.url = u;
      S.title = document.title;
      S.viewport = window.innerWidth + 'x' + window.innerHeight;
      _collect('page_view', { url: S.url, title: S.title, viewport: S.viewport });
      _hide();
      if (window._iris) { window._iris.setExpression('neutral'); window._iris.hideBubble(); }
    }
  }

  // â”€â”€ Streaming Chat â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  function _chatStream(content, history, browserCtx) {
    browserCtx = browserCtx || {};
    if (CFG.apiMode === 'engine') {
      fetch(CFG.apiUrl.replace(/\/+$/, '') + '/v1/signals', { method: 'POST', headers: { 'Content-Type': 'application/json', 'x-engine-key': CFG.apiKey }, body: JSON.stringify({ content: content, source: 'widget_feedback', metadata: { event_type: 'feedback', anonymous_id: CFG.anonymousId, context: browserCtx } }) })
        .then(function () { var reply = _getText('thanksFeedback') || 'Thanks for your feedback.'; history.push({ role: 'assistant', content: reply }); S._chatHistory = history; if (window._iris) { window._iris.setExpression('happy'); window._iris.say(reply, 5000); } _showOverlay('textarea', reply); })
        .catch(function () { if (window._iris) window._iris.say(_getText('thanksFeedback') || 'Feedback could not be sent.', 4000); })
        .then(function () { _setSendingState(false); });
      return;
    }
    var payload = JSON.stringify({
      project_id: CFG.projectId || CFG.workspaceId || '',
      conversation_id: S.conversationId || undefined,
      message: content,
      history: history.slice(-5),
      context: browserCtx,
    });
    var headers = { 'Content-Type': 'application/json' };
    if (CFG.apiKey) headers['Authorization'] = 'Bearer ' + CFG.apiKey;

    var accumulated = '';
    var expression = 'happy';
    var sources = [];
    var streamError = false;

    fetch(CFG.apiUrl + '/widget/chat', {
      method: 'POST',
      headers: headers,
      body: payload,
    }).then(function (response) {
      if (!response.ok) throw new Error('Stream request failed');
      var reader = response.body.getReader();
      var decoder = new TextDecoder();
      var buffer = '';

      function read() {
        reader.read().then(function (result) {
          if (result.done) {
            // Strip [SIGNAL]{...} from display text
            var cleanText = accumulated.replace(/\[SIGNAL\]\{.*?\}/g, '').trim();
            if (streamError) {
              var errorText = _getText('toolFailed') || (
                _getLang() === 'pt'
                  ? 'Não consegui responder agora. Verifica o provider do assistente na Console e tenta novamente.'
                  : 'I could not get a reply. Check the assistant provider in the console and try again.'
              );
              cleanText = cleanText ? cleanText + '\n\n' + errorText : errorText;
            }

            // Save final response
            history.push({ role: 'assistant', content: cleanText });
            S._chatHistory = history;

            if (window._iris) {
              window._iris.setExpression(expression || 'happy');
              window._iris.say(cleanText, 9000);
            }
            _showOverlay('textarea', cleanText);
            _setSendingState(false); // reativa apÃ³s resposta completa
            return;
          }
          buffer += decoder.decode(result.value, { stream: true });

          // Parse SSE events
          var lines = buffer.split('\n');
          buffer = lines.pop() || ''; // Keep incomplete line

          for (var i = 0; i < lines.length; i++) {
            var line = lines[i];
            if (line.indexOf('data: ') === 0) {
              try {
                var data = JSON.parse(line.slice(6));
                if (data.v !== undefined && data.v !== 1) continue;
                if (data.type === 'token') {
                  accumulated += data.token;
                  // Strip [SIGNAL]{...} from progressive display
                  var progressiveClean = accumulated.replace(/\[SIGNAL\]\{.*?\}/g, '').trim();
                  if (window._iris) {
                    window._iris.say(progressiveClean, 120000);
                  }
                } else if (data.type === 'done') {
                  if (data.conversation_id) S.conversationId = data.conversation_id;
                  expression = data.expression || 'happy';
                  sources = data.sources || [];
                } else if (data.type === 'tool_status' && data.v === 1) {
                  _showToolStatus(data.state);
                } else if (data.type === 'error') {
                  streamError = true;
                }
              } catch (e) {}
            }
          }

          read();
        }).catch(function (e) {
          history.push({ role: 'assistant', content: accumulated || 'Sorry, an error occurred.' });
          S._chatHistory = history;
          _showOverlay('textarea', accumulated || 'Sorry, an error occurred.');
          _setSendingState(false); // reativa apÃ³s erro na stream
        });
      }

      read();
    }).catch(function () {
      // Fallback to non-streaming (sÃ³ reativa _sending depois do fallback completar)
      _api('/widget/chat', {
        project_id: CFG.projectId || CFG.workspaceId || '',
        conversation_id: S.conversationId || undefined,
        message: content,
        history: history.slice(-5),
        stream: false,
      }).then(function (res) {
        if (res && res.reply) {
          if (res.conversation_id) S.conversationId = res.conversation_id;
          var cleanReply = res.reply.replace(/\[SIGNAL\]\{.*?\}/g, '').trim();
          history.push({ role: 'assistant', content: cleanReply });
          S._chatHistory = history;
          if (window._iris) {
            window._iris.setExpression(res.expression || 'happy');
            window._iris.say(cleanReply, 9000);
          }
          _showOverlay('textarea', cleanReply);
        }
      }).catch(function () {
        // Fallback tambÃ©m falhou â€” apenas reativa
      }).then(function () {
        _setSendingState(false);
      });
    });
  }

  // â”€â”€ Init â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
  function _init() {
    S.pageLoadTime = Date.now() - (window.performance && window.performance.timing ? window.performance.timing.navigationStart : Date.now());
    S.url = window.location.href;
    S.title = document.title;
    S.viewport = window.innerWidth + 'x' + window.innerHeight;

    // Parse script attributes
    if (SCRIPT) {
      var src = SCRIPT.getAttribute('src');
      if (src && src.indexOf('http') === 0) {
        var parts = src.split('/');
        CFG.apiUrl = parts[0] + '//' + parts[2] + '/api/v1';
      }
      if (SCRIPT.getAttribute('data-api-url')) CFG.apiUrl = SCRIPT.getAttribute('data-api-url');
      if (SCRIPT.getAttribute('data-api-mode')) CFG.apiMode = SCRIPT.getAttribute('data-api-mode');
      // API key is now the primary identifier (replaces workspace-id)
      if (SCRIPT.getAttribute('data-api-key')) CFG.apiKey = SCRIPT.getAttribute('data-api-key');
      if (SCRIPT.getAttribute('data-anonymous-id')) CFG.anonymousId = SCRIPT.getAttribute('data-anonymous-id');
      if (SCRIPT.getAttribute('data-position')) CFG.position = SCRIPT.getAttribute('data-position');
      if (SCRIPT.getAttribute('data-theme')) CFG.theme = SCRIPT.getAttribute('data-theme');
      if (SCRIPT.getAttribute('data-primary-color')) CFG.primaryColor = SCRIPT.getAttribute('data-primary-color');
    }
    _normalizeApiMode();

    if (CFG.apiUrl.indexOf('//') === -1) {
      var scriptOrigin = SCRIPT && SCRIPT.src ? SCRIPT.src.match(/^https?:\/\/[^\/]+/)[0] : '';
      if (scriptOrigin) CFG.apiUrl = scriptOrigin + CFG.apiUrl;
    }

    if (!CFG.anonymousId) {
      CFG.anonymousId = 'anon_' + Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
    }

    _initEvents();

    // SPA navigation: eventos em vez de polling
    window.addEventListener('popstate', function () { setTimeout(_checkUrl, 50); });
    window.addEventListener('hashchange', function () { setTimeout(_checkUrl, 50); });
    // Interceta pushState/replaceState para SPAs que nÃ£o disparam popstate
    (function() {
      var _origPush = history.pushState;
      history.pushState = function() {
        _origPush.apply(this, arguments);
        setTimeout(_checkUrl, 50);
      };
      var _origReplace = history.replaceState;
      history.replaceState = function() {
        _origReplace.apply(this, arguments);
        setTimeout(_checkUrl, 50);
      };
    })();
    setTimeout(function () { _sendBatch(); }, 3000);
    window.addEventListener('beforeunload', function () { _sendBatch(); });

    _loadMascotScript();
  }

  function _getStaticBase() {
    if (SCRIPT && SCRIPT.src) {
      var idx = SCRIPT.src.lastIndexOf('/');
      if (idx !== -1) return SCRIPT.src.substring(0, idx);
    }
    return '/static';
  }

  function _loadMascotScript() {
    var base = _getStaticBase();

    // Load iris.js (mascot engine)
    if (window.IrisMascot) {
      S.scriptReady = true;
      _startIris();
    } else {
      var s = document.createElement('script');
      s.src = base + '/iris.js?' + IRIS_SRC_VER;
      s.onload = function() {
        S.scriptReady = true;
        _startIris();
        _checkReady();
      };
      s.onerror = function() {
        S.scriptReady = true;
        _checkReady();
      };
      document.head.appendChild(s);
    }

    _checkReady();
  }

  // ── Public API (Iris-Bot global) ───────────────────────────────────────────
  var _initQueued = false;

  Q.init = function (opts) {
    if (opts) { for (var k in opts) if (CFG.hasOwnProperty(k)) CFG[k] = opts[k]; }
    _normalizeApiMode();
    if (S.ready || _initQueued || !CFG.apiKey) return;
    _initQueued = true;

    // Verificação de chave no init programático: sem chave válida,
    // o widget não renderiza (mesmo comportamento do script tag com data-api-key).
    _verifyApiKey(function (valid) {
      _initQueued = false;
      if (!valid) {
        return;
      }
      try { _init(); } catch (e) {}
      S.ready = true;
      setTimeout(function () { _sendBatch(true); }, 100);
    });
  };

  // Atualiza config sem reinicializar (Ãºtil para troca de tema/idioma em runtime).
  Q.setConfig = function (opts) {
    if (!opts) return;
    var changed = false;
    for (var k in opts) {
      if (CFG.hasOwnProperty(k) && CFG[k] !== opts[k]) { CFG[k] = opts[k]; changed = true; }
    }
    _normalizeApiMode();
    if (!S.ready) { Q.init(); return; }
    if (changed && window._iris && CFG.primaryColor) {
      window._iris.colors.primary = CFG.primaryColor;
      window._iris.colors.primaryDark = opts.primaryDark || window._iris.colors.primaryDark;
    }
  };

  // Remove o widget do DOM e para a Iris (Ãºtil em SPAs/HMR ou ao trocar de pÃ¡gina).
  Q.destroy = function () {
    S.ready = false;
    _initQueued = false;
    S.conversationId = '';
    if (window._iris) {
      window._iris.detach();
      window._iris = null;
    }
    if (_container && _container.parentNode) {
      _container.parentNode.removeChild(_container);
    }
    _container = null;
    _canvas = null;
  };

  Q.track = function (feature, action, outcome, metadata) {
    _collect('custom', { feature: feature, action: action, outcome: outcome, metadata: metadata || {} });
    _scheduleSend();
  };

  Q.show = function () {
    _collect('manual_show', {});
    _sendBatch(true);
  };

  Q.hide = function () {
    _dismiss();
  };

  Q.setAnonymousId = function (id) { CFG.anonymousId = id; };

  window.IrisBot = Q;
  window.QBWidget = Q;  // legacy aliases
  window.QuickBit = Q;

  // Auto-init only with data-api-key (legacy data-workspace-id mode removed)
  if (SCRIPT) {
    var hasApiKey = SCRIPT.getAttribute('data-api-key');

    if (hasApiKey) {
      // API key mode: verify first, only render if valid
      var tryInitWithVerify = function () {
        _verifyApiKey(function (valid) {
          if (!valid) {
            return; // ← Não renderiza nada!
          }
          try { _init(); } catch (e) {}
          setTimeout(function () {
            _sendBatch(true);
          }, 100);
        });
      };
      if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', tryInitWithVerify);
      } else {
        tryInitWithVerify();
      }
    }
  }
})();
