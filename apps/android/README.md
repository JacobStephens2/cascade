# Cascade — Android

Native Kotlin + Jetpack Compose shell over `cascade-core` via UniFFI.

End users: install from
[cascade.stephens.page/apps](https://cascade.stephens.page/apps)
(sideload APK). This README is for building from source.

```bash
./gradlew :app:assembleDebug
```

Needs the Android SDK + NDK. Open `apps/android` in Android Studio, or run
the Gradle task above.

The "Live waterfall" switch swaps the recording for sound made as you listen
(`crates/cascade-sound`). ExoPlayer still plays the recording underneath, and
`audio/LiveWaterfallRenderers.kt` replaces its samples on the way to the speaker.

`./gradlew :app:testDebugUnitTest` runs the unit tests; they need no device.
