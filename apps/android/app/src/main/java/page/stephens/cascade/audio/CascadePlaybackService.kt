package page.stephens.cascade.audio

import android.content.Intent
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import page.stephens.cascade.CascadeApp

/**
 * Hosts the Media3 ExoPlayer + MediaSession. Lives in its own process-bound
 * service so playback continues when the activity is backgrounded and shows
 * media controls on the lock screen / system shade.
 *
 * The service intentionally knows nothing about timers, fades, or volume
 * curves — that lives in the Rust core. The UI tells the service what to do
 * via [androidx.media3.session.MediaController]; everything else is a thin
 * wrapper around ExoPlayer state. The one thing it takes from the core itself
 * is which sound to make, read as each buffer is played.
 */
class CascadePlaybackService : MediaSessionService() {
    private var mediaSession: MediaSession? = null

    @OptIn(UnstableApi::class)
    override fun onCreate() {
        super.onCreate()
        val bridge = (application as CascadeApp).bridgeHolder
        val renderers = LiveWaterfallRenderers(this) { bridge.sound }
        val player = ExoPlayer.Builder(this, renderers).build().apply {
            // The live waterfall is made as it plays, so keep the processor
            // awake while playing with the screen off.
            setWakeMode(C.WAKE_MODE_LOCAL)
            // The 13-minute waterfall loop is bundled as an asset; play it on repeat.
            // Set explicit metadata so the lock screen shows "The Falls" rather than
            // whatever title is embedded in the .ogg; PlaybackController updates the
            // artist line with the running timer.
            setMediaItem(nowPlayingItem(artist = DEFAULT_TRACK))
            repeatMode = Player.REPEAT_MODE_ONE
            playWhenReady = false
            prepare()
        }
        mediaSession = MediaSession.Builder(this, player).build()
    }

    companion object {
        const val WATERFALL_URI = "asset:///sounds/waterfall.ogg"
        const val WATERFALL_MEDIA_ID = "cascade-waterfall"
        const val APP_TITLE = "Cascade"
        const val DEFAULT_TRACK = "The Falls"

        /** Build the looping waterfall item with now-playing metadata. */
        fun nowPlayingItem(artist: String): MediaItem =
            MediaItem.Builder()
                .setUri(WATERFALL_URI)
                .setMediaId(WATERFALL_MEDIA_ID)
                .setMediaMetadata(
                    MediaMetadata.Builder()
                        .setTitle(APP_TITLE)
                        .setArtist(artist)
                        .build(),
                )
                .build()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? =
        mediaSession

    override fun onTaskRemoved(rootIntent: Intent?) {
        val player = mediaSession?.player ?: return super.onTaskRemoved(rootIntent)
        // Match the iOS / web behavior: if the user swipes the app away while
        // it's paused, kill the service. While playing, keep going.
        if (!player.playWhenReady) stopSelf()
    }

    override fun onDestroy() {
        mediaSession?.run {
            player.release()
            release()
        }
        mediaSession = null
        super.onDestroy()
    }
}
