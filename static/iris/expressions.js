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
