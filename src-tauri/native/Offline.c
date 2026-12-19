// Single utterance or persistent daemon, 16 kHz mono signed PCM over stdin. No audio files.
#include <sherpa-onnx/c-api/c-api.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define OD_ASR_MAX_SAMPLES (16000 * 20)
#define OD_ASR_MAX_BYTES ((uint32_t)(sizeof(int16_t) * OD_ASR_MAX_SAMPLES))

static const SherpaOnnxOfflineRecognizer *create_recognizer(const char *model, const char *tokens) {
    SherpaOnnxOfflineRecognizerConfig cfg = {0};
    cfg.feat_config.sample_rate = 16000;
    cfg.feat_config.feature_dim = 80;
    cfg.model_config.tokens = tokens;
    cfg.model_config.sense_voice.model = model;
    cfg.model_config.sense_voice.language = "zh";
    cfg.model_config.num_threads = 2;
    cfg.model_config.provider = "cpu";
    cfg.decoding_method = "greedy_search";
    return SherpaOnnxCreateOfflineRecognizer(&cfg);
}

static int run_daemon(const char *model, const char *tokens) {
    const SherpaOnnxOfflineRecognizer *r = create_recognizer(model, tokens);
    if (!r) return 5;
    static int16_t raw_pcm[OD_ASR_MAX_SAMPLES];
    static float samples[OD_ASR_MAX_SAMPLES];
    for (;;) {
        uint8_t hdr[4];
        size_t got = fread(hdr, 1, sizeof(hdr), stdin);
        if (got == 0) {
            if (ferror(stdin)) {
                SherpaOnnxDestroyOfflineRecognizer(r);
                return 4;
            }
            break;
        }
        if (got != sizeof(hdr)) {
            SherpaOnnxDestroyOfflineRecognizer(r);
            return 4;
        }
        uint32_t byte_len = (uint32_t)hdr[0]
                          | ((uint32_t)hdr[1] << 8)
                          | ((uint32_t)hdr[2] << 16)
                          | ((uint32_t)hdr[3] << 24);
        if (byte_len == 0) break;
        if ((byte_len % 2u) != 0 || byte_len > OD_ASR_MAX_BYTES) {
            SherpaOnnxDestroyOfflineRecognizer(r);
            return 3;
        }
        size_t read_bytes = fread(raw_pcm, 1, byte_len, stdin);
        if (read_bytes != byte_len || ferror(stdin)) {
            SherpaOnnxDestroyOfflineRecognizer(r);
            return 4;
        }
        int n = (int)(byte_len / 2u);
        for (int i = 0; i < n; i++) {
            samples[i] = raw_pcm[i] / 32768.f;
        }
        const SherpaOnnxOfflineStream *s = SherpaOnnxCreateOfflineStream(r);
        if (!s) {
            SherpaOnnxDestroyOfflineRecognizer(r);
            return 6;
        }
        SherpaOnnxAcceptWaveformOffline(s, 16000, samples, n);
        SherpaOnnxDecodeOfflineStream(r, s);
        const SherpaOnnxOfflineRecognizerResult *result = SherpaOnnxGetOfflineStreamResult(s);
        if (!result) {
            SherpaOnnxDestroyOfflineStream(s);
            SherpaOnnxDestroyOfflineRecognizer(r);
            return 7;
        }
        if (result->text) {
            for (const char *p = result->text; *p; p++) {
                if (*p == '\r' || *p == '\n') continue;
                fputc((unsigned char)*p, stdout);
            }
        }
        fputc('\n', stdout);
        fflush(stdout);
        SherpaOnnxDestroyOfflineRecognizerResult(result);
        SherpaOnnxDestroyOfflineStream(s);
    }
    SherpaOnnxDestroyOfflineRecognizer(r);
    return 0;
}

int main(int argc, char **argv) {
    if (argc == 4 && strcmp(argv[1], "--daemon") == 0) {
        return run_daemon(argv[2], argv[3]);
    }
    if (argc != 3) return 2;
    static float samples[OD_ASR_MAX_SAMPLES];
    int n = 0;
    int16_t word;
    while (fread(&word, sizeof(word), 1, stdin)) {
        if (n >= OD_ASR_MAX_SAMPLES) return 3;
        samples[n++] = word / 32768.f;
    }
    if (!n || ferror(stdin)) return 4;
    const SherpaOnnxOfflineRecognizer *r = create_recognizer(argv[1], argv[2]);
    if (!r) return 5;
    const SherpaOnnxOfflineStream *s = SherpaOnnxCreateOfflineStream(r);
    if (!s) {
        SherpaOnnxDestroyOfflineRecognizer(r);
        return 6;
    }
    SherpaOnnxAcceptWaveformOffline(s, 16000, samples, n);
    SherpaOnnxDecodeOfflineStream(r, s);
    const SherpaOnnxOfflineRecognizerResult *result = SherpaOnnxGetOfflineStreamResult(s);
    if (!result) {
        SherpaOnnxDestroyOfflineStream(s);
        SherpaOnnxDestroyOfflineRecognizer(r);
        return 7;
    }
    if (result->text) puts(result->text);
    SherpaOnnxDestroyOfflineRecognizerResult(result);
    SherpaOnnxDestroyOfflineStream(s);
    SherpaOnnxDestroyOfflineRecognizer(r);
    return 0;
}
