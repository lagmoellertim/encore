// C ABI over signalsmith::stretch::SignalsmithStretch<float>, with interleaved buffers.
#include <signalsmith-stretch.h>
#include <stddef.h>

namespace {
// Lets the library index an interleaved buffer as buffer[channel][frame].
struct Interleaved {
    float *data;
    int channels;
    struct Channel {
        float *data;
        int channel, stride;
        float &operator[](size_t frame) const { return data[frame * stride + channel]; }
    };
    Channel operator[](int channel) const { return Channel{data, channel, channels}; }
};
}

struct encore_stretch {
    signalsmith::stretch::SignalsmithStretch<float> inner;
    int channels;
};

extern "C" {

encore_stretch *encore_stretch_create(int channels, float sample_rate) {
    auto *s = new encore_stretch;
    s->channels = channels;
    s->inner.presetDefault(channels, sample_rate);
    return s;
}

void encore_stretch_destroy(encore_stretch *s) { delete s; }

size_t encore_stretch_input_latency(const encore_stretch *s) { return static_cast<size_t>(s->inner.inputLatency()); }

size_t encore_stretch_output_latency(const encore_stretch *s) { return static_cast<size_t>(s->inner.outputLatency()); }

void encore_stretch_set_transpose_semitones(encore_stretch *s, float semitones, float tonality_limit) {
    s->inner.setTransposeSemitones(semitones, tonality_limit);
}

void encore_stretch_seek(encore_stretch *s, float *input, size_t frames, double playback_rate) {
    s->inner.seek(Interleaved{input, s->channels}, static_cast<int>(frames), playback_rate);
}

void encore_stretch_process(encore_stretch *s, float *input, size_t in_frames, float *output, size_t out_frames) {
    s->inner.process(Interleaved{input, s->channels}, static_cast<int>(in_frames),
                     Interleaved{output, s->channels}, static_cast<int>(out_frames));
}

void encore_stretch_flush(encore_stretch *s, float *output, size_t frames) {
    s->inner.flush(Interleaved{output, s->channels}, static_cast<int>(frames));
}

}
