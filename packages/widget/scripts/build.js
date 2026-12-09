#!/usr/bin/env node
/**
 * Build do pacote @iris-bot/widget com Minificação Automática (Terser).
 *
 * Mantém o código-fonte original 100% limpo e legível em static/
 * e gera os bundles de produção super compactados e otimizados em dist/:
 *   - dist/widget.js & dist/widget.min.js (Minificado)
 *   - dist/iris.js & dist/iris.min.js (Minificado)
 *   - dist/index.js (CJS) & dist/index.mjs (ESM)
 *   - dist/react.js & dist/react.mjs (React Component & Hook)
 *   - dist/index.d.ts & dist/react.d.ts (TypeScript Definitions)
 */
const fs = require('fs');
const path = require('path');

let terser = null;
try {
  terser = require('terser');
} catch (e) {
  // Fallback se terser não estiver instalado
}

const ROOT = path.resolve(__dirname, '..');            // packages/widget
const SRC = path.resolve(__dirname, '..', '..', '..', 'static'); // static/
const DIST = path.join(ROOT, 'dist');

fs.mkdirSync(DIST, { recursive: true });

async function minifyCode(content, filename) {
  if (!terser) return content;
  try {
    const result = await terser.minify(content, {
      compress: {
        passes: 3,
        drop_debugger: true,
        drop_console: true,
        dead_code: true,
        join_vars: true,
        hoist_vars: true,
        collapse_vars: true,
        sequences: true,
        conditionals: true,
        booleans: true,
        evaluate: true,
        reduce_vars: true,
        toplevel: false
      },
      mangle: {
        toplevel: false,
        reserved: ['IrisBot', 'QuickBit', 'QBWidget', 'Iris', 'IrisChat', 'IrisExpressions', 'IrisRenderer', 'IrisSpeech', 'IrisSkins', 'IrisParticles', 'IrisAnimations']
      },
      format: {
        comments: false,
        keep_quoted_props: false
      }
    });
    return result.code || content;
  } catch (err) {
    console.warn(`[Aviso] Falha ao minificar ${filename}, usando original:`, err.message);
    return content;
  }
}

async function main() {
  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  const CDN_URL = `https://unpkg.com/@iris-bot/widget@${pkg.version}/dist/widget.js`;

  // 1. Processar e minificar assets (widget.js e iris.js)
  for (const file of ['widget.js', 'iris.js']) {
    const src = path.join(SRC, file);
    if (!fs.existsSync(src)) {
      console.error(`✗ Asset não encontrado: ${src}`);
      process.exit(1);
    }
    const raw = fs.readFileSync(src, 'utf8');
    const minified = await minifyCode(raw, file);
    
    // Salva a versão minificada em dist/
    fs.writeFileSync(path.join(DIST, file), minified);
    // Também gera o alias .min.js no dist/ e no static/
    const minName = file.replace('.js', '.min.js');
    fs.writeFileSync(path.join(DIST, minName), minified);
    fs.writeFileSync(path.join(SRC, minName), minified);
    
    const origSize = (Buffer.byteLength(raw, 'utf8') / 1024).toFixed(1);
    const minSize = (Buffer.byteLength(minified, 'utf8') / 1024).toFixed(1);
    const savings = Math.round((1 - (minSize / origSize)) * 100);
    console.log(`✓ ${file}: ${origSize}KB → ${minSize}KB (economia de ${savings}%)`);
  }

  // 2. Core Loader & API Implementation
  const CORE_LOADER = `// Iris-Bot Widget — Universal Browser & SSR-Safe Loader
'use strict';

var DEFAULT_CDN_URL = <%= CDN_URL %>;
var DEFAULT_API_URL = 'https://api.quickbit.live/api/v1';

var _cached = null;
var _pending = null;
var _currentUrl = null;

function _stripApiSuffix(url) {
  return String(url || '').replace(/\\/+$/, '').replace(/\\/api(\\/v\\d+)?$/i, '');
}

function _resolveScriptUrl(opts) {
  var o = opts || {};
  if (o.scriptUrl) return o.scriptUrl;
  if (o.apiMode === 'engine') return DEFAULT_CDN_URL;
  if (o.apiUrl) {
    var base = _stripApiSuffix(o.apiUrl);
    return base ? base + '/widget.js' : DEFAULT_CDN_URL;
  }
  if (typeof window !== 'undefined' && window.location && window.location.origin) {
    if (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1') {
      return window.location.origin + '/widget.js';
    }
  }
  return DEFAULT_CDN_URL;
}

function _loadWidget(scriptUrl) {
  if (typeof window === 'undefined' || typeof document === 'undefined') {
    return Promise.resolve({
      init: function () {},
      setConfig: function () {},
      destroy: function () {},
      track: function () {},
      show: function () {},
      hide: function () {},
      setAnonymousId: function () {}
    });
  }
  if (_cached) return Promise.resolve(_cached);
  if (window.IrisBot || window.QuickBit || window.QBWidget) {
    _cached = window.IrisBot || window.QuickBit || window.QBWidget;
    return Promise.resolve(_cached);
  }
  if (_pending) return _pending;

  _pending = new Promise(function (resolve, reject) {
    var s = document.createElement('script');
    s.src = scriptUrl;
    s.async = true;
    s.onload = function () {
      _pending = null;
      _cached = window.IrisBot || window.QuickBit || window.QBWidget;
      if (!_cached) {
        reject(new Error('[Iris-Bot] widget.js carregado sem API.'));
        return;
      }
      resolve(_cached);
    };
    s.onerror = function () {
      _pending = null;
      reject(new Error('[Iris-Bot] Falha ao carregar ' + scriptUrl));
    };
    document.head.appendChild(s);
  });

  return _pending;
}

function _effectiveUrl(opts) {
  var o = opts || {};
  if (o.scriptUrl || o.apiUrl) _currentUrl = _resolveScriptUrl(o);
  return _currentUrl || _resolveScriptUrl(null);
}

function _call(opts, method, args) {
  return _loadWidget(_effectiveUrl(opts)).then(function (w) {
    if (w && typeof w[method] === 'function') {
      w[method].apply(w, args || []);
    }
    return w;
  });
}

var API = {
  init: function (opts) {
    var o = Object.assign({}, opts);
    if (!o.apiUrl && typeof window !== 'undefined' && window.location) {
      if (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1') {
        o.apiUrl = window.location.origin + '/api/v1';
      }
    }
    return _call(o, 'init', [o]);
  },
  setConfig: function (opts) { return _call(opts, 'setConfig', [opts]); },
  track: function (feature, action, outcome, metadata) { return _call(null, 'track', [feature, action, outcome, metadata]); },
  show: function () { return _call(null, 'show', []); },
  hide: function () { return _call(null, 'hide', []); },
  destroy: function () { return _call(null, 'destroy', []); },
  setAnonymousId: function (id) { return _call(null, 'setAnonymousId', [id]); },
  ready: function (opts) { return _loadWidget(_effectiveUrl(opts)); }
};

function QuickBitWidget(props) {
  if (typeof window === 'undefined') return null;
  var React = window.React;
  try {
    if (!React && typeof require === 'function') {
      React = require('react');
    }
  } catch (e) {}

  if (React && typeof React.useEffect === 'function') {
    React.useEffect(function () {
      if (props && (props.apiKey || props.workspaceId)) {
        API.init(props);
      }
      return function () {
        API.destroy();
      };
    }, [
      props ? props.apiKey : null,
      props ? props.apiUrl : null,
      props ? props.apiMode : null,
      props ? props.position : null,
      props ? props.theme : null
    ]);
  }
  return null;
}

function useQuickBit() {
  return {
    init: API.init,
    show: API.show,
    hide: API.hide,
    track: API.track,
    setConfig: API.setConfig,
    destroy: API.destroy,
    ready: API.ready,
  };
}
`;

  // 3. CJS output
  const cjs = CORE_LOADER.replace('<%= CDN_URL %>', JSON.stringify(CDN_URL)) + `
API.IrisBot = API;
API.QuickBit = API;
API.Iris = API;
API.IrisBotWidget = QuickBitWidget;
API.QuickBitWidget = QuickBitWidget;
API.IrisWidget = QuickBitWidget;
API.useIrisBot = useQuickBit;
API.useQuickBit = useQuickBit;
API.useIris = useQuickBit;

module.exports = API;
module.exports.default = API;
module.exports.IrisBot = API;
module.exports.QuickBit = API;
module.exports.Iris = API;
module.exports.init = API.init;
module.exports.setConfig = API.setConfig;
module.exports.track = API.track;
module.exports.show = API.show;
module.exports.hide = API.hide;
module.exports.destroy = API.destroy;
module.exports.setAnonymousId = API.setAnonymousId;
module.exports.ready = API.ready;
module.exports.IrisBotWidget = QuickBitWidget;
module.exports.QuickBitWidget = QuickBitWidget;
module.exports.IrisWidget = QuickBitWidget;
module.exports.useIrisBot = useQuickBit;
module.exports.useQuickBit = useQuickBit;
module.exports.useIris = useQuickBit;
`;

  // 4. ESM output
  const esm = CORE_LOADER.replace('<%= CDN_URL %>', JSON.stringify(CDN_URL)) + `
export const init = API.init;
export const setConfig = API.setConfig;
export const track = API.track;
export const show = API.show;
export const hide = API.hide;
export const destroy = API.destroy;
export const setAnonymousId = API.setAnonymousId;
export const ready = API.ready;

export const IrisBot = API;
export const QuickBit = API;
export const Iris = API;

const IrisBotWidget = QuickBitWidget;
const IrisWidget = QuickBitWidget;
const useIrisBot = useQuickBit;
const useIris = useQuickBit;
export { IrisBotWidget, QuickBitWidget, IrisWidget, useIrisBot, useQuickBit, useIris };

export default API;
`;

  // 5. TypeScript declarations
  const dts = `import type React from 'react';

export interface QuickBitOptions {
  /**
   * Your project API key (e.g. 'qbe_live_xxx').
   */
  apiKey?: string;
  /** Select 'engine' to connect to the standalone open-source Engine API. */
  apiMode?: 'quickbit' | 'engine';
  /**
   * API base URL. In engine mode, use the Engine server origin.
   */
  apiUrl?: string;
  /**
   * Custom script URL if self-hosting widget.js.
   */
  scriptUrl?: string;
  /**
   * Anonymous ID to identify user sessions.
   */
  anonymousId?: string;
  /**
   * Widget placement on the screen. Defaults to 'right'.
   */
  position?: 'left' | 'right';
  /**
   * Theme mode. Defaults to 'dark'.
   */
  theme?: 'dark' | 'light';
  /**
   * Custom brand primary color hex (e.g. '#8a6cff').
   */
  primaryColor?: string;
  /**
   * Legacy workspace ID.
   */
  workspaceId?: string;
}

export interface QuickBitApi {
  init(opts?: QuickBitOptions): Promise<QuickBitApi>;
  setConfig(opts?: QuickBitOptions): Promise<QuickBitApi>;
  destroy(): Promise<QuickBitApi>;
  track(feature: string, action: string, outcome: string, metadata?: Record<string, unknown>): Promise<QuickBitApi>;
  show(): Promise<QuickBitApi>;
  hide(): Promise<QuickBitApi>;
  setAnonymousId(id: string): Promise<QuickBitApi>;
  ready(opts?: QuickBitOptions): Promise<QuickBitApi>;
}

export declare const init: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
export declare const setConfig: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
export declare const track: (feature: string, action: string, outcome: string, metadata?: Record<string, unknown>) => Promise<QuickBitApi>;
export declare const show: () => Promise<QuickBitApi>;
export declare const hide: () => Promise<QuickBitApi>;
export declare const destroy: () => Promise<QuickBitApi>;
export declare const setAnonymousId: (id: string) => Promise<QuickBitApi>;
export declare const ready: (opts?: QuickBitOptions) => Promise<QuickBitApi>;

/**
 * Drop-in React component for Next.js, Remix, and React apps.
 * Automatically mounts on load and cleans up on unmount.
 *
 * @example
 * \`\`\`tsx
 * <IrisBotWidget apiKey="qbe_live_xxx" position="right" />
 * \`\`\`
 */
export declare const IrisBotWidget: (props: QuickBitOptions) => React.ReactElement | null;
export declare const QuickBitWidget: (props: QuickBitOptions) => React.ReactElement | null;
export declare const IrisWidget: (props: QuickBitOptions) => React.ReactElement | null;

/**
 * React Hook for controlling the Iris widget programmatically.
 *
 * @example
 * \`\`\`tsx
 * const { show, hide, track } = useQuickBit();
 * \`\`\`
 */
export declare function useQuickBit(): {
  init: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
  show: () => Promise<QuickBitApi>;
  hide: () => Promise<QuickBitApi>;
  track: (feature: string, action: string, outcome: string, metadata?: Record<string, unknown>) => Promise<QuickBitApi>;
  setConfig: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
  destroy: () => Promise<QuickBitApi>;
  ready: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
};
export declare const useIris: typeof useQuickBit;
export declare const useIrisBot: typeof useQuickBit;

export declare const IrisBot: QuickBitApi;
export declare const QuickBit: QuickBitApi;
export declare const Iris: QuickBitApi;
declare const _default: QuickBitApi;
export default _default;
`;

  // Write core files
  fs.writeFileSync(path.join(DIST, 'index.js'), cjs);
  fs.writeFileSync(path.join(DIST, 'index.mjs'), esm);
  fs.writeFileSync(path.join(DIST, 'index.d.ts'), dts);

  // Write ./react entry point files
  const reactCjs = `'use strict';
const main = require('./index.js');
module.exports = {
  IrisBotWidget: main.IrisBotWidget,
  QuickBitWidget: main.QuickBitWidget,
  IrisWidget: main.IrisWidget,
  useIrisBot: main.useIrisBot,
  useQuickBit: main.useQuickBit,
  useIris: main.useIris,
  default: main.IrisBotWidget
};
`;

  const reactEsm = `import main, { IrisBotWidget as IBW, QuickBitWidget as QW, IrisWidget as IW, useIrisBot as uIB, useQuickBit as uQB, useIris as uI } from './index.mjs';
export const IrisBotWidget = IBW;
export const QuickBitWidget = QW;
export const IrisWidget = IW;
export const useIrisBot = uIB;
export const useQuickBit = uQB;
export const useIris = uI;
export default IBW;
`;

  const reactDts = `import type React from 'react';
import type { QuickBitOptions, QuickBitApi } from './index';

export declare const IrisBotWidget: (props: QuickBitOptions) => React.ReactElement | null;
export declare const QuickBitWidget: (props: QuickBitOptions) => React.ReactElement | null;
export declare const IrisWidget: (props: QuickBitOptions) => React.ReactElement | null;
export declare function useQuickBit(): {
  init: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
  show: () => Promise<QuickBitApi>;
  hide: () => Promise<QuickBitApi>;
  track: (feature: string, action: string, outcome: string, metadata?: Record<string, unknown>) => Promise<QuickBitApi>;
  setConfig: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
  destroy: () => Promise<QuickBitApi>;
  ready: (opts?: QuickBitOptions) => Promise<QuickBitApi>;
};
export declare const useIris: typeof useQuickBit;
export declare const useIrisBot: typeof useQuickBit;
export default IrisBotWidget;
`;

  fs.writeFileSync(path.join(DIST, 'react.js'), reactCjs);
  fs.writeFileSync(path.join(DIST, 'react.mjs'), reactEsm);
  fs.writeFileSync(path.join(DIST, 'react.d.ts'), reactDts);

  console.log('✓ dist/index.js (CJS) & dist/index.mjs (ESM)');
  console.log('✓ dist/react.js & dist/react.mjs (React Support)');
  console.log('✓ dist/index.d.ts & dist/react.d.ts (TypeScript Definitions)');
  console.log(`  CDN default: ${CDN_URL}`);
  console.log('✓ Pacote pronto em ' + DIST);
}

main().catch(err => {
  console.error('✗ Erro no build:', err);
  process.exit(1);
});
