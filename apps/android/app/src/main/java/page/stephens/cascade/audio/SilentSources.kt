package page.stephens.cascade.audio

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.drm.DrmSessionManagerProvider
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.SilenceMediaSource
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import java.util.concurrent.TimeUnit

/**
 * Plays silence for every item, for [LiveWaterfallRenderers] to fill with the
 * live waterfall. Long enough that it rarely has to start over.
 */
@OptIn(UnstableApi::class)
object SilentSources : MediaSource.Factory {
    override fun createMediaSource(mediaItem: MediaItem): MediaSource =
        SilenceMediaSource.Factory()
            .setDurationUs(TimeUnit.DAYS.toMicros(1))
            .createMediaSource()
            .also { it.updateMediaItem(mediaItem) }

    override fun getSupportedTypes(): IntArray = intArrayOf(C.CONTENT_TYPE_OTHER)

    // Silence is neither protected nor loaded.
    override fun setDrmSessionManagerProvider(provider: DrmSessionManagerProvider) = this

    override fun setLoadErrorHandlingPolicy(policy: LoadErrorHandlingPolicy) = this
}
