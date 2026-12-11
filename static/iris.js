/* Iris-Bot Mascot — IRIS Modular engine v3 (~4KB gzipped) */
(function () {
  'use strict';

  // ── utils ──────────────────────────────────
/* IRIS Utils — Helper functions (~30 lines) */
var IrisUtils = {
  circle: function (ctx, x, y, r) {
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
  },

  ellipse: function (ctx, x, y, rx, ry) {
    ctx.beginPath();
    ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
  },

  ellipseFilled: function (ctx, x, y, rx, ry) {
    ctx.beginPath();
    ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
    ctx.fill();
  },

  arc: function (ctx, x, y, r, s, e) {
    ctx.beginPath();
    ctx.arc(x, y, r, s, e);
  },

  roundRect: function (ctx, x, y, w, h, r) {
    r = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.arcTo(x + w, y, x + w, y + r, r);
    ctx.lineTo(x + w, y + h - r);
    ctx.arcTo(x + w, y + h, x + w - r, y + h, r);
    ctx.lineTo(x + r, y + h);
    ctx.arcTo(x, y + h, x, y + h - r, r);
    ctx.lineTo(x, y + r);
    ctx.arcTo(x, y, x + r, y, r);
    ctx.closePath();
  }
};


  // ── particles ──────────────────────────────────
/* IRIS Particles — Particle system with Zzz support */
var IrisParticles = {
  create: function (type, count, x, y, colors) {
    type = type || 'sparkle';
    count = count || 12;
    var particles = [];
    for (var i = 0; i < count; i++) {
      var p = {
        x: x + (Math.random() - 0.5) * 40,
        y: y - 10 + (Math.random() - 0.5) * 20,
        vx: (Math.random() - 0.5) * 80,
        vy: -Math.random() * 80 - 20,
        life: 1,
        decay: 0.01 + Math.random() * 0.02,
        size: 2 + Math.random() * 3,
        color: type === 'heart' ? colors.pink : type === 'star' ? colors.yellow : colors.primary,
        type: type,
      };

      // Zzz-specific setup
      if (type === 'zzz') {
        p.x = x + 20 + Math.random() * 30;
        p.y = y - 60 - Math.random() * 20;
        p.vx = (Math.random() - 0.5) * 4;
        p.vy = -12 - Math.random() * 10;
        p.size = 10 + Math.random() * 8;
        p.decay = 0.006 + Math.random() * 0.004;
        p.color = colors.primary;
        p.zzzIndex = Math.floor(Math.random() * 3); // z, Z, Z (growing)
        p.zzzTimer = 0;
      }

      particles.push(p);
    }
    return particles;
  },

  update: function (particles, dt) {
    for (var i = particles.length - 1; i >= 0; i--) {
      var p = particles[i];

      if (p.type === 'zzz') {
        // Zzz float up slowly with wobble
        p.x += p.vx * dt + Math.sin(p.zzzTimer * 2) * 0.3;
        p.y += p.vy * dt;
        p.zzzTimer += dt;
        p.life -= p.decay;
        // Slight wobble grows over time
        p.x += Math.sin(p.zzzTimer * 1.5) * 0.5 * dt * 10;
      } else {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.vy += 60 * dt;
        p.life -= p.decay;
      }

      if (p.life <= 0) particles.splice(i, 1);
    }
  },

  draw: function (ctx, particles) {
    for (var i = 0; i < particles.length; i++) {
      var p = particles[i];
      ctx.globalAlpha = p.life;
      ctx.fillStyle = p.color;

      if (p.type === 'zzz') {
        // Draw Zzz as floating letters (z → Z → Z, growing)
        var zChar = p.zzzIndex === 0 ? 'z' : (p.zzzIndex === 1 ? 'Z' : 'Z');
        var fontSize = p.size * (0.8 + 0.2 * (1 - p.life)); // grow slightly as they rise
        ctx.font = fontSize + 'px system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(zChar, p.x, p.y);
        // Subtle glow
        ctx.shadowColor = p.color;
        ctx.shadowBlur = 4;
        ctx.fillText(zChar, p.x, p.y);
        ctx.shadowBlur = 0;
      } else if (p.type === 'heart') {
        ctx.beginPath();
        ctx.moveTo(p.x, p.y + 2);
        ctx.bezierCurveTo(p.x - 3, p.y - 2, p.x - 5, p.y + 1, p.x, p.y + 4);
        ctx.bezierCurveTo(p.x + 5, p.y + 1, p.x + 3, p.y - 2, p.x, p.y + 2);
        ctx.fill();
      } else {
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.size * p.life, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.globalAlpha = 1;
  }
};


  // ── speech ──────────────────────────────────
/* IRIS Speech — Bubble speech rendering (~60 lines) */
var IrisSpeech = {
  create: function (text, duration) {
    var cleanText = (text || '').replace(/\*\*/g, '').replace(/\*/g, '');
    return { text: cleanText, alpha: 1, timer: 0, duration: duration || 4000 };
  },

  update: function (bubble, dt) {
    if (!bubble) return null;
    bubble.timer += dt * 1000;
    if (bubble.timer >= bubble.duration) return null;
    return bubble;
  },

  draw: function (ctx, bubble, primaryColor) {
    if (!bubble) return;
    ctx.font = '12px system-ui, -apple-system, sans-serif';

    var maxW = 220;
    var px = 12, py = 8, lh = 16;
    var maxTextW = maxW - px * 2;

    // Quebra automática de linha: antes, textos longos do chat (sem "\n")
    // estouravam a largura fixa da bolha. Agora quebramos por largura real.
    var rawLines = bubble.text.split('\n');
    var lines = [];
    for (var r = 0; r < rawLines.length; r++) {
      var words = rawLines[r].split(' ');
      var current = '';
      for (var w = 0; w < words.length; w++) {
        var test = current ? current + ' ' + words[w] : words[w];
        if (current && ctx.measureText(test).width > maxTextW) {
          lines.push(current);
          current = words[w];
        } else {
          current = test;
        }
      }
      lines.push(current);
    }
    // Bolhas muito longas viram texto truncado — o resto continua disponível no chat
    var maxLines = 6;
    if (lines.length > maxLines) {
      lines = lines.slice(0, maxLines);
      lines[maxLines - 1] = lines[maxLines - 1].replace(/\s+$/, '') + '…';
    }

    var mw = 0;
    for (var i = 0; i < lines.length; i++) {
      var lw = ctx.measureText(lines[i]).width;
      if (lw > mw) mw = lw;
    }

    var bw = Math.min(Math.max(mw + px * 2, 80), maxW);
    var bh = lines.length * lh + py * 2;
    var bx = -70, by = -100 - bh;

    // Bubble background
    ctx.save();
    ctx.globalAlpha = bubble.alpha;
    ctx.shadowColor = 'rgba(20,10,40,0.15)';
    ctx.shadowBlur = 10;
    ctx.shadowOffsetY = 3;
    IrisUtils.roundRect(ctx, bx, by, bw, bh, 12);
    ctx.fillStyle = '#ffffff';
    ctx.fill();
    ctx.restore();

    // Border
    ctx.shadowColor = 'transparent';
    ctx.strokeStyle = primaryColor;
    ctx.lineWidth = 1;
    ctx.globalAlpha = 0.2 * bubble.alpha;
    IrisUtils.roundRect(ctx, bx, by, bw, bh, 12);
    ctx.stroke();
    ctx.globalAlpha = 1;

    // Text
    ctx.fillStyle = '#2a1f4d';
    ctx.globalAlpha = bubble.alpha;
    ctx.textAlign = 'left';
    ctx.textBaseline = 'top';
    for (var j = 0; j < lines.length; j++) {
      ctx.fillText(lines[j], bx + px, by + py + j * lh);
    }
    ctx.globalAlpha = 1;

    // Triangle pointer
    ctx.fillStyle = '#ffffff';
    ctx.globalAlpha = bubble.alpha;
    ctx.beginPath();
    ctx.moveTo(-10, by + bh);
    ctx.lineTo(-6, by + bh + 7);
    ctx.lineTo(-2, by + bh);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;

    ctx.strokeStyle = primaryColor;
    ctx.lineWidth = 1;
    ctx.globalAlpha = 0.2 * bubble.alpha;
    ctx.beginPath();
    ctx.moveTo(-10, by + bh);
    ctx.lineTo(-6, by + bh + 7);
    ctx.lineTo(-2, by + bh);
    ctx.closePath();
    ctx.stroke();
    ctx.globalAlpha = 1;
  }
};


  // ── expressions ──────────────────────────────────
/* IRIS Expressions — Expression state management (~40 lines) */
var IrisExpressions = {
  create: function () {
    return {
      current: 'happy',
      states: {
        happy: true, sad: false, surprised: false, angry: false,
        thinking: false, sleepy: false, love: false, playful: false,
        cool: false, dizzy: false, wave: false,
      }
    };
  },

  set: function (expr, state, iris) {
    // Reset all states
    for (var k in state.states) state.states[k] = false;
    state.states.happy = true;
    state.current = 'happy';

    if (!expr || expr === 'happy' || expr === 'neutral') return;

    state.states.happy = false;
    state.current = expr;

    switch (expr) {
      case 'sad': state.states.sad = true; break;
      case 'surprised': state.states.surprised = true; break;
      case 'angry': state.states.angry = true; break;
      case 'thinking': state.states.thinking = true; break;
      case 'sleepy': state.states.sleepy = true; break;
      case 'love': state.states.love = true; break;
      case 'playful':
        state.states.playful = true;
        state.states.happy = true;
        if (iris) iris._jump();
        break;
      case 'cool': state.states.cool = true; break;
      case 'dizzy': state.states.dizzy = true; break;
      case 'wave':
        state.states.wave = true;
        state.states.happy = true;
        break;
    }
  }
};


  // ── skins ──────────────────────────────────
/* IRIS Skins — Skin colors and accessories (~250 lines) */
var IrisSkins = {
  apply: function (skin, colors) {
    var original = JSON.parse(JSON.stringify(colors));
    switch (skin) {
      case 'reaper':
      case 'death':
        colors.body = '#1a1a1f'; colors.primary = '#ff3333'; colors.primaryDark = '#990000'; colors.screen = '#050508'; break;
      case 'wizard':
        colors.body = '#2c1a6b'; colors.primary = '#ffd700'; colors.primaryDark = '#b8860b'; break;
      case 'halloween':
        colors.body = '#ff7f50'; colors.primary = '#2d3436'; colors.primaryDark = '#000000'; break;
      case 'cyberpunk':
        colors.body = '#09090e'; colors.primary = '#00ffcc'; colors.primaryDark = '#ff007f'; colors.screenGlow = 'rgba(0,255,204,0.2)'; break;
      case 'steampunk':
        colors.body = '#e67e22'; colors.primary = '#d35400'; colors.primaryDark = '#8e44ad'; break;
      case 'golden':
        colors.body = '#f1c40f'; colors.primary = '#ffffff'; colors.primaryDark = '#f39c12'; break;
      case 'detective':
        colors.body = '#ecf0f1'; colors.primary = '#7f8c8d'; colors.primaryDark = '#2c3e50'; break;
      case 'astronaut':
        colors.body = '#ffffff'; colors.primary = '#2980b9'; colors.primaryDark = '#2c3e50'; break;
      case 'christmas':
        colors.body = '#ffffff'; colors.primary = '#c0392b'; colors.primaryDark = '#27ae60'; break;
      case 'doctor':
        colors.body = '#ffffff'; colors.primary = '#0984e3'; colors.primaryDark = '#74b9ff'; break;
      case 'gamer':
        colors.body = '#1a1a24'; colors.primary = '#00ffcc'; colors.primaryDark = '#ff007f'; colors.screen = '#0d0d12'; break;
      case 'electrician':
        colors.body = '#ffffff'; colors.primary = '#f1c40f'; colors.primaryDark = '#f39c12'; break;
      case 'singer':
        colors.body = '#2c3e50'; colors.primary = '#e74c3c'; colors.primaryDark = '#c0392b'; break;
      case 'model':
        colors.body = '#ffffff'; colors.primary = '#e84393'; colors.primaryDark = '#fd79a8'; break;
      case 'saas':
        colors.body = '#f5f6fa'; colors.primary = '#00a8ff'; colors.primaryDark = '#0097e6'; break;
      case 'toy':
        colors.body = '#fbc531'; colors.primary = '#44bd32'; colors.primaryDark = '#487eb0'; break;
    }
    return original;
  },

  drawBack: function (ctx, skin, colors, breath) {
    if (skin === 'toy') {
      ctx.save();
      ctx.translate(-35, 34);
      ctx.rotate(breath * 0.8);
      ctx.strokeStyle = '#7f8c8d'; ctx.lineWidth = 4; ctx.lineCap = 'round';
      ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(-12, 0); ctx.stroke();
      IrisUtils.circle(ctx, -18, -6, 6); ctx.stroke();
      IrisUtils.circle(ctx, -18, 6, 6); ctx.stroke();
      ctx.restore();
    }
  },

  drawFront: function (ctx, skin, colors, breath) {
    switch (skin) {
      case 'wizard':
        ctx.fillStyle = '#2c1a6b';
        ctx.beginPath(); ctx.moveTo(-36, -68); ctx.lineTo(0, -118); ctx.lineTo(36, -68); ctx.closePath(); ctx.fill();
        ctx.fillStyle = '#ffd700';
        IrisUtils.circle(ctx, -10, -85, 2); ctx.fill();
        IrisUtils.circle(ctx, 10, -80, 1.5); ctx.fill();
        IrisUtils.circle(ctx, 0, -100, 2.5); ctx.fill();
        ctx.strokeStyle = '#2c1a6b'; ctx.lineWidth = 8; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(-46, -68); ctx.lineTo(46, -68); ctx.stroke();
        ctx.strokeStyle = '#ffd700'; ctx.lineWidth = 3;
        ctx.beginPath(); ctx.moveTo(-34, -69); ctx.lineTo(34, -69); ctx.stroke();
        break;

      case 'christmas':
        ctx.fillStyle = '#c0392b';
        ctx.beginPath(); ctx.moveTo(-35, -68); ctx.bezierCurveTo(-20, -110, 20, -110, 25, -90);
        ctx.lineTo(35, -68); ctx.closePath(); ctx.fill();
        ctx.fillStyle = '#ffffff';
        IrisUtils.ellipseFilled(ctx, 0, -68, 38, 7);
        IrisUtils.circle(ctx, 28, -90, 8); ctx.fill();
        ctx.strokeStyle = '#27ae60'; ctx.lineWidth = 8; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(-24, 12); ctx.quadraticCurveTo(0, 22, 24, 12); ctx.stroke();
        ctx.strokeStyle = '#c0392b'; ctx.lineWidth = 6;
        ctx.beginPath(); ctx.moveTo(14, 14); ctx.lineTo(20, 36); ctx.stroke();
        break;

      case 'death':
      case 'reaper':
        ctx.fillStyle = '#0f0f12';
        ctx.beginPath(); ctx.arc(0, -35, 52, 0, Math.PI * 2); ctx.arc(0, -35, 40, 0, Math.PI * 2, true); ctx.fill();
        ctx.save();
        ctx.strokeStyle = '#5c4033'; ctx.lineWidth = 4.5; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(28, 62); ctx.lineTo(36, -68); ctx.stroke();
        ctx.fillStyle = '#b0bec5'; ctx.beginPath(); ctx.moveTo(36, -68);
        ctx.quadraticCurveTo(72, -90, 96, -66); ctx.quadraticCurveTo(62, -74, 36, -68); ctx.closePath(); ctx.fill();
        ctx.fillStyle = '#78909c'; ctx.beginPath(); ctx.moveTo(36, -68);
        ctx.quadraticCurveTo(62, -76, 88, -66); ctx.quadraticCurveTo(62, -74, 36, -68); ctx.closePath(); ctx.fill();
        ctx.strokeStyle = '#0f0f12'; ctx.lineWidth = 11; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(14, 26); ctx.lineTo(30, 10); ctx.stroke();
        ctx.strokeStyle = '#f4efe2'; ctx.lineWidth = 2.5;
        ctx.beginPath(); ctx.arc(30, 10, 3, 0, Math.PI * 2); ctx.stroke();
        ctx.beginPath(); ctx.arc(30, 13, 3, 0, Math.PI * 2); ctx.stroke();
        ctx.beginPath(); ctx.arc(30, 7, 3, 0, Math.PI * 2); ctx.stroke();
        ctx.restore();
        break;

      case 'halloween':
        ctx.fillStyle = '#27ae60'; ctx.beginPath();
        ctx.moveTo(-4, -74); ctx.quadraticCurveTo(-10, -90, -15, -88); ctx.quadraticCurveTo(-8, -84, 4, -74);
        ctx.closePath(); ctx.fill();
        break;

      case 'astronaut':
        ctx.strokeStyle = 'rgba(255,255,255,0.45)'; ctx.lineWidth = 3;
        IrisUtils.circle(ctx, 0, -36, 52); ctx.stroke();
        ctx.strokeStyle = 'rgba(255,255,255,0.25)'; ctx.lineWidth = 4;
        ctx.beginPath(); ctx.arc(0, -36, 46, -1.8, -0.6); ctx.stroke();
        ctx.fillStyle = '#d32f2f'; IrisUtils.circle(ctx, -14, 25, 4); ctx.fill();
        ctx.fillStyle = '#1976d2'; IrisUtils.circle(ctx, -6, 25, 4); ctx.fill();
        break;

      case 'steampunk':
        ctx.save(); ctx.translate(-32, -65); ctx.rotate(breath * 0.5);
        ctx.strokeStyle = '#d35400'; ctx.lineWidth = 2.5;
        IrisUtils.circle(ctx, 0, 0, 8); ctx.stroke();
        for (var ga = 0; ga < Math.PI * 2; ga += Math.PI / 4) {
          ctx.beginPath(); ctx.moveTo(Math.cos(ga) * 8, Math.sin(ga) * 8);
          ctx.lineTo(Math.cos(ga) * 11, Math.sin(ga) * 11); ctx.stroke();
        }
        ctx.restore();
        ctx.strokeStyle = '#d35400'; ctx.lineWidth = 2.5;
        IrisUtils.circle(ctx, -15, -38, 9); ctx.stroke();
        ctx.strokeStyle = 'rgba(230,126,34,0.3)'; ctx.fillStyle = 'rgba(230,126,34,0.15)';
        IrisUtils.circle(ctx, -15, -38, 8); ctx.fill(); ctx.stroke();
        ctx.strokeStyle = '#d35400'; ctx.lineWidth = 1.5;
        ctx.beginPath(); ctx.moveTo(-6, -38); ctx.quadraticCurveTo(-1, -48, 6, -42); ctx.stroke();
        break;

      case 'cyberpunk':
        ctx.strokeStyle = 'rgba(0,255,204,0.4)'; ctx.lineWidth = 1.5;
        ctx.beginPath(); ctx.arc(0, -36, 48, 0.2, 1.8); ctx.stroke();
        ctx.beginPath(); ctx.arc(0, -36, 48, Math.PI + 0.2, Math.PI + 1.8); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(-40, 30); ctx.lineTo(-20, 35); ctx.lineTo(-20, 50); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(40, 30); ctx.lineTo(20, 35); ctx.lineTo(20, 50); ctx.stroke();
        break;

      case 'doctor':
        ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 3.5;
        ctx.beginPath(); ctx.moveTo(-44, -64); ctx.lineTo(44, -64); ctx.stroke();
        ctx.fillStyle = '#bdc3c7'; ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 1.5;
        IrisUtils.circle(ctx, 0, -64, 7); ctx.fill(); ctx.stroke();
        ctx.fillStyle = '#ffffff'; IrisUtils.circle(ctx, -2, -66, 2.5); ctx.fill();
        ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 3;
        ctx.beginPath(); ctx.arc(0, 10, 20, 0.2, Math.PI - 0.2); ctx.stroke();
        ctx.fillStyle = '#bdc3c7'; IrisUtils.circle(ctx, 0, 30, 4.5); ctx.fill();
        break;

      case 'gamer':
        ctx.strokeStyle = '#ff007f'; ctx.lineWidth = 6;
        ctx.beginPath(); ctx.arc(0, -36, 49, Math.PI, 0); ctx.stroke();
        ctx.fillStyle = '#ff007f';
        IrisUtils.roundRect(ctx, -52, -48, 8, 20, 4); ctx.fill();
        IrisUtils.roundRect(ctx, 44, -48, 8, 20, 4); ctx.fill();
        ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 2.5;
        ctx.beginPath(); ctx.moveTo(46, -30); ctx.quadraticCurveTo(40, -18, 28, -20); ctx.stroke();
        break;

      case 'electrician':
        ctx.fillStyle = '#f1c40f';
        ctx.beginPath(); ctx.arc(0, -70, 35, Math.PI, 0); ctx.fill();
        ctx.strokeStyle = '#f39c12'; ctx.lineWidth = 6;
        ctx.beginPath(); ctx.moveTo(-44, -70); ctx.lineTo(44, -70); ctx.stroke();
        ctx.fillStyle = '#f39c12'; ctx.fillRect(-4, -98, 8, 28);
        ctx.strokeStyle = '#795548'; ctx.lineWidth = 5;
        ctx.beginPath(); ctx.moveTo(-28, 48); ctx.lineTo(28, 48); ctx.stroke();
        ctx.fillStyle = '#f1c40f'; ctx.fillRect(-6, 44, 12, 8);
        break;

      case 'singer':
        ctx.fillStyle = '#2d3436';
        IrisUtils.ellipseFilled(ctx, -14, -38, 12, 8);
        IrisUtils.ellipseFilled(ctx, 14, -38, 12, 8);
        ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 3;
        ctx.beginPath(); ctx.moveTo(-14, -42); ctx.lineTo(14, -42); ctx.stroke();
        ctx.strokeStyle = '#7f8c8d'; ctx.lineWidth = 3.5;
        ctx.beginPath(); ctx.moveTo(0, 75); ctx.lineTo(0, 15); ctx.stroke();
        ctx.fillStyle = '#bdc3c7'; ctx.strokeStyle = '#7f8c8d'; ctx.lineWidth = 1.5;
        IrisUtils.circle(ctx, 0, 10, 8); ctx.fill(); ctx.stroke();
        ctx.strokeStyle = '#2d3436'; ctx.lineWidth = 2;
        ctx.beginPath(); ctx.moveTo(-8, 10); ctx.lineTo(8, 10); ctx.stroke();
        break;

      case 'model':
        ctx.fillStyle = '#e84393'; ctx.beginPath();
        ctx.moveTo(-26, -42); ctx.lineTo(-4, -38); ctx.lineTo(-14, -30); ctx.closePath(); ctx.fill();
        ctx.moveTo(26, -42); ctx.lineTo(4, -38); ctx.lineTo(14, -30); ctx.closePath(); ctx.fill();
        ctx.fillStyle = '#2d3436';
        IrisUtils.ellipseFilled(ctx, -14, -35, 7, 5);
        IrisUtils.ellipseFilled(ctx, 14, -35, 7, 5);
        ctx.strokeStyle = '#fd79a8'; ctx.lineWidth = 9; ctx.lineCap = 'round';
        ctx.beginPath(); ctx.moveTo(-22, 16); ctx.quadraticCurveTo(0, 26, 22, 16); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(-16, 20); ctx.lineTo(-24, 48); ctx.stroke();
        break;

      case 'saas':
        ctx.strokeStyle = '#353b48'; ctx.lineWidth = 2.5;
        IrisUtils.ellipse(ctx, -14, -38, 10, 8); ctx.stroke();
        IrisUtils.ellipse(ctx, 14, -38, 10, 8); ctx.stroke();
        ctx.beginPath(); ctx.moveTo(-4, -38); ctx.lineTo(4, -38); ctx.stroke();
        ctx.fillStyle = '#00a8ff'; ctx.beginPath();
        ctx.moveTo(0, 12); ctx.lineTo(-5, 18); ctx.lineTo(-4, 38); ctx.lineTo(0, 44);
        ctx.lineTo(4, 38); ctx.lineTo(5, 18); ctx.closePath(); ctx.fill();
        break;

      case 'toy':
        ctx.fillStyle = 'rgba(255, 107, 107, 0.4)';
        IrisUtils.circle(ctx, -26, -26, 5); ctx.fill();
        IrisUtils.circle(ctx, 26, -26, 5); ctx.fill();
        break;
    }
  }
};


  // ── renderer ──────────────────────────────────
/* IRIS Renderer — Ultra-Clean Minimalist Mascot with Center 'Q' Emblem */
var IrisRenderer = {
  drawBody: function (ctx, colors, isWaving) {
    ctx.save();

    var primary = colors.primary || '#8a6cff';
    var hoodieColor = colors.body && colors.body !== '#ffffff' ? colors.body : '#181820';
    var hoodieDark = colors.body && colors.body !== '#ffffff' ? (colors.primaryDark || '#101015') : '#101015';

    // ── Floating Body (Smooth Minimalist Capsule Silhouette) ───────────────
    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.20)';
    ctx.shadowBlur = 12;
    ctx.shadowOffsetY = 5;

    ctx.beginPath();
    ctx.moveTo(-28, -6);
    // Smooth left contour down
    ctx.bezierCurveTo(-34, 16, -30, 40, -18, 54);
    // Soft floating rounded base
    ctx.bezierCurveTo(-6, 64, 8, 66, 18, 58);
    ctx.bezierCurveTo(24, 52, 22, 46, 16, 44);
    // Smooth right contour back up
    ctx.bezierCurveTo(28, 36, 34, 16, 28, -6);
    ctx.closePath();

    // Studio matte lighting
    var bodyGrad = ctx.createLinearGradient(-20, -10, 20, 60);
    bodyGrad.addColorStop(0, hoodieColor);
    bodyGrad.addColorStop(0.6, hoodieColor);
    bodyGrad.addColorStop(1, hoodieDark);
    ctx.fillStyle = bodyGrad;
    ctx.fill();
    ctx.restore();

    // ── Minimalist Left Arm (Resting seamlessly at side) ───────────────────
    ctx.save();
    ctx.fillStyle = hoodieColor;
    ctx.beginPath();
    ctx.moveTo(22, 4);
    ctx.quadraticCurveTo(31, 16, 23, 30);
    ctx.quadraticCurveTo(18, 32, 16, 24);
    ctx.quadraticCurveTo(18, 14, 16, 6);
    ctx.closePath();
    ctx.fill();

    // Minimal porcelain resting hand
    ctx.fillStyle = '#fff5ee';
    ctx.beginPath();
    ctx.arc(22.5, 31, 3.8, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    // ── Minimalist Right Arm (Resting at side when NOT waving) ─────────────
    if (!isWaving) {
      ctx.save();
      ctx.fillStyle = hoodieColor;
      ctx.beginPath();
      ctx.moveTo(-22, 4);
      ctx.quadraticCurveTo(-31, 16, -23, 30);
      ctx.quadraticCurveTo(-18, 32, -16, 24);
      ctx.quadraticCurveTo(-18, 14, -16, 6);
      ctx.closePath();
      ctx.fill();

      // Minimal porcelain resting hand
      ctx.fillStyle = '#fff5ee';
      ctx.beginPath();
      ctx.arc(-22.5, 31, 3.8, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }

    // ── Iconic Center Iris-Bot Emblem ──────────────────────────────────────
    ctx.save();
    var qX = 0, qY = 22, qR = 8.5;
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 2.4;
    ctx.lineCap = 'round';
    ctx.shadowColor = 'rgba(0, 0, 0, 0.25)';
    ctx.shadowBlur = 4;

    // 'Q' Circle
    ctx.beginPath();
    ctx.arc(qX, qY, qR, 0.35, Math.PI * 2 - 0.35);
    ctx.stroke();

    // 'Q' Diagonal Tail
    ctx.beginPath();
    ctx.moveTo(qX + 4.2, qY + 4.8);
    ctx.lineTo(qX + 9.5, qY + 11.2);
    ctx.stroke();
    ctx.restore();

    // ── Clean High-Neck Cowl Collar ────────────────────────────────────────
    ctx.save();
    ctx.shadowColor = 'rgba(0, 0, 0, 0.25)';
    ctx.shadowBlur = 6;
    ctx.shadowOffsetY = 3;

    ctx.beginPath();
    ctx.moveTo(-30, -10);
    ctx.quadraticCurveTo(-34, 4, -20, 8);
    ctx.quadraticCurveTo(0, 11, 20, 8);
    ctx.quadraticCurveTo(34, 4, 30, -10);
    ctx.quadraticCurveTo(18, -6, 0, -6);
    ctx.quadraticCurveTo(-18, -6, -30, -10);
    ctx.closePath();

    var collarGrad = ctx.createLinearGradient(0, -10, 0, 10);
    collarGrad.addColorStop(0, '#22222c');
    collarGrad.addColorStop(1, '#121218');
    ctx.fillStyle = collarGrad;
    ctx.fill();

    // Clean subtle center seam
    ctx.strokeStyle = '#0a0a0e';
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(0, -6);
    ctx.lineTo(0, 9);
    ctx.stroke();
    ctx.restore();

    ctx.restore();
  },

  drawHead: function (ctx, colors, earDip) {
    ctx.save();
    earDip = earDip || 0;

    // ── Round Animal / Bear Ears (Behind Hair) ──────────────────────────────
    for (var s = -1; s <= 1; s += 2) {
      var earX = s * 34;
      var earY = -66 + (s < 0 ? earDip * 15 : 0);

      // Outer ear (soft white with shading)
      ctx.save();
      ctx.shadowColor = 'rgba(0,0,0,0.12)';
      ctx.shadowBlur = 8;
      ctx.shadowOffsetY = 3;
      ctx.beginPath();
      ctx.arc(earX, earY, 15, 0, Math.PI * 2);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
      ctx.restore();

      // Inner ear (soft warm pastel pink)
      ctx.beginPath();
      ctx.arc(earX, earY + 1, 9, 0, Math.PI * 2);
      ctx.fillStyle = '#f5dcd5';
      ctx.fill();
    }

    // ── Back Hair Layer (Volume Behind Face) ────────────────────────────────
    ctx.fillStyle = '#ffffff';
    ctx.beginPath();
    ctx.arc(0, -48, 38, Math.PI, 0);
    ctx.fill();

    // ── Porcelain Chibi Face Base ──────────────────────────────────────────
    ctx.save();
    ctx.shadowColor = 'rgba(0,0,0,0.18)';
    ctx.shadowBlur = 10;
    ctx.shadowOffsetY = 4;

    ctx.beginPath();
    ctx.moveTo(-32, -54);
    ctx.quadraticCurveTo(-38, -32, -28, -14);
    ctx.quadraticCurveTo(0, -6, 28, -14);
    ctx.quadraticCurveTo(38, -32, 32, -54);
    ctx.quadraticCurveTo(0, -60, -32, -54);
    ctx.closePath();

    var skinGrad = ctx.createRadialGradient(0, -34, 8, 0, -34, 38);
    skinGrad.addColorStop(0, '#ffffff');
    skinGrad.addColorStop(0.7, '#fff4ee');
    skinGrad.addColorStop(1, '#fae8dc');
    ctx.fillStyle = skinGrad;
    ctx.fill();
    ctx.restore();

    // ── Rosy Cheeks Blush ──────────────────────────────────────────────────
    ctx.fillStyle = 'rgba(255, 135, 145, 0.26)';
    ctx.beginPath();
    ctx.ellipse(-21, -26, 7, 4.5, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.beginPath();
    ctx.ellipse(21, -26, 7, 4.5, 0, 0, Math.PI * 2);
    ctx.fill();

    // ── Fluffy Layered Spiky White Hair ────────────────────────────────────
    ctx.save();
    ctx.shadowColor = 'rgba(0,0,0,0.15)';
    ctx.shadowBlur = 6;
    ctx.shadowOffsetY = 2;

    // Layer 1: Spiky Crown & Side Tufts
    var hairLocks = [
      // Top crown spikes
      [[-8, -68], [-18, -88], [2, -74]],
      [[0, -70], [6, -92], [18, -72]],
      [[14, -68], [28, -85], [30, -64]],
      [[-16, -66], [-32, -82], [-26, -60]],
      // Left side locks
      [[-32, -56], [-46, -62], [-36, -42]],
      [[-36, -42], [-44, -38], [-32, -26]],
      // Right side locks
      [[32, -56], [46, -62], [36, -42]],
      [[36, -42], [44, -38], [32, -26]],
    ];

    ctx.fillStyle = '#ffffff';
    for (var i = 0; i < hairLocks.length; i++) {
      var lk = hairLocks[i];
      ctx.beginPath();
      ctx.moveTo(lk[0][0], lk[0][1]);
      ctx.quadraticCurveTo((lk[0][0] + lk[1][0]) / 2, (lk[0][1] + lk[1][1]) / 2, lk[1][0], lk[1][1]);
      ctx.quadraticCurveTo((lk[1][0] + lk[2][0]) / 2, (lk[1][1] + lk[2][1]) / 2, lk[2][0], lk[2][1]);
      ctx.closePath();
      ctx.fill();
    }

    // Layer 2: Front Bangs Framing the Face
    var frontBangs = [
      [[-30, -56], [-24, -40], [-16, -56]],
      [[-18, -58], [-10, -36], [-2, -58]],
      [[-4, -58], [4, -34], [12, -58]],
      [[10, -58], [20, -38], [28, -56]],
    ];

    ctx.fillStyle = '#ffffff';
    for (var b = 0; b < frontBangs.length; b++) {
      var bg = frontBangs[b];
      ctx.beginPath();
      ctx.moveTo(bg[0][0], bg[0][1]);
      ctx.lineTo(bg[1][0], bg[1][1]);
      ctx.lineTo(bg[2][0], bg[2][1]);
      ctx.closePath();
      ctx.fill();
    }
    ctx.restore();

    ctx.restore();
  },

  drawScreen: function (ctx, colors, skin) {
    // Clean character design
  },

  drawEyes: function (ctx, colors, skin, state, blink, lookX, lookY, blinkPhase, attention, breathVal, noticePulse) {
    ctx.save();
    var st = state.states || state;
    var primary = colors.primary || '#8a6cff';
    var dark = '#20202c';
    var lx = st.thinking ? 1.8 : (attention ? lookX * 0.35 : 0);
    var ly = st.thinking ? -1.2 : (attention ? lookY * 0.25 : 0);
    var lookPx = st.thinking ? 1.5 : (attention ? lookX * 0.12 : 0);
    var lookPy = st.thinking ? -1.8 : (attention ? lookY * 0.1 : 0);
    var eyeY = -32 + ly;
    var pw = noticePulse || 0;
    var eyes = [-15.5 + lx, 15.5 + lx];

    ctx.lineCap = 'round';

    function sclera(cx, cy) {
      ctx.beginPath();
      ctx.ellipse(cx, cy, 12 + pw, 13 + pw, 0, 0, Math.PI * 2);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
    }

    function iris(cx, cy, move) {
      var my = cy + lookPy + (move || 0);
      ctx.beginPath();
      ctx.ellipse(cx + lookPx, my, 6.2, 8.2, 0, 0, Math.PI * 2);
      ctx.fillStyle = primary;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(cx + lookPx, my + 1, 3, 0, Math.PI * 2);
      ctx.fillStyle = dark;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(cx + lookPx - 3.6, my - 3.4, 3.1, 0, Math.PI * 2);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
      ctx.beginPath();
      ctx.arc(cx + lookPx + 4.2, my + 3.6, 1.6, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(255,255,255,0.75)';
      ctx.fill();
    }

    function closedArc(cx, cy, r) {
      ctx.strokeStyle = '#3a3a4e';
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      ctx.arc(cx, cy, r || 8, Math.PI + 0.15, Math.PI * 2 - 0.15);
      ctx.stroke();
    }

    function heart(cx, cy) {
      var s = 7;
      ctx.save();
      ctx.translate(cx, cy);
      ctx.beginPath();
      ctx.moveTo(0, s * 0.6);
      ctx.bezierCurveTo(-s, -s * 0.1, -s * 0.55, -s * 0.9, 0, -s * 0.25);
      ctx.bezierCurveTo(s * 0.55, -s * 0.9, s, -s * 0.1, 0, s * 0.6);
      ctx.fillStyle = colors.pink || '#ff4081';
      ctx.fill();
      ctx.restore();
    }

    for (var i = 0; i < 2; i++) {
      var cx = eyes[i];

      if (st.surprised) {
        ctx.beginPath();
        ctx.ellipse(cx, eyeY - 1, 13.5 + pw * 2, 15 + pw * 2, 0, 0, Math.PI * 2);
        ctx.fillStyle = '#ffffff';
        ctx.fill();
        ctx.beginPath();
        ctx.arc(cx + lookPx, eyeY + 1.5, 4.5, 0, Math.PI * 2);
        ctx.fillStyle = dark;
        ctx.fill();
        ctx.beginPath();
        ctx.arc(cx + lookPx - 2.4, eyeY - 2.2, 2, 0, Math.PI * 2);
        ctx.fillStyle = '#ffffff';
        ctx.fill();
        continue;
      }

      if (st.sleepy) {
        ctx.strokeStyle = '#3a3a4e';
        ctx.lineWidth = 2.4;
        ctx.beginPath();
        ctx.arc(cx, eyeY + 1, 8, Math.PI * 0.08, Math.PI * 0.92);
        ctx.stroke();
        continue;
      }

      if (st.angry) {
        ctx.strokeStyle = dark;
        ctx.lineWidth = 3;
        ctx.beginPath();
        ctx.moveTo(cx - 7 - lookPx, eyeY - 4);
        ctx.lineTo(cx + 7 - lookPx, eyeY + 4);
        ctx.stroke();
        continue;
      }

      if (st.love) {
        heart(cx, eyeY + 1);
        continue;
      }

      if (st.cool) {
        sclera(cx, eyeY);
        iris(cx, eyeY + 1);
        ctx.strokeStyle = '#b8bfd0';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(cx - 10, eyeY - 6);
        ctx.lineTo(cx + 10, eyeY - 6);
        ctx.stroke();
        continue;
      }

      if (st.dizzy) {
        ctx.beginPath();
        ctx.ellipse(cx, eyeY, 11.5, 12, 0, 0, Math.PI * 2);
        ctx.fillStyle = '#ffffff';
        ctx.fill();
        ctx.save();
        ctx.translate(cx, eyeY + 1);
        ctx.strokeStyle = dark;
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        var turns = 2.4, steps = 36;
        for (var k = 0; k <= steps; k++) {
          var t = k / steps;
          var a = t * Math.PI * 2 * turns;
          var rr = t * 9.5;
          var spx = Math.cos(a) * rr, spy = Math.sin(a) * rr;
          if (k === 0) ctx.moveTo(spx, spy); else ctx.lineTo(spx, spy);
        }
        ctx.stroke();
        ctx.restore();
        continue;
      }

      if (st.thinking) {
        sclera(cx, eyeY);
        iris(cx, eyeY, -4.5);
        ctx.strokeStyle = '#b8bfd0';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(cx - 10, eyeY - 8);
        ctx.lineTo(cx + 10, eyeY - 8);
        ctx.stroke();
        continue;
      }

      if (blink) {
        closedArc(cx, eyeY, 8);
        continue;
      }

      if (st.playful && i === 0) {
        closedArc(cx, eyeY, 8);
        continue;
      }

      if (st.sad) {
        sclera(cx, eyeY);
        iris(cx, eyeY + 2);
        ctx.strokeStyle = 'rgba(60,60,80,0.55)';
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        ctx.moveTo(cx - 10, eyeY - 5);
        ctx.quadraticCurveTo(cx, eyeY - 3, cx + 10, eyeY - 5);
        ctx.stroke();
        ctx.fillStyle = 'rgba(160,210,245,0.9)';
        ctx.beginPath();
        ctx.ellipse(cx + 8.5, eyeY + 9, 1.7, 2.5, 0.4, 0, Math.PI * 2);
        ctx.fill();
        continue;
      }

      sclera(cx, eyeY);
      iris(cx, eyeY);
    }

    ctx.restore();
  },

  drawMouth: function (ctx, colors, skin, state, breath, isYawning, yawnOpen) {
    ctx.save();
    var mx = 0, my = -15;
    var st = state.states || state;

    ctx.strokeStyle = '#c88678';
    ctx.lineWidth = 2.0;
    ctx.lineCap = 'round';

    // ── Yawning ────────────────────────────────────────────────────────────
    if (isYawning && yawnOpen > 0.2) {
      var yw = 3 + yawnOpen * 5;
      var yh = 3 + yawnOpen * 4;
      ctx.fillStyle = '#8a3c3c';
      ctx.beginPath();
      ctx.ellipse(mx, my + 2, yw, yh, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#ff7675';
      ctx.beginPath();
      ctx.ellipse(mx, my + 4, yw * 0.6, yh * 0.4, 0, 0, Math.PI);
      ctx.fill();
      ctx.restore();
      return;
    }

    if (st.sad) {
      ctx.beginPath();
      ctx.moveTo(mx - 5, my + 3);
      ctx.quadraticCurveTo(mx, my - 2, mx + 5, my + 3);
      ctx.stroke();
    } else if (st.surprised) {
      ctx.fillStyle = '#c88678';
      ctx.beginPath();
      ctx.arc(mx, my + 1, 2.8, 0, Math.PI * 2);
      ctx.fill();
    } else if (st.thinking) {
      ctx.beginPath();
      ctx.moveTo(mx + 1, my);
      ctx.quadraticCurveTo(mx + 6, my - 1, mx + 5, my + 2.5);
      ctx.stroke();
    } else if (st.playful || st.love) {
      // Cute open smile with tongue
      ctx.beginPath();
      ctx.moveTo(-6, my);
      ctx.quadraticCurveTo(0, my + 7, 6, my);
      ctx.stroke();
      ctx.fillStyle = '#e84393';
      ctx.beginPath();
      ctx.arc(mx, my + 2.5, 2.6, 0, Math.PI);
      ctx.fill();
    } else {
      // Clean, warm, minimalist smile
      ctx.beginPath();
      ctx.moveTo(mx - 5.5, my);
      ctx.quadraticCurveTo(mx, my + 4.0, mx + 6.0, my + 0.5);
      ctx.stroke();
    }

    ctx.restore();
  },

  drawBadge: function (ctx, colors) {
    // Integrated as the iconic 'Q' on the chest in drawBody
  },

  drawWaveArm: function (ctx, colors, wavePhase, shadow) {
    ctx.save();

    var hoodieColor = colors.body && colors.body !== '#ffffff' ? colors.body : '#181820';

    // Smooth wave oscillation
    var waveAngle = Math.sin(wavePhase * 1.8) * 0.30 - 0.40;

    ctx.translate(-22, 6); // Shoulder pivot
    ctx.rotate(waveAngle);

    // ── Upper Arm & Sleeve ─────────────────────────────────────────────────
    ctx.save();
    ctx.shadowColor = shadow || 'rgba(0, 0, 0, 0.16)';
    ctx.shadowBlur = 6;
    ctx.shadowOffsetY = 2;

    ctx.strokeStyle = hoodieColor;
    ctx.lineWidth = 12;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(-5, -26);
    ctx.stroke();
    ctx.restore();

    // ── Cute Minimalist Waving Hand ────────────────────────────────────────
    ctx.save();
    ctx.translate(-5, -31);

    // Porcelain hand palm
    ctx.fillStyle = '#fff5ee';
    ctx.shadowColor = 'rgba(0, 0, 0, 0.10)';
    ctx.shadowBlur = 4;
    ctx.beginPath();
    ctx.ellipse(0, 0, 6.5, 5.5, 0, 0, Math.PI * 2);
    ctx.fill();

    // 4 Cute rounded chibi fingers waving
    var fingerOffsets = [
      { x: -5.5, y: -5.5, r: 2.5 },
      { x: -1.8, y: -8.0, r: 2.6 },
      { x: 2.8, y: -7.0, r: 2.5 },
      { x: 6.2, y: -3.5, r: 2.3 },
    ];
    for (var f = 0; f < fingerOffsets.length; f++) {
      ctx.beginPath();
      ctx.arc(fingerOffsets[f].x, fingerOffsets[f].y, fingerOffsets[f].r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();

    ctx.restore();
  }
};


  // ── animations ──────────────────────────────────
/* IRIS Animations — Lifecycle state machine + physics updates */
var IrisAnimations = {
  update: function (iris, dt) {
    // Breathing and floating (always active, but slowed when sleeping)
    iris._breath += dt * (iris._lifecycle === 'sleeping' ? 0.6 : 2);

    // ── Idle Lifecycle State Machine ──────────────────────────────────
    iris._idleTimer += dt;

    var prevLifecycle = iris._lifecycle;

    if (iris._lifecycle === 'waking') {
      // Wake animation in progress — handled below
    } else if (iris._lifecycle === 'sleeping') {
      // Stay sleeping until wake() is called
    } else if (iris._idleTimer < 5) {
      iris._lifecycle = 'awake';
    } else if (iris._idleTimer < 15) {
      iris._lifecycle = 'curious';
    } else if (iris._idleTimer < 60) {
      iris._lifecycle = 'distracted';
    } else if (iris._idleTimer < 120) {
      iris._lifecycle = 'tired';
    } else {
      iris._lifecycle = 'sleeping';
      iris.setExpression('sleepy');
    }

    // Transition to sleeping → set expression
    if (prevLifecycle !== 'sleeping' && iris._lifecycle === 'sleeping') {
      iris._zzzTimer = 0.5; // first Z soon
    }

    // Wake animation sequence
    if (iris._lifecycle === 'waking') {
      iris._wakeTimer -= dt;
      iris._stretchProgress = Math.min(iris._stretchProgress + dt * 1.8, 1);

      // Stretch body up
      var stretchY = Math.sin(iris._stretchProgress * Math.PI) * 8;
      iris._float = -stretchY;
      iris._bounce = 0;

      if (iris._wakeTimer <= 0) {
        iris._lifecycle = 'awake';
        iris._idleTimer = 0;
        iris._stretchProgress = 0;
        iris._isYawning = false;
        iris.setExpression('happy');
        iris.spawnParticles('sparkle', 8);
      }
    }

    // Reset noticed flag
    if (iris._noticed && iris._idleTimer > 15) iris._noticed = false;

    // ── Behavior per Lifecycle State ──────────────────────────────────
    switch (iris._lifecycle) {
      case 'awake':
        iris._bounce = Math.sin(iris._breath * 0.5) * 1.5;
        iris._float += (Math.sin(iris._breath * 0.35) * 3 - iris._float) * 0.1;
        iris._attention = false;
        iris._lookX *= 0.9;
        iris._lookY *= 0.9;
        iris._yawnCooldown = 3;
        iris._tiltHead = 0;
        break;

      case 'curious':
        iris._bounce = Math.sin(iris._breath * 0.6) * 2;
        iris._float += (Math.sin(iris._breath * 0.4) * 3.5 - iris._float) * 0.05;
        iris._attention = true;
        iris._wavePhase += dt * 14;
        iris._lookTimer += dt * 0.7;
        iris._lookX = Math.sin(iris._lookTimer) * 5;
        iris._lookY = Math.cos(iris._lookTimer * 0.6) * 4;
        // Tilt head slightly when curious
        iris._tiltHead = Math.sin(iris._lookTimer * 0.5) * 0.06;
        break;

      case 'distracted':
        iris._bounce = Math.sin(iris._breath * 0.5) * 1.0;
        iris._float += (Math.sin(iris._breath * 0.3) * 2 - iris._float) * 0.03;
        iris._attention = true;
        iris._wavePhase += dt * 6;
        iris._lookTimer += dt * 0.25;
        iris._lookX = Math.sin(iris._lookTimer) * 6 + 3; // looking off to the side
        iris._lookY = Math.cos(iris._lookTimer * 0.4) * 2;
        // Subtle sigh movement
        iris._tiltHead = -0.02;
        // Reset yawn cooldown if not yawning
        if (!iris._isYawning) iris._yawnCooldown -= dt;
        break;

      case 'tired':
        iris._bounce = Math.sin(iris._breath * 0.4) * 0.6;
        iris._float += (Math.sin(iris._breath * 0.25) * 1.5 - iris._float) * 0.02;
        iris._attention = false;
        iris._lookX *= 0.95;
        iris._lookY *= 0.95;
        iris._tiltHead = -0.01;

        // Yawn logic
        if (!iris._isYawning) {
          iris._yawnCooldown -= dt;
          if (iris._yawnCooldown <= 0) {
            iris._isYawning = true;
            iris._yawnTimer = 1.8;
            // Quick surprised look
            iris._lookX = (Math.random() - 0.5) * 4;
            iris._lookY = -3;
          }
        }

        if (iris._isYawning) {
          iris._yawnTimer -= dt;
          // Mouth opens wide during yawn
          iris._yawnOpen = Math.min(1, 1 - Math.abs(iris._yawnTimer - 0.9) / 0.9);
          if (iris._yawnTimer <= 0) {
            iris._isYawning = false;
            iris._yawnOpen = 0;
            iris._yawnCooldown = 12 + Math.random() * 10;
          }
        }
        break;

      case 'sleeping':
        // Almost no movement — deep sleep
        iris._bounce = Math.sin(iris._breath * 0.2) * 0.3;
        iris._float += (0 - iris._float) * 0.01;
        iris._attention = false;
        iris._lookX *= 0.9;
        iris._lookY *= 0.9;
        iris._tiltHead = 0.03; // slight head tilt when sleeping

        // Spawn Zzz particles periodically
        iris._zzzTimer -= dt;
        if (iris._zzzTimer <= 0) {
          iris.spawnParticles('zzz', 1);
          iris._zzzTimer = 1.8 + Math.random() * 1.5;
        }
        break;
    }

    // ── Notice Pulse (breve "perk" ao ser notada, decai suavemente) ─────────
    if (iris._noticePulse > 0) {
      iris._noticePulse = Math.max(0, iris._noticePulse - dt * 2.5);
    }

    // ── Explicit Wave (wave() override — braço acena mesmo em idle) ────────
    if (iris._waveTimer > 0) {
      iris._waveTimer -= dt;
      iris._attention = true;
      iris._wavePhase += dt * 14;
    }

    // ── Micro-shake (tiny position jitter — living creatures aren't still) ──
    iris._microTimer += dt;
    iris._microX = Math.sin(iris._microTimer * 7.3) * 0.3 + Math.sin(iris._microTimer * 11.7) * 0.15;
    iris._microY = Math.cos(iris._microTimer * 5.9) * 0.25 + Math.cos(iris._microTimer * 13.1) * 0.15;

    // ── Occasional Sigh (deep breath) ──────────────────────────────────────
    if (iris._lifecycle !== 'sleeping' && iris._lifecycle !== 'waking' && !iris._isYawning) {
      if (iris._sighActive) {
        iris._sighPhase += dt;
        if (iris._sighPhase < 2.5) {
          var sighP = iris._sighPhase / 2.5;
          // Bell curve: body drops then rises
          iris._sighBreath = -Math.sin(sighP * Math.PI) * 4;
          // Subtle head drop during exhale
          if (sighP > 0.5) iris._tiltHead += dt * 0.005;
        } else {
          iris._sighActive = false;
          iris._sighBreath = 0;
          iris._sighTimer = 12 + Math.random() * 15;
        }
      } else {
        iris._sighTimer -= dt;
        if (iris._sighTimer <= 0) {
          iris._sighActive = true;
          iris._sighPhase = 0;
        }
      }
    }

    // ── Jump Physics (always active) ────────────────────────────────────
    if (iris._jumping) {
      iris._jumpV += 600 * dt;
      iris._jumpY += iris._jumpV * dt;
      if (iris._jumpY > 0) {
        iris._jumpY = 0;
        iris._jumpV = 0;
        iris._jumping = false;
      }
    }

    // ── Blinking (skipped when sleeping or yawning) ──────────────────────
    if (iris._lifecycle === 'sleeping') {
      iris._blinking = false;
    } else if (iris._isYawning) {
      iris._blinking = true;
      iris._blink = 0.1;
    } else {
      var blinkRate = (iris._lifecycle === 'tired') ? dt * 0.8 : dt * 0.4;
      if (!iris._blinking && Math.random() < blinkRate) {
        iris._blinking = true;
        iris._blink = (iris._lifecycle === 'tired') ? 0.15 : 0.06;
      }
      if (iris._blinking) {
        iris._blink -= dt;
        if (iris._blink <= 0) iris._blinking = false;
      }
    }

    // ── Bubble Timer (com fade-in/fade-out, sem sumir de forma abrupta) ────
    if (iris.bubble) {
      iris.bubble.timer += dt * 1000;
      var remaining = iris.bubble.duration - iris.bubble.timer;
      var fadeIn = Math.min(1, iris.bubble.timer / 180);
      var fadeOut = Math.min(1, remaining / 400);
      iris.bubble.alpha = Math.max(0, Math.min(fadeIn, fadeOut));
      if (iris.bubble.timer >= iris.bubble.duration) iris.bubble = null;
    }

    // ── Update Particles ─────────────────────────────────────────────────
    IrisParticles.update(iris.particles, dt);
  },

  /**
   * Wake Iris from idle/sleeping state.
   * Called externally (from widget.js) on user interaction.
   */
  wake: function (iris) {
    if (iris._lifecycle === 'waking') return; // already waking up

    if (iris._lifecycle === 'sleeping' || iris._lifecycle === 'tired') {
      iris._lifecycle = 'waking';
      iris._wakeTimer = 1.2;
      iris._stretchProgress = 0;
      iris._isYawning = false;
      iris._yawnOpen = 0;
      iris.setExpression('surprised');
      iris._jump();
    }

    // Reset idle timer regardless
    iris._idleTimer = 0;
    iris._yawnCooldown = 3;

    // If just idle (not sleeping), go straight to awake
    if (iris._lifecycle !== 'waking') {
      iris._lifecycle = 'awake';
    }
  }
};


  // ── chat ──────────────────────────────────
/* IRIS Chat — Bidirectional chat with memory (~120 lines) */
var IrisChat = {
  _history: [],
  _context: {},
  _isOpen: false,
  _inputElement: null,
  _messagesElement: null,
  _typingIndicator: null,

  /**
   * Initialize chat system
   * @param {Object} context - Page context (url, user info, etc.)
   */
  init: function (context) {
    this._context = context || {};
    this._history = [];
    this._isOpen = false;
  },

  /**
   * Create chat UI elements
   * @param {HTMLElement} container - Parent container
   * @returns {HTMLElement} Chat panel element
   */
  createUI: function (container) {
    var self = this;
    
    // Chat panel
    var panel = document.createElement('div');
    panel.id = 'qb-chat';
    panel.innerHTML = 
      '<div id="qb-chat-header">' +
        '<span id="qb-chat-title">IRIS</span>' +
        '<button id="qb-chat-close">&times;</button>' +
      '</div>' +
      '<div id="qb-chat-messages"></div>' +
      '<div id="qb-chat-input-area">' +
        '<input type="text" id="qb-chat-input" placeholder="Type a message..." />' +
        '<button id="qb-chat-send">Send</button>' +
      '</div>';
    
    container.appendChild(panel);
    
    this._messagesElement = panel.querySelector('#qb-chat-messages');
    this._inputElement = panel.querySelector('#qb-chat-input');
    this._typingIndicator = this._createTypingIndicator();
    
    // Event listeners
    panel.querySelector('#qb-chat-close').addEventListener('click', function () {
      self.close();
    });
    
    panel.querySelector('#qb-chat-send').addEventListener('click', function () {
      self.sendMessage();
    });
    
    this._inputElement.addEventListener('keydown', function (e) {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        self.sendMessage();
      }
    });
    
    return panel;
  },

  _createTypingIndicator: function () {
    var indicator = document.createElement('div');
    indicator.className = 'qb-chat-typing';
    indicator.innerHTML = '<span></span><span></span><span></span>';
    indicator.style.display = 'none';
    return indicator;
  },

  /**
   * Send a user message
   */
  sendMessage: function () {
    var input = this._inputElement;
    if (!input || !input.value.trim()) return;
    
    var message = input.value.trim();
    input.value = '';
    
    // Add user message to UI
    this._addMessage(message, 'user');
    
    // Add to history
    this._history.push({ role: 'user', content: message, ts: Date.now() });
    
    // Show typing indicator
    this._showTyping();
    
    // Send to server
    this._sendToServer(message);
  },

  _formatText: function (text) {
    if (!text) return '';
    var escaped = text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
    var formatted = escaped
      .replace(/\*\*(.*?)\*\*/g, '<strong class="qb-highlight">$1</strong>')
      .replace(/\*(.*?)\*/g, '<em class="qb-emphasis">$1</em>')
      .replace(/`(.*?)`/g, '<code class="qb-code">$1</code>')
      .replace(/\n/g, '<br/>');
    return formatted;
  },

  /**
   * Add a message to the chat UI
   */
  _addMessage: function (text, sender) {
    var msg = document.createElement('div');
    msg.className = 'qb-chat-message qb-chat-' + sender;
    msg.innerHTML = this._formatText(text);
    this._messagesElement.appendChild(msg);
    this._messagesElement.scrollTop = this._messagesElement.scrollHeight;
  },

  /**
   * Show typing indicator
   */
  _showTyping: function () {
    if (this._typingIndicator) {
      this._typingIndicator.style.display = 'flex';
      this._messagesElement.appendChild(this._typingIndicator);
      this._messagesElement.scrollTop = this._messagesElement.scrollHeight;
    }
  },

  /**
   * Hide typing indicator
   */
  _hideTyping: function () {
    if (this._typingIndicator) {
      this._typingIndicator.style.display = 'none';
    }
  },

  /**
   * Send message to server for AI response
   */
  _sendToServer: function (message) {
    var self = this;

    // Build context for AI
    var payload = {
      project_id: this._context.workspaceId || '',
      message: message,
      history: this._history.slice(-5), // Last 5 messages for context
      context: {
        url: this._context.url || window.location.href,
        title: this._context.title || document.title,
        sessionDurationMs: Date.now() - (this._context.sessionStart || Date.now()),
        pageViewCount: this._context.pageViewCount || 1,
        language: navigator.language || 'en',
      }
    };

    // Call chat API — mesmo contrato de autenticação usado no resto do widget
    var headers = { 'Content-Type': 'application/json' };
    if (this._context.apiKey) headers['Authorization'] = 'Bearer ' + this._context.apiKey;
    var apiUrl = (this._context.apiUrl || '/api/v1') + '/widget/chat';

    fetch(apiUrl, {
      method: 'POST',
      headers: headers,
      body: JSON.stringify(payload)
    })
    .then(function (r) { return r.json(); })
    .then(function (data) {
      self._hideTyping();
      if (data && data.data && data.data.response) {
        var response = data.data.response;
        self._addMessage(response, 'iris');
        self._history.push({ role: 'assistant', content: response, ts: Date.now() });
        
        // Trigger iris expression if available
        if (window._iris) {
          window._iris.setExpression('happy');
          window._iris.say(response, 5000);
        }
      }
    })
    .catch(function (e) {
      self._hideTyping();
      self._addMessage('Sorry, I encountered an error. Please try again.', 'iris');
    });
  },

  /**
   * Open chat panel
   */
  open: function () {
    this._isOpen = true;
    if (this._inputElement) this._inputElement.focus();
  },

  /**
   * Close chat panel
   */
  close: function () {
    this._isOpen = false;
  },

  /**
   * Get chat history
   */
  getHistory: function () {
    return this._history;
  },

  /**
   * Clear chat history
   */
  clearHistory: function () {
    this._history = [];
    if (this._messagesElement) {
      this._messagesElement.innerHTML = '';
    }
  }
};


  // ── reactions ──────────────────────────────────
/* IRIS Reactions — Contextual event → reaction mappings
 *
 * As mensagens vêm do servidor via iris._reactionTexts (setReactionTexts).
 * ZERO hardcoded strings no cliente! */
var IrisReactions = {
  // Event type → reaction configuration (expression, particles apenas)
  REACTIONS: {
    'error':                 { expression: 'surprised', duration: 3000 },
    'rage_click':            { expression: 'dizzy', duration: 2500, particles: 'sparkle' },
    'unresponsive_click':    { expression: 'thinking', duration: 3000 },
    'mouse_shake':           { expression: 'surprised', duration: 2000, particles: 'sparkle' },
    'long_idle':             { expression: 'sleepy', duration: 2000 },
    'slow_page':             { expression: 'thinking', duration: 3000 },
  },

  /**
   * React to a contextual event.
   * Messages vêm exclusivamente do servidor (widget_texts reaction_* keys).
   *
   * @param {Object} iris - The IrisMascot instance
   * @param {string} eventType - Type of event (error, rage_click, etc.)
   * @param {Object} data - Event data (optional)
   * @param {string} lang - Language code (pt, en, es, fr, de, it, nl)
   */
  react: function (iris, eventType, data, lang) {
    if (!iris) return;
    var reaction = this.REACTIONS[eventType];
    if (!reaction) return;

    lang = lang || 'en';

    // Wake Iris from sleep before reacting
    if (iris.wake) iris.wake();

    // Set expression
    if (reaction.expression) {
      iris.setExpression(reaction.expression);
    }

    // Show contextual message (EXCLUSIVELY from server — no hardcoded fallback)
    var msg = null;
    if (iris._reactionTexts) {
      var byLang = iris._reactionTexts[lang] || iris._reactionTexts.en;
      if (byLang) {
        msg = byLang['reaction_' + eventType];
      }
    }
    if (msg) {
      iris.say(msg, reaction.duration || 3000);
    }

    // Spawn particles
    if (reaction.particles) {
      iris.spawnParticles(reaction.particles, 8);
    }
  }
};


  // ── index ──────────────────────────────────
/* IRIS Mascot — Modular engine v3 (~4KB gzipped) */
var IrisMascot = function (opts) {
    opts = opts || {};
    this.colors = opts.colors || {
      primary: '#8a6cff', primaryDark: '#6b4fd1', body: '#ffffff',
      screen: '#08080d', screenGlow: 'rgba(138,108,255,0.10)',
      shadow: 'rgba(20,10,40,0.15)', groundShadow: 'rgba(20,10,40,0.10)',
      pink: '#ff4081', yellow: '#ffd93d', orange: '#ff6b35',
    };
    this.x = opts.x || 80;
    this.y = opts.y || 120;
    this.scale = opts.scale || 0.55;
    this.skin = opts.skin || 'default';

    this.expressionState = IrisExpressions.create();
    this.bubble = null;
    this.particles = [];
    this._animating = false;
    this._lastTime = 0;
    this._frameId = null;
    this._blink = 0;
    this._blinking = false;
    this._breath = 0;
    this._jumpY = 0;
    this._jumpV = 0;
    this._jumping = false;
    this._bounce = 0;
    this._float = 0;
    this._lookX = 0;
    this._lookY = 0;
    this._lookTimer = 0;
    this._wavePhase = 0;
    this._waveTimer = 0;
    this._idleTimer = 0;
    this._attention = false;
    this._noticed = false;
    this._noticePulse = 0; // pequeno "perk" de atenção quando notice() é chamado
    this._originalColors = null;

    // ── Lifecycle State ────────────────────────────────────────────────
    this._lifecycle = 'awake';
    this._wakeTimer = 0;
    this._stretchProgress = 0;
    this._yawnCooldown = 3;
    this._isYawning = false;
    this._yawnTimer = 0;
    this._yawnOpen = 0;
    this._zzzTimer = 0;
    this._tiltHead = 0;

    // ── Textos do servidor (reactions dinâmicas, set via setReactionTexts) ─
    this._reactionTexts = null;

    // ── Micro-animações (Imperfeição Charmosa) ─────────────────────────
    this._microTimer = Math.random() * 3;        // random phase start
    this._microX = 0;                            // micro-shake X offset
    this._microY = 0;                            // micro-shake Y offset
    this._sighTimer = 3 + Math.random() * 5;     // first sigh in 3-8s
    this._sighActive = false;                    // sigh in progress
    this._sighPhase = 0;
    this._sighBreath = 0;                        // body drop during sigh
    this._blinkPhase = Math.random() > 0.5 ? 1 : -1;  // which eye leads
    this._earDip = Math.random() * 0.04;         // persistent ear asymmetry (0-4%)
    this._bodyWobble = Math.random() * 0.02;     // subtle body asymmetry
  };

  IrisMascot.prototype.setSkin = function (skin) { this.skin = skin; };

  IrisMascot.prototype.setExpression = function (name) {
    IrisExpressions.set(name, this.expressionState, this);
  };

  IrisMascot.prototype.wave = function (duration) {
    this._waveTimer = Math.max(this._waveTimer || 0, duration || 3);
    this._wavePhase = 0;
  };

  IrisMascot.prototype.say = function (text, duration) {
    this.bubble = IrisSpeech.create(text, duration);
  };

  IrisMascot.prototype.hideBubble = function () { this.bubble = null; };

  IrisMascot.prototype.notice = function () {
    this._noticed = true;
    this._noticePulse = 0.35; // olhos "abrem" um instante — feedback de que percebeu o clique
    this._attention = false;
    this._idleTimer = 0;
    // Bug corrigido: antes, notice() não tirava a Iris do estado "sleeping"/"tired",
    // então clicar nela enquanto dormia não tinha efeito nenhum visualmente.
    if (this._lifecycle === 'sleeping' || this._lifecycle === 'tired') {
      IrisAnimations.wake(this);
    }
  };

  IrisMascot.prototype.wake = function () {
    IrisAnimations.wake(this);
  };

  IrisMascot.prototype.isSleeping = function () {
    return this._lifecycle === 'sleeping';
  };

  IrisMascot.prototype.getLifecycle = function () {
    return this._lifecycle;
  };

  IrisMascot.prototype.setReactionTexts = function (texts) {
    this._reactionTexts = texts;
  };

  IrisMascot.prototype.reactTo = function (eventType, data, lang) {
    IrisReactions.react(this, eventType, data, lang);
  };

  IrisMascot.prototype._jump = function () {
    if (!this._jumping) { this._jumping = true; this._jumpV = -260; }
  };

  IrisMascot.prototype.spawnParticles = function (type, count) {
    var newParticles = IrisParticles.create(type, count, this.x, this.y, this.colors);
    this.particles = this.particles.concat(newParticles);
  };

  IrisMascot.prototype.attach = function (canvas) {
    if (this._frameId) this.detach();
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this._animating = true;
    this._lastTime = performance.now();
    var self = this;
    function loop(t) {
      if (!self._animating) return;
      var dt = Math.min((t - self._lastTime) / 1000, 0.05);
      self._lastTime = t;
      self._update(dt);
      self._draw();
      self._frameId = requestAnimationFrame(loop);
    }
    this._frameId = requestAnimationFrame(loop);
  };

  IrisMascot.prototype.detach = function () {
    this._animating = false;
    if (this._frameId) { cancelAnimationFrame(this._frameId); this._frameId = null; }
  };

  IrisMascot.prototype._update = function (dt) {
    IrisAnimations.update(this, dt);
  };

  IrisMascot.prototype._draw = function () {
    var ctx = this.ctx, W = this.canvas.width, H = this.canvas.height;
    ctx.clearRect(0, 0, W, H);

    this._originalColors = IrisSkins.apply(this.skin, this.colors);
    var C = this.colors;

    ctx.save();
    // Micro-shake + sigh drop + jump + bounce + float
    ctx.translate(
      this.x + this._microX,
      this.y + this._jumpY + this._bounce + this._float + this._microY + this._sighBreath
    );
    ctx.scale(this.scale, this.scale);

    // Head tilt based on lifecycle state + micro wobble
    var totalTilt = this._tiltHead + this._bodyWobble;
    if (totalTilt) {
      ctx.translate(0, -20);
      ctx.rotate(totalTilt);
      ctx.translate(0, 20);
    }

    // Ground shadow
    ctx.save();
    ctx.translate(0, -(this._bounce + this._float + this._microY + this._sighBreath));
    IrisUtils.ellipse(ctx, 0, 78, 36, 8);
    ctx.fillStyle = C.groundShadow; ctx.fill();
    ctx.restore();

    // Back accessories
    IrisSkins.drawBack(ctx, this.skin, C, this._breath);

    // Body parts
    IrisRenderer.drawBody(ctx, C, this._attention);
    if (this._attention) IrisRenderer.drawWaveArm(ctx, C, this._wavePhase, C.shadow);
    IrisRenderer.drawHead(ctx, C, this._earDip);
    IrisRenderer.drawScreen(ctx, C, this.skin);
    IrisRenderer.drawEyes(ctx, C, this.skin, this.expressionState, this._blinking, this._lookX, this._lookY, this._blinkPhase, this._attention, this._breath, this._noticePulse);
    IrisRenderer.drawMouth(ctx, C, this.skin, this.expressionState, this._breath, this._isYawning, this._yawnOpen);
    IrisRenderer.drawBadge(ctx, C);

    // Front accessories
    IrisSkins.drawFront(ctx, this.skin, C, this._breath);

    ctx.restore();

    if (this.bubble) IrisSpeech.draw(ctx, this.bubble, C.primary);
    IrisParticles.draw(ctx, this.particles);

    // Restore colors
    if (this._originalColors) this.colors = this._originalColors;
  };

  window.IrisMascot = IrisMascot;


})();
