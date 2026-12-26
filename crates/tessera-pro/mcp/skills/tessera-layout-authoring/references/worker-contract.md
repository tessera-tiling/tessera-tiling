# Layout worker contract

Source of truth: `crates/tessera-pro/worker/src/engine/sandbox.rs` (the prelude) and `crates/tessera-pro/worker/src/engine.rs`..

## The script

Define one global function. It is called once when the script loads:

```js
function layout() {
  return {
    name: "My layout",
    initialState: {},            // optional; JSON-serialisable
    getFrameAssignments: function (windows, screenFrame, state, extendedFrames) { /* ... */ },
    updateWithChange: function (change, state) { /* ... */ },          // optional
    commands: { command1: { updateState: function (state, focusedWindow) { /* ... */ } } }, // optional
    extends: "other-layout"      // optional string
  };
}
```

- `layout` not being a function, or its return value not being an object, is a `js_exception`.
- Every hook that is missing is treated as "not supported": the call returns null instead of failing.
- The prelude freezes `console` and exposes only `console.log` as a no-op.

## `getFrameAssignments`

- `windows`: array of window objects, each with a string `id` and a `frame`.
- `screenFrame`: `{ x, y, width, height }` of the area to fill, in global pixels.
- Return an object keyed by window `id`, each value `{ x, y, width, height }` and optionally `isMain` and `unconstrainedDimension` (`"horizontal"` or `"vertical"`).
- Returning `null` or `undefined` is accepted as "no assignments". Anything that is not an object, an id that was not passed in, or a malformed or out-of-scope frame is an `invalid_geometry` error.
- At most a bounded number of windows is accepted per request; an empty list yields an empty assignment map without calling the script.

## State

State is JSON. `state` arrives as the last value the host stored, or `initialState` before the first one. A hook returning a new value replaces it; returning `undefined` keeps it.

## Limits

32 MiB heap, 1 MiB stack, source at most 1 MiB, a wall-clock deadline per request (Tessera uses 250 ms for an evaluation). No filesystem, process, network or module loader.
