package page.stephens.cascade.audio

import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer
import kotlin.math.min

/** Writes a [LiveSource] as 16-bit stereo. */
class LiveWriter(private val live: LiveSource) {
    /** Use up all of [silence] and write as much sound to [out]. */
    fun replace(silence: ByteBuffer, out: ByteBuffer, sound: Effect.SetSound) {
        var left = silence.remaining() / FRAME_BYTES
        silence.position(silence.limit())
        while (left > 0) {
            val frames = min(left, MAX_FRAMES)
            val samples = live.render(frames, sound)
            for (i in 0 until 2 * frames) {
                val sample = Math.round(samples.get(i) * Short.MAX_VALUE)
                out.putShort(sample.coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt()).toShort())
            }
            left -= frames
        }
    }

    fun close() = live.close()

    private companion object {
        const val FRAME_BYTES = 4
        const val MAX_FRAMES = 1024
    }
}
