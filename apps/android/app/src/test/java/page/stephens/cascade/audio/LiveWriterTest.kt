package page.stephens.cascade.audio

import org.junit.Assert.assertEquals
import org.junit.Test
import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer

class LiveWriterTest {
    private val sound = Effect.SetSound(live = true, height = 0.5f, distance = 1f, rain = 0f)

    /** Counts up through its samples, a thousandth at a time, from [from]. */
    private class Ramp(private var from: Int) : LiveSource {
        override fun render(frames: Int, sound: Effect.SetSound): FloatBuffer =
            FloatBuffer.allocate(2 * frames).apply { repeat(2 * frames) { put(it, from++ / 1000f) } }

        override fun close() {}
    }

    private fun play(live: LiveSource, frames: Int): List<Int> {
        val silence = ByteBuffer.allocate(frames * 4)
        val out = ByteBuffer.allocate(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
        LiveWriter(live).replace(silence, out, sound)
        assertEquals(0, silence.remaining())
        assertEquals(0, out.remaining())
        out.flip()
        return List(frames * 2) { out.getShort().toInt() }
    }

    @Test
    fun fillsTheBufferInOrderHoweverLong() {
        // More than one block, and not a whole number of them.
        val heard = play(Ramp(from = -2500), frames = 2500)
        assertEquals(List(5000) { Math.round((it - 2500) / 1000f * 32767).coerceIn(-32768, 32767) }, heard)
    }
}
