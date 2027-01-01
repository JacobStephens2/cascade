# The blind listening test

One page with 20 pairs of 8-second clips, one from the recording and one made
by the engine. It is built to be published as a Claude artifact, where signed-in
listeners' answers can be saved; elsewhere a listener copies their result.

```sh
cargo build --release -p cascade-sound --example render
cargo build --release -p cascade-sound-wasm --target wasm32-unknown-unknown
cd crates/cascade-sound/listening-test
cp ../../../target/wasm32-unknown-unknown/release/cascade_sound_wasm.wasm engine.wasm
python clips.py ../../../target/release/examples/render 7   # any new number
python build.py                                              # writes index.html
```

Publish `index.html`, `sound.js`, `scene.js`, `worklet.js` and `clips/`. For a
new engine, raise `round` in `content.json` and update its text.
