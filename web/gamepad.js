// Gamepads in the browser: hands the Gamepad API's state to the game every frame
// (`read_pads` in src/input.rs). Browsers only list a gamepad after one of its buttons was
// pressed while the page is open.
(function () {
  "use strict";
  var FLOATS = 6; // index, left x, left y, right x, right y (y down), held buttons as bits

  function ss_gamepads(ptr, max) {
    var pads = navigator.getGamepads ? navigator.getGamepads() : [];
    var out = new Float32Array(wasm_memory.buffer, ptr, max * FLOATS);
    var n = 0;
    for (var i = 0; i < pads.length && n < max; i++) {
      var p = pads[i];
      if (!p || !p.connected) continue;
      // bit b = button b of the "standard" layout (A B X Y, LB RB LT RT, Back Start, ..., d-pad);
      // gamepads the browser can't map to it ("mapping" empty) are used as they are
      var held = 0;
      for (var b = 0; b < p.buttons.length && b < 16; b++) {
        if (p.buttons[b].pressed) held |= 1 << b;
      }
      var a = p.axes;
      out.set([p.index, a[0] || 0, a[1] || 0, a[2] || 0, a[3] || 0, held], n * FLOATS);
      n++;
    }
    return n;
  }

  miniquad_add_plugin({
    register_plugin: function (importObject) {
      importObject.env.ss_gamepads = ss_gamepads;
    },
    version: 1,
    name: "scrap_siege_gamepad",
  });
})();
