import AVFoundation
import Foundation

/// Plays one of two sources: the recording, or the live waterfall.
///
/// The live waterfall is a source node made by `LiveWaterfall`; it needs no
/// asset. The recording goes through AVAudioPlayerNode for sample-accurate
/// gapless looping: we decode the bundled asset, only when it is the one to
/// play, into a PCM buffer and schedule it with `.loops`. That
/// sidesteps MP3/AAC encoder padding entirely — the loop seam is exactly the
/// buffer's frame count, no silent frames before/after.
///
/// Volume goes through `mixerNode.outputVolume` with a short linear ramp so
/// the slider doesn't click. The core hands us the final gain (0–1, mute and
/// curve already applied); we write it as given. Fades and mute act on the
/// mixer, so they are the same for both sources.
@MainActor
final class AudioEngine {
    private let engine = AVAudioEngine()
    private let player = AVAudioPlayerNode()
    private var mixer: AVAudioMixerNode { engine.mainMixerNode }

    private var buffer: AVAudioPCMBuffer?
    /// The stop that `pause()` runs once its fade-out finishes. `start()`
    /// cancels it, so Play pressed mid-fade isn't silenced a moment later.
    private var pendingStop: DispatchWorkItem?

    /// The core's choice of source, and the live sliders (0–1).
    private var useLive = false
    private var scene: (height: Float, distance: Float, rain: Float) = (0.5, 0.5, 0)
    /// Attached to the engine for as long as it is set.
    private var live: LiveWaterfall?
    /// What is heard: 0 is all recording, 1 is all live.
    private var liveShare: Float = 0
    private var crossfade: Timer?

    init() {
        engine.attach(player)
        engine.connect(player, to: mixer, format: nil)
        // Silent until the first `start()` fades in; a mixer starts at 1.
        mixer.outputVolume = 0
    }

    /// Start (or resume) the chosen source at the given gain. Idempotent.
    /// Throws if there will be no sound.
    func start(gain: Float) throws {
        pendingStop?.cancel()
        pendingStop = nil
        do {
            configureSessionForPlayback()
            try bringInChosenSource()
        } catch {
            pause()
            throw error
        }
        setVolume(gain: gain, rampMs: 400)
    }

    /// Choose the source and move the live sliders (each 0–1). If playing, the
    /// two sources crossfade; if not, the next `start()` uses the choice.
    func setSound(live useLive: Bool, height: Float, distance: Float, rain: Float) {
        scene = (height, distance, rain)
        live?.setScene(height: height, distance: distance, rain: rain)
        guard useLive != self.useLive else { return }
        self.useLive = useLive
        guard engine.isRunning, pendingStop == nil else { return }
        do {
            try bringInChosenSource()
        } catch {
            // The old source plays on, so there is still sound; the next
            // `start()` tries again and reports it.
            NSLog("[Cascade] AudioEngine.setSound failed: \(error)")
        }
    }

    /// Quick fade so pause doesn't pop, then stop the whole engine, not just
    /// the node. A route change (e.g. AirPods disconnecting back to the Mac's
    /// speakers) can swap the output device under a running engine without an
    /// `AVAudioEngineConfigurationChange`; the output unit keeps the old
    /// device's max frames per slice and every render fails with
    /// `kAudioUnitErr_TooManyFramesToProcess`, while `isRunning` stays true.
    /// Stopping here makes the next `start()` re-initialize against whatever
    /// device is current — the same reset a relaunch used to be needed for.
    func pause() {
        setVolume(gain: 0, rampMs: 300)
        pendingStop?.cancel()
        let stop = DispatchWorkItem { [weak self] in
            guard let self else { return }
            self.player.pause()
            self.engine.stop()
            self.pendingStop = nil
        }
        pendingStop = stop
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: stop)
    }

    func setVolume(gain target: Float, rampMs: Int = 80) {
        let steps = max(1, rampMs / 16)
        let startValue = mixer.outputVolume
        let delta = (target - startValue) / Float(steps)
        // Tiny CADisplayLink-style linear ramp on the main run loop. Cheap and
        // good enough for a non-game app.
        var stepIndex = 0
        Timer.scheduledTimer(withTimeInterval: 0.016, repeats: true) { [weak self] timer in
            guard let self else { timer.invalidate(); return }
            stepIndex += 1
            if stepIndex >= steps {
                self.mixer.outputVolume = target
                timer.invalidate()
            } else {
                self.mixer.outputVolume = startValue + delta * Float(stepIndex)
            }
        }
    }

    // MARK: - Sources

    /// Get the chosen source sounding: at once if the engine was stopped,
    /// else by crossfading from whatever is heard now.
    private func bringInChosenSource() throws {
        if useLive {
            try addLiveIfNeeded()
        } else {
            try loadAssetIfNeeded()
        }
        let wasRunning = engine.isRunning
        if !wasRunning {
            finishSwitch()
            engine.prepare()
            try engine.start()
        }
        if !useLive, !player.isPlaying {
            if let buffer {
                player.scheduleBuffer(buffer, at: nil, options: [.loops, .interrupts])
            }
            player.play()
        }
        if wasRunning { crossfadeToChosenSource() }
    }

    private func crossfadeToChosenSource() {
        crossfade?.invalidate()
        let from = liveShare
        let target: Float = useLive ? 1 : 0
        guard from != target else { finishSwitch(); return }
        let steps = 32 // about half a second
        var stepIndex = 0
        let timer = Timer(timeInterval: 0.016, repeats: true) { [weak self] timer in
            guard let self else { timer.invalidate(); return }
            stepIndex += 1
            if stepIndex >= steps {
                self.finishSwitch()
            } else {
                self.setLiveShare(from + (target - from) * Float(stepIndex) / Float(steps))
            }
        }
        crossfade = timer
        // Common modes, so scrolling or dragging a slider doesn't hold it up.
        RunLoop.main.add(timer, forMode: .common)
    }

    /// Only the chosen source from here on; drop the other, and with it the
    /// decoded recording's memory.
    private func finishSwitch() {
        crossfade?.invalidate()
        crossfade = nil
        setLiveShare(useLive ? 1 : 0)
        if useLive {
            player.stop()
            buffer = nil
        } else {
            removeLive()
        }
    }

    /// Equal power, since the two sources are unrelated noise: a straight
    /// crossfade would dip in the middle.
    private func setLiveShare(_ share: Float) {
        liveShare = share
        player.volume = cos(share * .pi / 2)
        live?.node.volume = sin(share * .pi / 2)
    }

    /// Make the live waterfall at the output's sample rate, and remake it if
    /// the output has changed. That only happens with the engine stopped, so
    /// what is playing is never cut.
    private func addLiveIfNeeded() throws {
        let rate = outputSampleRate()
        if let live, !engine.isRunning, live.sampleRate != rate { removeLive() }
        guard live == nil else { return }
        guard let made = LiveWaterfall(sampleRate: rate),
              let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 2)
        else {
            throw NSError(domain: "Cascade", code: 3, userInfo: [
                NSLocalizedDescriptionKey: "could not make the live waterfall"
            ])
        }
        made.setScene(height: scene.height, distance: scene.distance, rain: scene.rain)
        live = made
        engine.attach(made.node)
        setLiveShare(liveShare) // its volume, before it can be heard
        engine.connect(made.node, to: mixer, format: format)
    }

    private func removeLive() {
        guard let live else { return }
        engine.detach(live.node)
        self.live = nil
    }

    /// Kept to what `cascade_sound_new` accepts; the mixer converts the rest.
    /// The rate reads 0 when there is no output device.
    private func outputSampleRate() -> Double {
        let rate = engine.outputNode.outputFormat(forBus: 0).sampleRate
        return rate > 0 ? min(max(rate, 8_000), 192_000) : 48_000
    }

    private func loadAssetIfNeeded() throws {
        guard buffer == nil else { return }
        guard let url = assetURL() else {
            throw NSError(domain: "Cascade", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "waterfall asset not found in bundle"
            ])
        }
        let file = try AVAudioFile(forReading: url)
        let format = file.processingFormat
        let frameCount = AVAudioFrameCount(file.length)
        guard let buf = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frameCount) else {
            throw NSError(domain: "Cascade", code: 2, userInfo: [
                NSLocalizedDescriptionKey: "could not allocate PCM buffer"
            ])
        }
        try file.read(into: buf)
        self.buffer = buf
    }

    /// Look in a couple of likely places. Xcode flat-bundles resources by
    /// default; the build script writes the converted `waterfall.m4a` into
    /// the app bundle's `Resources/`.
    private func assetURL() -> URL? {
        let candidates: [(String, String)] = [
            ("waterfall", "m4a"),
            ("waterfall", "caf"),
            ("waterfall", "wav"),
        ]
        for (name, ext) in candidates {
            if let url = Bundle.main.url(forResource: name, withExtension: ext) {
                return url
            }
        }
        return nil
    }

    /// iOS requires us to opt into background-capable audio playback through
    /// `AVAudioSession.playback`; macOS has no equivalent session concept.
    /// Called every `start()` because route changes / interruptions can quietly
    /// deactivate the session and there's no harm in re-asserting it.
    private func configureSessionForPlayback() {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, mode: .default,
                                 options: [.allowAirPlay, .allowBluetoothA2DP])
        try? session.setActive(true)
        #endif
    }
}
