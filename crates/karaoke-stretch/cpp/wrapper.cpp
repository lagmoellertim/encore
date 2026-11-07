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

struct aura_stretch {
    signalsmith::stretch::SignalsmithStretch<float> inner;
    int channels;
};

extern "C" {

aura_stretch *aura_stretch_create(int channels, float sample_rate) {
    auto *s = new aura_stretch;
    s->channels = channels;
    s->inner.presetDefault(channels, sample_rate);
    return s;
}

void aura_stretch_destroy(aura_stretch *s) { delete s; }

size_t aura_stretch_input_latency(const aura_stretch *s) { return static_cast<size_t>(s->inner.inputLatency()); }

size_t aura_stretch_output_latency(const aura_stretch *s) { return static_cast<size_t>(s->inner.outputLatency()); }

void aura_stretch_set_transpose_semitones(aura_stretch *s, float semitones, float tonality_limit) {
    s->inner.setTransposeSemitones(semitones, tonality_limit);
}

void aura_stretch_seek(aura_stretch *s, float *input, size_t frames, double playback_rate) {
    s->inner.seek(Interleaved{input, s->channels}, static_cast<int>(frames), playback_rate);
}

void aura_stretch_process(aura_stretch *s, float *input, size_t in_frames, float *output, size_t out_frames) {
    s->inner.process(Interleaved{input, s->channels}, static_cast<int>(in_frames),
                     Interleaved{output, s->channels}, static_cast<int>(out_frames));
}

void aura_stretch_flush(aura_stretch *s, float *output, size_t frames) {
    s->inner.flush(Interleaved{output, s->channels}, static_cast<int>(frames));
}

}
