using System;
using System.Runtime.InteropServices;

namespace Cascade.Services;

/// <summary>
/// The live waterfall: P/Invoke over the sound half of the C ABI (see
/// <c>sound_abi</c> in <c>crates/cascade-uniffi/src/lib.rs</c>), in the same
/// DLL as <see cref="CoreBridge"/>. Makes sound for as long as it is asked to;
/// nothing repeats.
///
/// <see cref="SetScene"/> may be called from any thread while another renders.
/// <see cref="Render"/> takes one caller at a time. Disposing during a render
/// is safe: a P/Invoke holds its <see cref="SafeHandle"/>, so the native side
/// is freed only when the render returns.
/// </summary>
public sealed class WaterfallSound : IDisposable
{
    private const string DllName = "cascade_uniffi";

    [DllImport(DllName, EntryPoint = "cascade_sound_new", CallingConvention = CallingConvention.Cdecl)]
    private static extern SoundHandle SoundNew(float sampleRate, ulong seed);

    [DllImport(DllName, EntryPoint = "cascade_sound_set_scene", CallingConvention = CallingConvention.Cdecl)]
    private static extern void SoundSetScene(SoundHandle handle, float height, float distance, float rain);

    [DllImport(DllName, EntryPoint = "cascade_sound_render", CallingConvention = CallingConvention.Cdecl)]
    private static extern void SoundRender(SoundHandle handle, [Out] float[] interleaved, nuint frames);

    [DllImport(DllName, EntryPoint = "cascade_sound_free", CallingConvention = CallingConvention.Cdecl)]
    private static extern void SoundFree(IntPtr handle);

    private sealed class SoundHandle : SafeHandle
    {
        // Public and parameterless so the P/Invoke marshaller can create it.
        public SoundHandle() : base(IntPtr.Zero, ownsHandle: true) { }

        public override bool IsInvalid => handle == IntPtr.Zero;

        protected override bool ReleaseHandle()
        {
            SoundFree(handle);
            return true;
        }
    }

    public const int Channels = 2;

    private readonly SoundHandle _handle;
    private float[] _floats = [];

    public WaterfallSound(int sampleRate)
    {
        // The same seed gives the same sound, so take a fresh one each time.
        _handle = SoundNew(sampleRate, (ulong)Random.Shared.NextInt64());
        if (_handle.IsInvalid)
        {
            throw new InvalidOperationException("cascade_sound_new returned a null handle");
        }
    }

    /// <summary>Set the sliders, each 0–1.</summary>
    public void SetScene(double height, double distance, double rain) =>
        SoundSetScene(_handle, (float)height, (float)distance, (float)rain);

    /// <summary>
    /// Fill <paramref name="pcm"/> with the next stretch of sound, as 16-bit
    /// samples, left and right in turn.
    /// </summary>
    public void Render(Span<short> pcm)
    {
        if (_floats.Length != pcm.Length) _floats = new float[pcm.Length];
        SoundRender(_handle, _floats, (nuint)(pcm.Length / Channels));
        for (var i = 0; i < pcm.Length; i++)
        {
            pcm[i] = (short)MathF.Round(Math.Clamp(_floats[i], -1f, 1f) * short.MaxValue);
        }
    }

    public void Dispose() => _handle.Dispose();
}
