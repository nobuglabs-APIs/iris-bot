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
