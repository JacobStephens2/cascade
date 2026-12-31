import AVFoundation
import CascadeSoundFFI

/// The live waterfall as an audio node: made as you listen by `cascade-sound`,
/// so there is nothing to load and nothing repeats.
///
/// Not `@MainActor`: the render block runs on the audio thread, so it must not
/// inherit an actor.
final class LiveWaterfall {
    /// Frees the Rust engine once nothing can render it any more. The render
    /// block holds this, so it lives as long as the node could still call it.
    private final class Handle {
        let pointer: OpaquePointer

        init(sampleRate: Double) {
            pointer = cascade_sound_new(Float(sampleRate), UInt64.random(in: .min ... .max))
        }

        deinit { cascade_sound_free(pointer) }
    }

    let sampleRate: Double
    let node: AVAudioSourceNode
    private let handle: Handle

    /// `nil` only if the system refuses the format.
    init?(sampleRate: Double) {
        guard let format = AVAudioFormat(
            commonFormat: .pcmFormatFloat32, sampleRate: sampleRate, channels: 2, interleaved: true
        ) else { return nil }

        let handle = Handle(sampleRate: sampleRate)
        self.sampleRate = sampleRate
        self.handle = handle
        // Real-time thread: no allocation, locks, Swift arrays or Objective-C
        // in here. Interleaved, so there is exactly one buffer.
        self.node = AVAudioSourceNode(format: format) { _, _, frameCount, bufferList -> OSStatus in
            let buffer = bufferList.pointee.mBuffers
            guard let data = buffer.mData else { return noErr }
            let room = Int(buffer.mDataByteSize) / (2 * MemoryLayout<Float>.size)
            cascade_sound_render(
                handle.pointer,
                data.assumingMemoryBound(to: Float.self),
                min(Int(frameCount), room)
            )
            return noErr
        }
    }

    /// Move the sliders, each 0–1. Safe while playing.
    func setScene(height: Float, distance: Float, rain: Float) {
        cascade_sound_set_scene(handle.pointer, height, distance, rain)
    }
}
