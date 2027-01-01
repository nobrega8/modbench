/* Screenshots resolve out of characters, as on nobrega.me (js/ascii.js). */
(function () {
  "use strict";
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  var root = document.documentElement;
  var MONO = '"JetBrains Mono", ui-monospace, Menlo, monospace';
  var dpr = Math.min(window.devicePixelRatio || 1, 2);
  var CW = 7;
  var CH = 11;
  var RAMP = " .:-=+*#%@";
  function token(name) {
    return getComputedStyle(root).getPropertyValue(name).trim();
  }

  function play(shot) {
    var img = Array.prototype.filter.call(
      shot.querySelectorAll("img"),
      function (i) {
        return getComputedStyle(i).display !== "none";
      },
    )[0];
    if (!img) return;
    if (!img.complete || !img.naturalWidth) {
      img.addEventListener(
        "load",
        function () {
          play(shot);
        },
        { once: true },
      );
      return;
    }
    var w = shot.clientWidth;
    var h = shot.clientHeight;
    if (!w) return;
    var cols = Math.ceil(w / CW);
    var rows = Math.ceil(h / CH);
    var sample = document.createElement("canvas");
    sample.width = cols;
    sample.height = rows;
    var s = sample.getContext("2d", { willReadFrequently: true });
    s.drawImage(img, 0, 0, w / CW, h / CH);
    var px;
    try {
      px = s.getImageData(0, 0, cols, rows).data;
    } catch (e) {
      return; // opened from disk: the picture just shows
    }
    var ink = token("--fg");

    // characters follow contrast against the picture's own background, so a
    // dark interface draws as clearly as a light one
    var lum = [];
    var hist = [];
    var bgLum = 0;
    for (var n = 0; n < cols * rows; n++) {
      lum[n] =
        (0.2126 * px[n * 4] + 0.7152 * px[n * 4 + 1] + 0.0722 * px[n * 4 + 2]) /
        255;
      var bin = (lum[n] * 31) | 0;
      hist[bin] = (hist[bin] || 0) + 1;
      if (hist[bin] > (hist[bgLum] || 0)) bgLum = bin;
    }
    bgLum = (bgLum + 0.5) / 32;

    var cv = document.createElement("canvas");
    cv.width = Math.round(w * dpr);
    cv.height = Math.round(h * dpr);
    cv.setAttribute("aria-hidden", "true");
    var c = cv.getContext("2d");
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.fillStyle = token("--well");
    c.fillRect(0, 0, w, h);
    c.font = "10px " + MONO;
    c.textBaseline = "top";
    var cells = [];
    for (var y = 0; y < rows; y++) {
      for (var x = 0; x < cols; x++) {
        var i = (y * cols + x) * 4;
        var r = px[i];
        var g = px[i + 1];
        var b = px[i + 2];
        var weight = Math.pow(
          Math.min(1, Math.abs(lum[y * cols + x] - bgLum) * 2.5),
          0.6,
        );
        var glyph = RAMP.charAt(
          Math.min(RAMP.length - 1, (weight * RAMP.length) | 0),
        );
        if (glyph !== " ") {
          var colored = Math.max(r, g, b) - Math.min(r, g, b) > 40;
          c.fillStyle = colored ? "rgb(" + r + "," + g + "," + b + ")" : ink;
          c.globalAlpha = colored ? 1 : 0.3 + 0.7 * weight;
          c.fillText(glyph, x * CW, y * CH);
        }
        cells.push({
          x: x,
          y: y,
          t: ((x / cols + y / rows) / 2) * 0.75 + Math.random() * 0.25,
        });
      }
    }
    c.globalAlpha = 1;
    shot.appendChild(cv);
    cells.sort(function (a, b) {
      return a.t - b.t;
    });
    var start = null;
    var done = 0;
    requestAnimationFrame(function step(now) {
      if (start === null) start = now;
      var p = Math.max(0, (now - start - 450) / 1100); // hold, then sweep
      while (done < cells.length && cells[done].t <= p) {
        c.clearRect(cells[done].x * CW, cells[done].y * CH, CW + 0.5, CH + 0.5);
        done++;
      }
      if (done < cells.length) requestAnimationFrame(step);
      else cv.remove();
    });
  }

  var io = new IntersectionObserver(
    function (entries) {
      entries.forEach(function (e) {
        if (!e.isIntersecting) return;
        io.unobserve(e.target);
        play(e.target);
      });
    },
    { threshold: 0.3 },
  );
  Array.prototype.forEach.call(
    document.querySelectorAll(".shot"),
    function (s) {
      io.observe(s);
    },
  );
})();
