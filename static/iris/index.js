/* IRIS Mascot — Modular engine v3 (~4KB gzipped) */
(function () {
  'use strict';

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
