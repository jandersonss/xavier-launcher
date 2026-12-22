(function (global) {
  'use strict';

  var currentEl = null;
  var handlers = {};

  function getScopeRoot() {
    var modal = document.querySelector('.modal-backdrop.open');
    return modal || document.body;
  }

  function getFocusableElements() {
    var root = getScopeRoot();
    var nodes = root.querySelectorAll('[data-focusable="true"]');
    var list = [];
    for (var i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      if (el.offsetParent !== null && !el.disabled) {
        list.push(el);
      }
    }
    return list;
  }

  function focusElement(el, preventScroll) {
    if (!el) return;
    if (currentEl && currentEl !== el) {
      currentEl.classList.remove('is-focused');
    }
    currentEl = el;
    el.classList.add('is-focused');
    try {
      el.focus({ preventScroll: Boolean(preventScroll) });
    } catch (e) {
      el.focus();
    }
    if (!preventScroll && typeof el.scrollIntoView === 'function') {
      el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' });
    }
  }

  function focusFirst() {
    var list = getFocusableElements();
    if (list.length > 0) {
      focusElement(list[0], false);
    }
  }

  function findNext(direction) {
    var list = getFocusableElements();
    if (list.length === 0) return null;
    if (!currentEl || list.indexOf(currentEl) === -1) {
      return list[0];
    }

    var rect = currentEl.getBoundingClientRect();
    var cx = rect.left + rect.width / 2;
    var cy = rect.top + rect.height / 2;

    var best = null;
    var bestScore = Infinity;

    for (var i = 0; i < list.length; i++) {
      var cand = list[i];
      if (cand === currentEl) continue;

      var r = cand.getBoundingClientRect();
      var tx = r.left + r.width / 2;
      var ty = r.top + r.height / 2;
      var dx = tx - cx;
      var dy = ty - cy;

      var valid = false;
      var primary = 0;
      var secondary = 0;

      if (direction === 'left' && dx < -4) {
        valid = true;
        primary = Math.abs(dx);
        secondary = Math.abs(dy);
      } else if (direction === 'right' && dx > 4) {
        valid = true;
        primary = Math.abs(dx);
        secondary = Math.abs(dy);
      } else if (direction === 'up' && dy < -4) {
        valid = true;
        primary = Math.abs(dy);
        secondary = Math.abs(dx);
      } else if (direction === 'down' && dy > 4) {
        valid = true;
        primary = Math.abs(dy);
        secondary = Math.abs(dx);
      }

      if (!valid) continue;

      // Weight perpendicular offset heavier so rows/columns stay aligned
      var score = primary + secondary * 2.2;
      if (score < bestScore) {
        bestScore = score;
        best = cand;
      }
    }

    return best;
  }

  function handleKeyDown(e) {
    var key = e.key || '';
    var code = e.keyCode || e.which;

    var tag = e.target && e.target.tagName;
    if ((key === 'Backspace' || code === 8) && (tag === 'INPUT' || tag === 'TEXTAREA')) {
      return;
    }

    if (key === 'ArrowLeft' || code === 37) {
      e.preventDefault();
      var left = findNext('left');
      if (left) focusElement(left);
    } else if (key === 'ArrowRight' || code === 39) {
      e.preventDefault();
      var right = findNext('right');
      if (right) focusElement(right);
    } else if (key === 'ArrowUp' || code === 38) {
      e.preventDefault();
      var up = findNext('up');
      if (up) focusElement(up);
    } else if (key === 'ArrowDown' || code === 40) {
      e.preventDefault();
      var down = findNext('down');
      if (down) focusElement(down);
    } else if (key === 'Enter' || code === 13) {
      if (currentEl) {
        e.preventDefault();
        currentEl.click();
      }
    } else if (key === 'Backspace' || key === 'Escape' || code === 461 || code === 27 || code === 8) {
      if (handlers.onBack) {
        e.preventDefault();
        handlers.onBack();
      }
    } else if (code === 403) {
      if (handlers.onRed) handlers.onRed();
    } else if (code === 404) {
      if (handlers.onGreen) handlers.onGreen();
    } else if (code === 405) {
      if (handlers.onYellow) handlers.onYellow();
    } else if (code === 406) {
      if (handlers.onBlue) handlers.onBlue();
    }
  }

  function init(customHandlers) {
    handlers = customHandlers || {};
    document.addEventListener('keydown', handleKeyDown);
    document.addEventListener('mouseover', function (e) {
      var target = e.target.closest ? e.target.closest('[data-focusable="true"]') : null;
      if (target) {
        focusElement(target, true);
      }
    });
  }

  global.TVNavigation = {
    init: init,
    focusElement: focusElement,
    focusFirst: focusFirst,
    getCurrent: function () { return currentEl; }
  };
})(window);
