// SPDX-License-Identifier: Elastic-2.0
(function () {
  "use strict";
  var current = undefined;

  Object.defineProperty(globalThis, "console", {
    value: Object.freeze({ log: function () {} }),
    writable: false,
    configurable: false,
    enumerable: false
  });

  function requireLayout() {
    if (current === undefined || current === null) {
      throw new TypeError("custom layout has not been captured");
    }
    return current;
  }

  function expose(name, value) {
    Object.defineProperty(globalThis, name, {
      value: value,
      writable: false,
      configurable: false,
      enumerable: false
    });
  }

  expose("__tessera_capture", function () {
    if (typeof layout !== "function") {
      throw new TypeError("custom layout must define a global layout() function");
    }
    var value = layout();
    if (value === null || (typeof value !== "object" && typeof value !== "function")) {
      throw new TypeError("layout() must return an object");
    }
    current = value;
    var commands = [];
    if (value.commands !== null && value.commands !== undefined && typeof value.commands === "object") {
      var keys = Object.keys(value.commands);
      for (var index = 0; index < keys.length; index += 1) {
        var command = value.commands[keys[index]];
        if (command !== null && typeof command === "object" && typeof command.updateState === "function") {
          commands.push(keys[index]);
        }
      }
    }
    return JSON.stringify({
      commands: commands,
      extends: typeof value.extends === "string" ? value.extends : null,
      initialState: value.initialState === undefined ? null : value.initialState
    });
  });

  expose("__tessera_frames", function (windowsJson, screenJson, stateJson, extendedJson) {
    var value = requireLayout();
    if (typeof value.getFrameAssignments !== "function") {
      return "null";
    }
    var state = stateJson === "" ? value.initialState : JSON.parse(stateJson);
    // Match the sanitizeArguments wrapper semantics, including falsy -> undefined.
    state = state ? JSON.parse(JSON.stringify(state)) : undefined;
    var extended = extendedJson === "" ? undefined : JSON.parse(extendedJson);
    var result = value.getFrameAssignments(
      JSON.parse(windowsJson),
      JSON.parse(screenJson),
      state,
      extended
    );
    return JSON.stringify(result === undefined ? null : result);
  });

  expose("__tessera_update", function (changeJson, stateJson) {
    var value = requireLayout();
    if (typeof value.updateWithChange !== "function") {
      return "null";
    }
    var result = value.updateWithChange(JSON.parse(changeJson), JSON.parse(stateJson));
    return JSON.stringify(result === undefined ? null : result);
  });

  expose("__tessera_command", function (name, stateJson, focusedJson) {
    var value = requireLayout();
    if (value.commands === null || value.commands === undefined) {
      return "null";
    }
    var command = value.commands[name];
    if (command === null || typeof command !== "object" || typeof command.updateState !== "function") {
      return "null";
    }
    var state = JSON.parse(stateJson);
    var result = focusedJson === ""
      ? command.updateState(state)
      : command.updateState(state, JSON.parse(focusedJson));
    return JSON.stringify(result === undefined ? null : result);
  });
})();
