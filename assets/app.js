// Small progressive enhancements. Every flow works without this file.
(function () {
  "use strict";

  document.addEventListener("click", function (e) {
    var el = e.target.closest ? e.target.closest("[data-print]") : null;
    if (el) window.print();
  });

  // Auto-submit controls (e.g. a grocery checkbox) when JS is present; the
  // form's own submit button stays as the no-JS path.
  document.addEventListener("change", function (e) {
    var el = e.target;
    if (el.matches && el.matches("[data-autosubmit]") && el.form) {
      if (el.form.requestSubmit) el.form.requestSubmit(); else el.form.submit();
    }
  });

  var script = document.currentScript;
  var sw = script && script.getAttribute("data-sw");
  if (sw && "serviceWorker" in navigator) {
    window.addEventListener("load", function () {
      navigator.serviceWorker.register(sw).catch(function () {});
    });
  }
})();
