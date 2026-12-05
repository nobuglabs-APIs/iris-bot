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
