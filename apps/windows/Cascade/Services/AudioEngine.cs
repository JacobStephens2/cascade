using System;
using System.Diagnostics;
using System.IO;
using Microsoft.UI.Dispatching;
using Windows.Media.Core;
using Windows.Media.Playback;

namespace Cascade.Services;

/// <summary>
/// Plays the waterfall through one Windows.Media.Playback.MediaPlayer, from
/// one of two sources: the bundled recording, looped, or the live waterfall
/// made as you listen (<see cref="LiveSource"/>).
///
/// MediaPlaybackList with AutoRepeatEnabled = true is the documented Windows
/// pattern for looping a single track without the seam that
/// `IsLoopingEnabled` on a raw MediaPlayer produces.
///
/// SystemMediaTransportControls is wired through the same MediaPlayer
/// instance — see <see cref="SmtcController"/> — which is why both sources
/// share it.
///
/// The core hands us the final gain (0–1, mute and curve already applied);
/// we write it to <c>MediaPlayer.Volume</c> as given.
///
/// Call everything on the UI thread; the events are raised there too.
/// </summary>
public sealed class AudioEngine : IDisposable
{
    private readonly DispatcherQueue _dispatcher;
    private readonly MediaPlayer _player = new() { AutoPlay = false };

    private MediaPlaybackList? _recording;
    private LiveSource? _liveSource;

    // What the core last asked for.
    private bool _playing;
    private bool _live;
    private (double Height, double Distance, double Rain) _scene;

    // Whether the player holds the live source or the recording; null for
    // neither yet, or for one that failed and must be loaded afresh.
    private bool? _loadedLive;

    /// <summary>Sound is really coming out. May be raised more than once.</summary>
    public event Action? Started;

    /// <summary>The sound failed or ended by itself. Carries a message to show.</summary>
    public event Action<string>? Failed;

    public AudioEngine(DispatcherQueue dispatcher)
    {
        _dispatcher = dispatcher;
        _player.PlaybackSession.PlaybackStateChanged += OnPlaybackStateChanged;
        _player.MediaFailed += OnMediaFailed;
        _player.MediaEnded += OnMediaEnded;
    }

    public MediaPlayer Player => _player;

    /// <summary>Put the chosen source in the player. True if that changed it.</summary>
    private bool EnsureLoaded()
    {
        if (_loadedLive == _live) return false;

        var previousLive = _liveSource;
        _liveSource = null;
        if (_live)
        {
            _liveSource = new LiveSource();
            _liveSource.SetScene(_scene.Height, _scene.Distance, _scene.Rain);
        }

        // Windows holds more sound ready than the sliders can wait for unless
        // told this is real time. The recording has no sliders to wait for.
        _player.RealTimePlayback = _live;
        _player.Source = _liveSource?.PlaybackSource ?? LoadRecording();
        _loadedLive = _live;
        previousLive?.Dispose();
        return true;
    }

    private MediaPlaybackList LoadRecording()
    {
        if (_recording is not null) return _recording;

        // This app ships unpackaged (WindowsPackageType=None), so the
        // ms-appx:/// scheme has no package identity to resolve against and
        // MediaPlayer silently fails to open the asset. Load it by its real
        // path next to the executable instead. AppContext.BaseDirectory is the
        // install directory in both packaged and unpackaged builds, so this
        // works everywhere.
        var assetPath = Path.Combine(AppContext.BaseDirectory, "Assets", "waterfall.mp3");
        var item = new MediaPlaybackItem(MediaSource.CreateFromUri(new Uri(assetPath)));
        _recording = new MediaPlaybackList { AutoRepeatEnabled = true };
        _recording.Items.Add(item);
        return _recording;
    }

    public void Start(double gain)
    {
        _playing = true;
        var fresh = EnsureLoaded();
        _player.Volume = gain;
        _player.Play();

        // Usually the player reports Playing once sound is out. After a quick
        // pause and play it may never have left that state, so nothing would
        // be reported.
        if (!fresh && _player.PlaybackSession.PlaybackState == MediaPlaybackState.Playing) ReportStarted();
    }

    public void Pause()
    {
        _playing = false;
        _player.Pause();
    }

    public void SetVolume(double gain) => _player.Volume = gain;

    /// <summary>
    /// Choose the live waterfall or the recording, and set the live one's
    /// sliders (each 0–1). Switches at once if playing; otherwise the next
    /// <see cref="Start"/> does.
    /// </summary>
    public void SetSound(bool live, double height, double distance, double rain)
    {
        _live = live;
        _scene = (height, distance, rain);
        _liveSource?.SetScene(height, distance, rain);
        if (_playing && EnsureLoaded()) _player.Play();
    }

    // The player raises its events on its own threads, and they can arrive
    // after the user has moved on, so each is checked again on the UI thread.

    private void OnPlaybackStateChanged(MediaPlaybackSession session, object args)
    {
        if (session.PlaybackState == MediaPlaybackState.Playing) ReportStarted();
    }

    private void OnMediaFailed(MediaPlayer sender, MediaPlayerFailedEventArgs args)
    {
        Debug.WriteLine($"[Cascade] MediaFailed: {args.Error} - {args.ErrorMessage}");
        ReportStopped("The sound could not be played. Press Play to try again.");
    }

    // Neither source has an end, so stopping at one is a failure too. If the
    // sound goes on, it was only the recording starting over, or a source we
    // have since left.
    private void OnMediaEnded(MediaPlayer sender, object args) => _dispatcher.TryEnqueue(() =>
    {
        if (_player.PlaybackSession.PlaybackState is MediaPlaybackState.Paused or MediaPlaybackState.None)
            ReportStopped("The sound stopped. Press Play to start it again.");
    });

    private void ReportStarted() => _dispatcher.TryEnqueue(() =>
    {
        if (_playing) Started?.Invoke();
    });

    private void ReportStopped(string message) => _dispatcher.TryEnqueue(() =>
    {
        _loadedLive = null;
        _recording = null;
        if (!_playing) return;
        Pause();
        Failed?.Invoke(message);
    });

    public void Dispose()
    {
        _playing = false;
        _player.PlaybackSession.PlaybackStateChanged -= OnPlaybackStateChanged;
        _player.MediaFailed -= OnMediaFailed;
        _player.MediaEnded -= OnMediaEnded;
        _player.Dispose();
        _liveSource?.Dispose();
    }
}
