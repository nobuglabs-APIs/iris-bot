#!/usr/bin/env node
/**
 * IRIS Build Script
 * Combines all modules into a single optimized file.
 * 
 * Usage: node build.js
 * Output: ../iris.js (single file)
 */

const fs = require('fs');
const path = require('path');

const MODULES = [
  'utils.js',
  'particles.js',
  'speech.js',
  'expressions.js',
  'skins.js',
  'renderer.js',
  'animations.js',
  'chat.js',
  'reactions.js',
  'index.js',
];

const OUTPUT = path.join(__dirname, '..', 'iris.js');
const HEADER = '/* QuickBit Mascot — IRIS Modular engine v3 (~4KB gzipped) */\n';

let output = HEADER + '(function () {\n  \'use strict\';\n\n';

for (const mod of MODULES) {
  const filePath = path.join(__dirname, mod);
  if (fs.existsSync(filePath)) {
    let content = fs.readFileSync(filePath, 'utf8');
    // Remove IIFE wrappers and 'use strict' from individual modules
    content = content.replace(/\(function\s*\(\)\s*\{[\s\S]*?'use strict';\s*/g, '');
    content = content.replace(/\}\)\(\);?\s*$/g, '');
    output += `  // ── ${mod.replace('.js', '')} ──────────────────────────────────\n`;
    output += content + '\n\n';
  }
}

output += '})();\n';

fs.writeFileSync(OUTPUT, output, 'utf8');

const stats = {
  modules: MODULES.length,
  output: OUTPUT,
  size: fs.statSync(OUTPUT).size,
};

console.log(`✓ Built IRIS mascot engine`);
console.log(`  Modules: ${stats.modules}`);
console.log(`  Output: ${stats.output}`);
console.log(`  Size: ${(stats.size / 1024).toFixed(1)}KB`);
