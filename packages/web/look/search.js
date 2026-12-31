(function () {
  var box = document.getElementById("search"), out = document.getElementById("results");
  var root = document.body.getAttribute("data-root");
  function show(q) {
    q = q.trim().toLowerCase();
    if (!q) { out.style.display = "none"; return; }
    var words = q.split(/\s+/), hits = [];
    SITE_INDEX.forEach(function (e) {
      var hay = (e.t + " " + e.p + " " + e.x).toLowerCase(), score = 0;
      for (var i = 0; i < words.length; i++) {
        if (hay.indexOf(words[i]) < 0) return;
        if (e.t.toLowerCase().indexOf(words[i]) >= 0) score += 10;
      }
      hits.push([score, e]);
    });
    hits.sort(function (a, b) { return b[0] - a[0]; });
    out.innerHTML = hits.slice(0, 30).map(function (h) {
      var e = h[1];
      return '<a href="' + root + e.u + '">' + e.t.replace(/</g, "&lt;") + '<small>' + e.p + '</small></a>';
    }).join("") || '<a>No results</a>';
    out.style.display = "block";
  }
  box.addEventListener("input", function () { show(box.value); });
  box.addEventListener("keydown", function (ev) {
    if (ev.key === "Enter") { var a = out.querySelector("a[href]"); if (a) location.href = a.href; }
    if (ev.key === "Escape") { box.value = ""; show(""); }
  });
  document.addEventListener("keydown", function (ev) {
    if (ev.key === "/" && document.activeElement !== box) { ev.preventDefault(); box.focus(); }
  });
  document.addEventListener("click", function (ev) { if (!out.contains(ev.target) && ev.target !== box) out.style.display = "none"; });
})();
