#!/usr/bin/env node
/**
 * Release do quickbit-widget (npm).
 *
 * Fluxo completo de publicação de uma versão nova:
 *   1. Rebuild — recopia widget.js/iris.js do static/ para o dist/ (npm run build)
 *   2. Version bump — patch | minor | major no package.json (sem tocar no git)
 *   3. Publish — npm publish (usa o token configurado via .npmrc / npm config set)
 *
 * O código universal do widget vive em static/widget.js (+ static/iris.js).
 * Este script garante que o pacote npm SEMPRE embute a cópia mais recente
 * desses arquivos — nunca publica código velho.
 *
 * Uso (a partir de packages/quickbit-widget/):
 *   npm run release                 → bump patch (0.1.0 → 0.1.1) + build + publish
 *   npm run release -- minor        → bump minor (0.1.0 → 0.2.0) + build + publish
 *   npm run release -- major        → bump major (0.1.0 → 2.0.0) + build + publish
 *   npm run release -- --dry-run    → build + simula o publish, SEM bump e SEM publicar
 */
'use strict';

const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const PKG_PATH = path.join(ROOT, 'package.json');

const args = process.argv.slice(2);
const bump = args.find((a) => ['patch', 'minor', 'major'].includes(a)) || 'patch';
const dryRun = args.includes('--dry-run');

function run(cmd, cmdArgs) {
  console.log(`\n→ ${cmd} ${cmdArgs.join(' ')}`);
  const r = spawnSync(cmd, cmdArgs, { stdio: 'inherit', cwd: ROOT, shell: true });
  if (r.status !== 0) {
    console.error(`✗ Falhou: ${cmd} ${cmdArgs.join(' ')}`);
    process.exit(r.status || 1);
  }
}

function nextVersion(current, type) {
  const [maj, min, pat] = current.split('.').map(Number);
  if (type === 'major') return `${maj + 1}.0.0`;
  if (type === 'minor') return `${maj}.${min + 1}.0`;
  return `${maj}.${min}.${pat + 1}`;
}

// 1. Version bump (antes do build para o CDN default levar a versão nova)
const pkg = JSON.parse(fs.readFileSync(PKG_PATH, 'utf8'));
const next = nextVersion(pkg.version, bump);

if (dryRun) {
  console.log(`\nℹ️  [dry-run] NÃO vou mudar a versão (${pkg.version} → ${next}) nem publicar.`);
} else {
  pkg.version = next;
  fs.writeFileSync(PKG_PATH, JSON.stringify(pkg, null, 2) + '\n');
  console.log(`\n✓ Versão: ${pkg.version} → ${next}`);
}

// 2. Rebuild (garante que dist/ tem o widget.js/iris.js mais recente e a
//    versão nova no CDN default)
run('npm', ['run', 'build']);

// 3. Publish
const publishArgs = ['publish', '--access', 'public'];
const otpArg = args.find((a) => a.startsWith('--otp='));
if (otpArg) publishArgs.push(otpArg);
if (dryRun) publishArgs.push('--dry-run');
run('npm', publishArgs);

if (dryRun) {
  console.log('\nℹ️  [dry-run] Nada foi publicado. Rode `npm run release` para publicar de verdade.');
} else {
  console.log(`\n🎉 Publicado quickbit-widget@${next}!`);
}
