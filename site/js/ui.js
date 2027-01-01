/* Every page: theme toggle with its wipe, reveal on scroll, pointer hairline,
   title decode, the dock, the section highlight and the copy buttons.
   Ported from nobrega.me (js/theme.js and js/bench.js). */
(function () {
  "use strict";
  var $$ = function (s, r) {
    return Array.prototype.slice.call((r || document).querySelectorAll(s));
  };
  var EASE = "cubic-bezier(.22,1,.36,1)";
  var reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var root = document.documentElement;

  /* ---- Theme: a click flips to the opposite of what is on screen --------- */
  var darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
  var toggle = document.getElementById("theme-toggle");
  var metas = $$('meta[name="theme-color"]');
  metas.forEach(function (m) {
    m.dataset.media = m.getAttribute("media");
  });
  function shown() {
    return root.dataset.theme || (darkQuery.matches ? "dark" : "light");
  }
  function syncTheme() {
    var pinned = root.dataset.theme;
    var icon = pinned === "light" ? "sun" : pinned ? "moon" : "theme";
    toggle.querySelector("use").setAttribute("href", "icons.svg#" + icon);
    toggle.setAttribute(
      "aria-label",
      "Switch to " + (shown() === "dark" ? "light" : "dark") + " mode",
    );
    metas.forEach(function (m) {
      if (!pinned) return m.setAttribute("media", m.dataset.media);
      var mine = m.dataset.media.indexOf(pinned) !== -1;
      m.setAttribute("media", mine ? "all" : "not all");
    });
  }
  function flip() {
    var next = shown() === "dark" ? "light" : "dark";
    root.dataset.theme = next;
    try {
      localStorage.setItem("modbench_theme", next);
    } catch (e) {
      /* storage blocked: the choice lasts for this page */
    }
    syncTheme();
  }
  // the new theme opens as a circle from the button
  toggle.addEventListener("click", function () {
    if (reduced || !document.startViewTransition) return flip();
    var r = toggle.getBoundingClientRect();
    var x = r.left + r.width / 2;
    var y = r.top + r.height / 2;
    var radius = Math.hypot(
      Math.max(x, innerWidth - x),
      Math.max(y, innerHeight - y),
    );
    root.classList.add("wiping");
    var vt = document.startViewTransition(flip);
    vt.ready.then(function () {
      root.animate(
        {
          clipPath: [
            "circle(0px at " + x + "px " + y + "px)",
            "circle(" + radius + "px at " + x + "px " + y + "px)",
          ],
        },
        {
          duration: 500,
          easing: EASE,
          pseudoElement: "::view-transition-new(root)",
        },
      );
    });
    vt.finished.finally(function () {
      root.classList.remove("wiping");
    });
  });
  darkQuery.addEventListener("change", syncTheme);
  syncTheme();

  /* ---- Panels rise in, staggered, the first time they reach the screen ---
     They are held back by paused animations, so nothing is hidden without
     this script. */
  var waiting = new Map();
  function show(el) {
    var a = waiting.get(el);
    if (a) {
      waiting.delete(el);
      a.cancel();
    }
  }
  if (!reduced && "IntersectionObserver" in window && root.animate) {
    var io = new IntersectionObserver(function (entries) {
      var n = 0;
      entries.forEach(function (e) {
        var a = e.isIntersecting && waiting.get(e.target);
        if (!a) return;
        io.unobserve(e.target);
        waiting.delete(e.target);
        a.effect.updateTiming({ delay: n++ * 60 });
        a.play();
      });
    });
    $$("[data-reveal]").forEach(function (el) {
      // panels with a travelling screenshot only fade, so it lands in place
      var from =
        el.dataset.reveal === "fade"
          ? { opacity: 0 }
          : { opacity: 0, translate: "0 16px" };
      var a = el.animate([from, {}], {
        duration: 600,
        easing: EASE,
        fill: "backwards",
      });
      a.pause();
      waiting.set(el, a);
      io.observe(el);
    });
    window.addEventListener("beforeprint", function () {
      Array.from(waiting.keys()).forEach(show);
    });
  }

  /* ---- The hairline around a panel follows the mouse --------------------- */
  document.addEventListener(
    "pointermove",
    function (e) {
      var el =
        e.pointerType === "mouse" &&
        e.target.closest &&
        e.target.closest(".lit");
      if (!el) return;
      var r = el.getBoundingClientRect();
      el.style.setProperty("--mx", e.clientX - r.left + "px");
      el.style.setProperty("--my", e.clientY - r.top + "px");
    },
    { passive: true },
  );

  /* ---- Title letters pass through ASCII noise before settling ------------ */
  var GLYPHS = "#%&@$*+=?<>/\\|";
  $$("[data-decode] span").forEach(function (el) {
    if (reduced) return;
    var word = el.textContent;
    var letters = word.split("").map(function (ch) {
      var i = document.createElement("i");
      i.textContent = ch;
      i.className = "x";
      return i;
    });
    el.textContent = "";
    letters.forEach(function (i) {
      el.appendChild(i);
    });
    var start = performance.now();
    var timer = setInterval(function () {
      var t = performance.now() - start;
      var left = 0;
      letters.forEach(function (i, n) {
        if (t > 200 + n * 45) i.className = "";
        else {
          i.dataset.g = GLYPHS.charAt((Math.random() * GLYPHS.length) | 0);
          left++;
        }
      });
      if (left) return;
      clearInterval(timer);
      el.textContent = word;
    }, 40);
  });

  /* ---- Dock: the hovered or focused action opens -------------------------
     Every open action has the same width, so the capsule never changes size;
     neighbours slide with transform. Touch is left alone so nothing moves
     under the finger. */
  $$(".dock").forEach(function (dock) {
    var tools = $$(".tool", dock);
    function setOpen(t) {
      tools.forEach(function (x) {
        x.classList.toggle("open", x === t);
      });
    }
    function measure() {
      var current = dock.querySelector(".tool.open");
      var widest = 0;
      dock.style.removeProperty("--open");
      tools.forEach(function (t) {
        setOpen(t);
        widest = Math.max(widest, t.offsetWidth);
      });
      setOpen(current);
      dock.style.setProperty("--open", Math.ceil(widest) + "px");
    }
    function open(t) {
      if (t.classList.contains("open")) return;
      var before = tools.map(function (x) {
        return x.getBoundingClientRect().left;
      });
      setOpen(t);
      if (reduced) return;
      tools.forEach(function (x, i) {
        var dx = before[i] - x.getBoundingClientRect().left;
        if (dx)
          x.animate(
            [{ transform: "translateX(" + dx + "px)" }, { transform: "none" }],
            { duration: 320, easing: EASE },
          );
      });
      t.querySelector(".tl").animate(
        [
          { opacity: 0, transform: "translateX(-8px)" },
          { opacity: 1, transform: "none" },
        ],
        { duration: 320, easing: EASE },
      );
    }
    tools.forEach(function (t) {
      t.addEventListener("pointerenter", function (e) {
        if (e.pointerType === "mouse") open(t);
      });
      t.addEventListener("focus", function () {
        if (t.matches(":focus-visible")) open(t);
      });
    });
    dock.addEventListener("pointerleave", function () {
      open(tools[0]);
    });
    dock.addEventListener("focusout", function (e) {
      if (!dock.contains(e.relatedTarget)) open(tools[0]);
    });
    measure();
    if (document.fonts) document.fonts.ready.then(measure);
    window.addEventListener("resize", measure);
  });

  /* ---- Section links: the highlight follows the section on screen -------- */
  var seg = document.querySelector(".seg");
  if (seg) {
    var links = $$("a", seg);
    var sections = $$("[data-section]");
    var ind = document.createElement("span");
    var hover = null;
    ind.className = "ind";
    ind.setAttribute("aria-hidden", "true");
    seg.classList.add("glide");
    seg.appendChild(ind);
    var place = function () {
      var el = hover || seg.querySelector("[aria-current]");
      if (!el) {
        ind.style.clipPath = "inset(50%)";
        return;
      }
      var right = ind.offsetWidth - el.offsetLeft - el.offsetWidth;
      var bottom = ind.offsetHeight - el.offsetTop - el.offsetHeight;
      ind.style.clipPath =
        "inset(" +
        el.offsetTop +
        "px " +
        right +
        "px " +
        bottom +
        "px " +
        el.offsetLeft +
        "px round 8px)";
    };
    var spy = function () {
      var current = null;
      sections.forEach(function (s) {
        if (s.getBoundingClientRect().top < innerHeight * 0.4) current = s.id;
      });
      links.forEach(function (a) {
        if (a.hash === "#" + current) a.setAttribute("aria-current", "true");
        else a.removeAttribute("aria-current");
      });
      place();
    };
    links.forEach(function (a) {
      a.addEventListener("pointerenter", function (e) {
        if (e.pointerType !== "mouse") return;
        hover = a;
        place();
      });
    });
    seg.addEventListener("pointerleave", function () {
      hover = null;
      place();
    });
    window.addEventListener("scroll", spy, { passive: true });
    new ResizeObserver(place).observe(seg);
    spy();
  }

  /* ---- Copy buttons ------------------------------------------------------ */
  $$(".code .copy").forEach(function (button) {
    var label = button.querySelector("span");
    var text = button.closest(".code").querySelector("code").textContent;
    var timer;
    button.setAttribute("aria-live", "polite");
    function result(ok) {
      button.classList.remove("done", "fail");
      button.classList.add(ok ? "done" : "fail");
      label.textContent = ok ? "Copied" : "Select and copy";
      clearTimeout(timer);
      timer = setTimeout(function () {
        button.classList.remove("done", "fail");
        label.textContent = "Copy";
      }, 2400);
    }
    button.addEventListener("click", function () {
      if (!navigator.clipboard) return result(false);
      navigator.clipboard.writeText(text).then(
        function () {
          result(true);
        },
        function () {
          result(false);
        },
      );
    });
  });

  /* ---- Mark the download for this computer ------------------------------- */
  var ua = navigator.userAgent;
  var os = /Android|iPhone|iPad/.test(ua)
    ? null
    : /Windows/.test(ua)
      ? "windows"
      : /Mac OS/.test(ua)
        ? "mac"
        : /Linux/.test(ua)
          ? "linux"
          : null;
  var mine = os && document.querySelector('[data-os="' + os + '"]');
  if (mine) {
    var tag = document.createElement("span");
    tag.className = "here";
    tag.textContent = "This computer";
    mine.appendChild(tag);
  }
})();
