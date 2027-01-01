package page.stephens.cascade.audio

import android.content.Context
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.audio.DefaultAudioTrackBufferSizeProvider
import page.stephens.cascade.core.Effect
import java.nio.ByteBuffer

/**
 * ExoPlayer's usual renderers, with the live waterfall as the last step before
 * the speaker.
 *
 * The player plays silence ([SilentSources]) and the live waterfall replaces it
 * on the way out. So the notification, media keys, volume and playback reports
 * are all ExoPlayer's own.
 *
 * [sound] is read for every buffer, so it must be cheap and thread-safe.
 */
@OptIn(UnstableApi::class)
class LiveWaterfallRenderers(
    context: Context,
    private val sound: () -> Effect.SetSound,
) : DefaultRenderersFactory(context) {
    override fun buildAudioSink(
        context: Context,
        enableFloatOutput: Boolean,
        enableAudioTrackPlaybackParams: Boolean,
    ): AudioSink = DefaultAudioSink.Builder(context)
        .setEnableFloatOutput(enableFloatOutput)
        .setEnableAudioTrackPlaybackParams(enableAudioTrackPlaybackParams)
        .setAudioProcessors(arrayOf(LiveWaterfallProcessor(sound)))
        // A slider is heard once the sound already queued has played, so
        // queue at most half a second (the default goes up to 0.75 s).
        .setAudioTrackBufferSizeProvider(
            DefaultAudioTrackBufferSizeProvider.Builder()
                .setMaxPcmBufferDurationUs(500_000)
                .build(),
        )
        .build()
}

/** Used by the playback thread, which makes all these calls. */
@OptIn(UnstableApi::class)
private class LiveWaterfallProcessor(
    private val sound: () -> Effect.SetSound,
) : BaseAudioProcessor() {
    private var writer: LiveWriter? = null
    private var writerRate = 0

    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat {
        if (inputAudioFormat.encoding != C.ENCODING_PCM_16BIT || inputAudioFormat.channelCount != 2) {
            throw AudioProcessor.UnhandledAudioFormatException(inputAudioFormat)
        }
        return inputAudioFormat
    }

    // Also flushed each time the silence starts over, so the waterfall carries
    // on unless the sample rate changed.
    override fun onFlush() {
        if (inputAudioFormat.sampleRate != writerRate) onReset()
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        if (!inputBuffer.hasRemaining()) return
        val writer = writer ?: LiveWriter(LiveWaterfall(inputAudioFormat.sampleRate)).also {
            writer = it
            writerRate = inputAudioFormat.sampleRate
        }
        val out = replaceOutputBuffer(inputBuffer.remaining())
        writer.replace(inputBuffer, out, sound())
        out.flip()
    }

    override fun onReset() {
        writer?.close()
        writer = null
        writerRate = 0
    }
}
