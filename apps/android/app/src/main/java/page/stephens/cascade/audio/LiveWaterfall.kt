package page.stephens.cascade.audio

import com.sun.jna.Native
import com.sun.jna.Pointer
import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer

/** Sound made as you listen: stereo, endless, never the same twice. */
interface LiveSource {
    /** The next [frames] frames, left and right in turn, from index 0 of a
     *  buffer that is reused by the next call. */
    fun render(frames: Int, sound: Effect.SetSound): FloatBuffer

    fun close()
}

/**
 * The live waterfall from the Rust crate `cascade-sound`. Used by one thread
 * at a time, normally ExoPlayer's playback thread. Rendering allocates nothing
 * on either side of the boundary.
 */
class LiveWaterfall(sampleRate: Int) : LiveSource {
    private var handle: Pointer? = SoundLib.cascade_sound_new(sampleRate.toFloat(), System.nanoTime())
    private var bytes = floats(1024)
    private var samples = bytes.asFloatBuffer()
    private var address = Native.getDirectBufferPointer(bytes)

    override fun render(frames: Int, sound: Effect.SetSound): FloatBuffer {
        if (samples.capacity() < 2 * frames) {
            bytes = floats(frames)
            samples = bytes.asFloatBuffer()
            address = Native.getDirectBufferPointer(bytes)
        }
        val handle = checkNotNull(handle) { "rendered after close" }
        SoundLib.cascade_sound_set_scene(handle, sound.height, sound.distance, sound.rain)
        if (Native.SIZE_T_SIZE == 8) {
            SoundLib.cascade_sound_render(handle, address, frames.toLong())
        } else {
            SoundLib.cascade_sound_render(handle, address, frames)
        }
        return samples
    }

    override fun close() {
        handle?.let(SoundLib::cascade_sound_free)
        handle = null
    }

    private fun floats(frames: Int): ByteBuffer =
        ByteBuffer.allocateDirect(frames * 2 * Float.SIZE_BYTES).order(ByteOrder.nativeOrder())
}

/**
 * `sound_abi` in `crates/cascade-uniffi`, in the library the app already loads
 * for the core. Mapped directly, not through a JNA interface, because that
 * would create garbage on every call. Method names are the C names, so the
 * functions must stay public (Kotlin renames `internal` ones).
 */
@Suppress("FunctionName")
private object SoundLib {
    init {
        Native.register(SoundLib::class.java, "cascade_uniffi")
    }

    external fun cascade_sound_new(sampleRate: Float, seed: Long): Pointer
    external fun cascade_sound_set_scene(handle: Pointer, height: Float, distance: Float, rain: Float)

    // `frames` is a size_t: one mapping for 64-bit devices, one for 32-bit.
    external fun cascade_sound_render(handle: Pointer, out: Pointer, frames: Long)
    external fun cascade_sound_render(handle: Pointer, out: Pointer, frames: Int)
    external fun cascade_sound_free(handle: Pointer)
}
