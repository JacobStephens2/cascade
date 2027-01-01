package page.stephens.cascade.audio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import kotlin.math.abs

class SoundMixerTest {
    private val recording = Effect.SetSound(live = false, height = 0.5f, distance = 0.5f, rain = 0f)
    private val live = recording.copy(live = true)

    private class Flat : LiveSource {
        var rendered = 0
        var closed = false
        override fun render(frames: Int, sound: Effect.SetSound): FloatBuffer {
            check(!closed)
            rendered += frames
            return FloatBuffer.allocate(2 * frames).apply { repeat(2 * frames) { put(it, 0.5f) } }
        }
        override fun close() { closed = true }
    }

    private val made = mutableListOf<Flat>()
    private val mixer = SoundMixer(RATE) { Flat().also(made::add) }

    /** Mix [frames] frames of a recording whose every sample is 1000. */
    private fun play(frames: Int, sound: Effect.SetSound): List<Int> {
        val input = ByteBuffer.allocate(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
        repeat(frames * 2) { input.putShort(1000) }
        input.flip()
        val out = ByteBuffer.allocate(frames * 4).order(ByteOrder.LITTLE_ENDIAN)
        mixer.mix(input, out, sound)
        assertEquals(0, input.remaining())
        assertEquals(0, out.remaining())
        out.flip()
        return List(frames * 2) { out.getShort().toInt() }
    }

    @Test
    fun recordingPassesThroughAndMakesNoLiveSound() {
        assertTrue(play(5_000, recording).all { it == 1000 })
        assertTrue(made.isEmpty())
    }

    @Test
    fun startsOnTheChosenSound() {
        assertTrue(play(5_000, live).all { it == LIVE })
        assertEquals(5_000, made.single().rendered)
    }

    @Test
    fun switchesBothWaysWithoutAJump() {
        play(1_000, recording)
        val there = play(RATE, live)
        assertEquals(LIVE, there.last())
        val back = play(RATE, recording)
        assertEquals(1000, back.last())
        // One side of the sound, end to end: no step a listener would hear as
        // a click, and never a dip below the quieter sound.
        val left = (there + back).filterIndexed { i, _ -> i % 2 == 0 }
        assertTrue(left.zipWithNext().all { (a, b) -> abs(a - b) < LIVE / 20 })
        assertTrue(left.all { it >= 999 })
        // Gone once it can no longer be heard, and fresh the next time.
        assertTrue(made.single().closed)
        play(100, live)
        assertEquals(2, made.size)
    }

    private companion object {
        const val RATE = 48_000
        const val LIVE = 16_384
    }
}
