/* The home scene: Modbench polling a meter, in characters. The frames, their
   CRC and the float32 bytes are computed from the values shown. Pointing at a
   row of the table reads that register next. It pauses off screen and holds
   one finished read under prefers-reduced-motion. */
(function () {
  "use strict";
  var cv = document.getElementById("bus");
  if (!cv) return;
  var ctx = cv.getContext("2d");
  var reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var root = document.documentElement;
  var MONO = '"JetBrains Mono", ui-monospace, Menlo, monospace';
  var dpr = Math.min(window.devicePixelRatio || 1, 2);

  // Eastron SDM630 input registers: address, name, value, unit
  var MAP = [
    [0x00, "V L1-N", 230.4, "V"],
    [0x02, "V L2-N", 229.7, "V"],
    [0x04, "V L3-N", 231.2, "V"],
    [0x06, "A L1", 9.75, "A"],
    [0x08, "A L2", 8.52, "A"],
    [0x0a, "A L3", 13.34, "A"],
  ];
  var values = MAP.map(function (m) {
    return m[2];
  });
  var CYCLE = 2.8; // seconds for one request and its answer
  var at = 0;
  var clock = CYCLE - 0.5; // start on a finished read
  var wanted = null;

  function hex(b) {
    return (b < 16 ? "0" : "") + b.toString(16).toUpperCase();
  }
  // CRC-16/Modbus, appended low byte first
  function frame(bytes) {
    var crc = 0xffff;
    bytes.forEach(function (b) {
      crc ^= b;
      for (var i = 0; i < 8; i++)
        crc = crc & 1 ? (crc >>> 1) ^ 0xa001 : crc >>> 1;
    });
    return bytes.concat(crc & 0xff, crc >>> 8).map(hex);
  }
  function request() {
    return frame([1, 4, 0, MAP[at][0], 0, 2]);
  }
  function answer() {
    var view = new DataView(new ArrayBuffer(4));
    view.setFloat32(0, values[at]);
    return frame([
      1,
      4,
      4,
      view.getUint8(0),
      view.getUint8(1),
      view.getUint8(2),
      view.getUint8(3),
    ]);
  }

  var W = 0;
  var H = 0;
  var cw = 8;
  var CH = 18;
  var cols = 0;
  var left = 0;
  var top = 0;
  var span = 40;
  var TABLE = 13; // first table row, counted from the top of the drawing
  var ROWS = TABLE + MAP.length;

  function build() {
    var r = cv.getBoundingClientRect();
    if (!r.width) return;
    W = r.width;
    H = r.height;
    cv.width = Math.round(W * dpr);
    cv.height = Math.round(H * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.font = "13px " + MONO;
    cw = ctx.measureText("M").width || 8;
    cols = Math.floor(W / cw);
    span = Math.max(30, Math.min(48, cols - 4));
    left = Math.max(1, Math.floor((cols - span) / 2));
    // the caption keeps the bottom of the panel
    top = Math.max(10, Math.floor((H - 36 - ROWS * CH) / 2));
    draw();
  }

  function draw() {
    if (!cols) return;
    var css = getComputedStyle(root);
    var fg = css.getPropertyValue("--fg").trim();
    var dim = css.getPropertyValue("--dim").trim();
    var ok = css.getPropertyValue("--ok").trim();
    var okBg = css.getPropertyValue("--ok-bg").trim();

    ctx.clearRect(0, 0, W, H);
    ctx.font = "13px " + MONO;
    ctx.textBaseline = "middle";
    function put(col, row, text, color) {
      ctx.fillStyle = color;
      // one cell per character, so box drawing lines up in any fallback font
      for (var i = 0; i < text.length; i++)
        ctx.fillText(
          text.charAt(i),
          (left + col + i) * cw,
          top + row * CH + CH / 2,
        );
    }

    var t = reduced ? CYCLE : clock;
    var sent = Math.min(1, t / 0.7); // request on the wire
    var back = Math.max(0, Math.min(1, (t - 1) / 0.8)); // answer on the wire
    var done = t >= 1.8;

    put(0, 0, "RTU 9600 8N1", dim);
    put(span - 9, 0, "FC04 read", dim);

    function box(col, a, b) {
      put(col, 2, "┌──────────┐", dim);
      put(col, 3, "│          │", dim);
      put(col, 4, "│          │", dim);
      put(col, 5, "└──────────┘", dim);
      put(col + 2, 3, a, fg);
      put(col + 2, 4, b, dim);
    }
    box(0, "modbench", "client");
    box(span - 12, " SDM630", " unit 1");
    var wire = span - 24;
    put(12, 3, new Array(wire + 1).join("─"), dim);
    var reach = wire - 2;
    if (sent < 1) put(12 + Math.round(sent * reach), 3, "▓▓", fg);
    else if (back > 0 && back < 1)
      put(12 + Math.round((1 - back) * reach), 3, "▓▓", ok);
    var way = t < 1 ? "request" : done ? "" : "answer";
    put(12 + Math.floor((wire - way.length) / 2), 4, way, dim);

    var tx = request();
    var rx = answer();
    put(0, 7, "TX", dim);
    put(4, 7, tx.slice(0, Math.ceil(sent * tx.length)).join(" "), fg);
    put(0, 8, "RX", dim);
    rx.slice(0, Math.ceil(back * rx.length)).forEach(function (b, i) {
      put(4 + i * 3, 8, b, i >= 3 && i < 7 ? ok : fg);
    });
    var unit = MAP[at][3];
    if (done) {
      put(13, 9, "└─float32─┘", dim);
      put(4, 10, "ABCD → " + values[at].toFixed(2) + " " + unit, ok);
    }

    put(2, TABLE - 1, "addr  register", dim);
    put(25, TABLE - 1, "value", dim);
    MAP.forEach(function (m, i) {
      var row = TABLE + i;
      var now = i === at;
      if (now) {
        ctx.fillStyle = okBg;
        ctx.fillRect(left * cw - 4, top + row * CH, 32 * cw + 8, CH);
        put(0, row, ">", ok);
      }
      var shown = values[i].toFixed(m[3] === "A" ? 3 : 1);
      put(2, row, ("000" + m[0].toString(16)).slice(-4).toUpperCase(), dim);
      put(8, row, m[1], now ? fg : dim);
      put(30 - shown.length, row, shown, now && done ? ok : fg);
      put(31, row, m[3], dim);
    });
  }

  function next() {
    at = wanted === null ? (at + 1) % MAP.length : wanted;
    wanted = null;
    // the meter's reading moves a little between polls
    values[at] = MAP[at][2] * (1 + (Math.random() - 0.5) * 0.012);
    clock = 0;
  }

  new ResizeObserver(build).observe(cv);
  if (document.fonts) document.fonts.load("13px " + MONO).then(build);
  new MutationObserver(draw).observe(root, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
  window
    .matchMedia("(prefers-color-scheme: dark)")
    .addEventListener("change", draw);
  if (reduced) return;

  cv.addEventListener("pointermove", function (e) {
    var i = Math.floor((e.offsetY - top) / CH) - TABLE;
    var over = i >= 0 && i < MAP.length;
    cv.style.cursor = over ? "pointer" : "";
    if (over && i !== at) {
      wanted = i;
      if (clock > 1.8) next();
    }
  });
  cv.addEventListener("pointerleave", function () {
    wanted = null;
  });

  var id = 0;
  var last = 0;
  function tick(now) {
    id = requestAnimationFrame(tick);
    if (now - last < 50) return;
    clock += Math.min((now - last) / 1000, 0.2);
    last = now;
    if (clock >= CYCLE) next();
    draw();
  }
  new IntersectionObserver(function (e) {
    if (e[0].isIntersecting) {
      if (!id) id = requestAnimationFrame(tick);
    } else {
      cancelAnimationFrame(id);
      id = 0;
    }
  }).observe(cv);
})();
