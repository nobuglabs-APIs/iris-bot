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

    // ── Iconic Center QuickBit 'Q' Emblem ──────────────────────────────────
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
