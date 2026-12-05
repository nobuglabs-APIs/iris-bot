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
