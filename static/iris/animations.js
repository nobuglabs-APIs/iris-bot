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
