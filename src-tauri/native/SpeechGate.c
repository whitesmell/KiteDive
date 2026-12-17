// One 16 kHz stream per microphone session. All calls are serialized by the host.
#include <sherpa-onnx/c-api/c-api.h>
#include <math.h>
#include <stdlib.h>

typedef struct {
    const SherpaOnnxVoiceActivityDetector *vad;
    float prev, hp, floor, gain, block[512];
    int used, total, started;
} Gate;

void *od_gate_open(const char *model) {
    SherpaOnnxVadModelConfig c = {0};
    c.sample_rate = 16000;
    c.num_threads = 1;
    c.provider = "cpu";
    c.silero_vad = (SherpaOnnxSileroVadModelConfig){
        .model = model, .threshold = .35f, .window_size = 512,
        .min_speech_duration = .20f, .min_silence_duration = 1.25f,
        .max_speech_duration = 18.f
    };
    Gate *g = calloc(1,sizeof(*g));
    if (!g) return NULL;
    g->vad = SherpaOnnxCreateVoiceActivityDetector(&c, 21);
    if (!g->vad) { free(g); return NULL; }
    g->floor = .0005f;
    g->gain = 2;
    return g;
}

void od_gate_close(Gate *g) {
    if (!g) return;
    SherpaOnnxDestroyVoiceActivityDetector(g->vad);
    free(g);
}

// Return 0 for background, 1 during speech and 2 at an utterance boundary.
// The host keeps pre-roll so the initial syllable survives detection latency.
int od_gate_feed(Gate *g, const float *in, int n, int16_t *out, int *start, int *end) {
    float energy = 0;
    for (int i=0;i<n;i++) {
        float x=in[i];
        g->hp = .965f*(g->hp+x-g->prev);
        g->prev=x;
        energy+=g->hp*g->hp;
        float y=g->hp*g->gain;
        out[i]=(int16_t)(32767*fminf(1,fmaxf(-1,y)));
        g->block[g->used++]=y;
        if (g->used==512) {
            SherpaOnnxVoiceActivityDetectorAcceptWaveform(g->vad,g->block,512);
            g->used=0;
            g->total+=512;
            if (!g->started && SherpaOnnxVoiceActivityDetectorDetected(g->vad)) {
                g->started=1;
                *start=g->total>11200 ? g->total-11200 : 0;
            }
        }
    }
    if (!SherpaOnnxVoiceActivityDetectorEmpty(g->vad)) {
        const SherpaOnnxSpeechSegment *s=SherpaOnnxVoiceActivityDetectorFront(g->vad);
        *start=s->start>5600 ? s->start-5600 : 0;
        *end=s->start+s->n+4800;
        SherpaOnnxDestroySpeechSegment(s);
        return 2;
    }
    float rms=sqrtf(energy/fmaxf(1,n));
    if (!g->started) g->floor += (rms-g->floor)*(rms<g->floor?.25f:.015f);
    // Reduce steady background gently. Bound gain to avoid amplifying silence.
    float snr=rms/fmaxf(.0001f,g->floor);
    float target=fminf(12,.095f/fmaxf(.001f,rms))*fminf(1,.35f+.22f*snr);
    g->gain+=(target-g->gain)*(target<g->gain?.8f:.22f);
    return g->started;
}
