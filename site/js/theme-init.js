// Pin a stored theme before first paint; without one the OS decides (style.css).
(function () {
  try {
    var t = localStorage.getItem("modbench_theme");
    if (t === "light" || t === "dark")
      document.documentElement.dataset.theme = t;
  } catch (e) {
    /* storage blocked: follow the OS */
  }
})();
