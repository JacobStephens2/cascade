package page.stephens.cascade.audio

import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Turns the recording's samples into what should be heard: the recording, the
 * live waterfall, or a short crossfade between them. The live waterfall exists
 * only while it can be heard, so listening to the recording costs nothing.
 */
class SoundMixer(
    private val sampleRate: Int,
    private val newLive: (sampleRate: Int) -> LiveSource,
) {
    private var live: LiveSource? = null

    /** How much of the sound is live, 0–1; null until the first [mix], which
     *  starts on the chosen sound rather than fading to it. */
    private var liveShare: Float? = null

    /** Read all of [recording] (16-bit stereo) and write as much to [out]. */
    fun mix(recording: ByteBuffer, out: ByteBuffer, sound: Effect.SetSound) {
        val target = if (sound.live) 1f else 0f
        var share = liveShare ?: target
        val step = 1f / (FADE_SECONDS * sampleRate)

        while (recording.remaining() >= FRAME_BYTES) {
            if (share == 0f && target == 0f) {
                out.put(recording)
                break
            }
            val source = live ?: newLive(sampleRate).also { live = it }
            val frames = min(recording.remaining() / FRAME_BYTES, MAX_FRAMES)
            val samples = source.render(frames, sound)
            for (i in 0 until frames) {
                if (share < target) share = min(share + step, target)
                if (share > target) share = maxOf(share - step, target)
                // The two sounds are unrelated noise, so their powers add up.
                val liveGain = sqrt(share)
                val recordingGain = sqrt(1f - share)
                for (side in 0..1) {
                    val mixed = recording.getShort() * recordingGain +
                        samples.get(2 * i + side) * liveGain * Short.MAX_VALUE
                    out.putShort(
                        Math.round(mixed)
                            .coerceIn(Short.MIN_VALUE.toInt(), Short.MAX_VALUE.toInt())
                            .toShort(),
                    )
                }
            }
        }
        liveShare = share
        if (share == 0f) close()
    }

    fun close() {
        live?.close()
        live = null
    }

    private companion object {
        const val FADE_SECONDS = 0.15f
        const val FRAME_BYTES = 4
        const val MAX_FRAMES = 1024
    }
}
