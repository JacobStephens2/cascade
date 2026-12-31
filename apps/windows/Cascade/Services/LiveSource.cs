using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using Windows.Media.Core;
using Windows.Media.MediaProperties;
using Windows.Media.Playback;

namespace Cascade.Services;

/// <summary>
/// Feeds the live waterfall to a MediaPlayer as an endless stream of PCM.
///
/// The player asks for one sample at a time, a little ahead of what is being
/// heard, and we render it on the spot. No duration is given and no sample is
/// ever refused, so the stream has no end; nor can it seek.
///
/// Good for one stay in the player: Windows closes a MediaStreamSource when
/// the player moves to another source, so make a new one to come back.
/// </summary>
public sealed class LiveSource : IDisposable
{
    private const int SampleRate = 48_000;

    // How much sound each request gets, and how much is kept ready. A slider
    // move is heard once what is ready has played, so this trades quick
    // sliders against riding out a busy moment on the PC.
    private static readonly TimeSpan ChunkLength = TimeSpan.FromMilliseconds(40);
    private static readonly TimeSpan ReadyLength = TimeSpan.FromMilliseconds(200);
    private const int ChunkBytes = SampleRate / 25 * WaterfallSound.Channels * sizeof(short);

    private readonly WaterfallSound _sound = new(SampleRate);
    private readonly MediaStreamSource _stream;
    private readonly MediaSource _source;

    // Requests come on Windows' own threads; this keeps them one at a time.
    private readonly object _lock = new();
    // Where the next chunk goes on the player's clock. Whole chunks add up
    // exactly, so a night of them does not drift.
    private TimeSpan _position;
    private bool _disposed;

    public LiveSource()
    {
        var format = AudioEncodingProperties.CreatePcm(SampleRate, WaterfallSound.Channels, 16);
        _stream = new MediaStreamSource(new AudioStreamDescriptor(format))
        {
            CanSeek = false,
            BufferTime = ReadyLength,
        };
        _stream.Starting += OnStarting;
        _stream.SampleRequested += OnSampleRequested;
        _source = MediaSource.CreateFromMediaStreamSource(_stream);
        PlaybackSource = new MediaPlaybackItem(_source);
    }

    public IMediaPlaybackSource PlaybackSource { get; }

    /// <summary>Set the sliders, each 0–1.</summary>
    public void SetScene(double height, double distance, double rain) =>
        _sound.SetScene(height, distance, rain);

    /// Raised on the first play and on every resume. A resume names no
    /// position, and we carry on where the last chunk ended.
    private void OnStarting(MediaStreamSource sender, MediaStreamSourceStartingEventArgs args)
    {
        lock (_lock)
        {
            if (args.Request.StartPosition is { } asked) _position = asked;
            args.Request.SetActualStartPosition(_position);
        }
    }

    private void OnSampleRequested(MediaStreamSource sender, MediaStreamSourceSampleRequestedEventArgs args)
    {
        lock (_lock)
        {
            // Leaving the request empty ends the stream.
            if (_disposed) return;

            // The player keeps each buffer until it has been heard, so every
            // chunk needs its own.
            var pcm = new byte[ChunkBytes];
            _sound.Render(MemoryMarshal.Cast<byte, short>(pcm.AsSpan()));

            var sample = MediaStreamSample.CreateFromBuffer(pcm.AsBuffer(), _position);
            sample.Duration = ChunkLength;
            sample.KeyFrame = true;
            args.Request.Sample = sample;
            _position += ChunkLength;
        }
    }

    /// <summary>Call once the player has let go of <see cref="PlaybackSource"/>.</summary>
    public void Dispose()
    {
        lock (_lock)
        {
            if (_disposed) return;
            _disposed = true;
        }
        _stream.Starting -= OnStarting;
        _stream.SampleRequested -= OnSampleRequested;
        _source.Dispose();
        _sound.Dispose();
    }
}
