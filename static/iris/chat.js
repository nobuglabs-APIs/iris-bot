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
