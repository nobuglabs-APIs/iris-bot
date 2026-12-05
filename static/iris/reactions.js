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
