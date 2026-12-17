// Single utterance, 16 kHz mono signed PCM over stdin. No audio files.
#include <sherpa-onnx/c-api/c-api.h>
#include <stdio.h>

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    static float samples[16000 * 20];
    int n = 0;
    int16_t word;
    while (fread(&word, sizeof(word), 1, stdin)) {
        if (n >= 16000 * 20) return 3;
        samples[n++] = word / 32768.f;
    }
    if (!n || ferror(stdin)) return 4;
    SherpaOnnxOfflineRecognizerConfig cfg = {0};
    cfg.feat_config.sample_rate = 16000;
    cfg.feat_config.feature_dim = 80;
    cfg.model_config.tokens = argv[2];
    cfg.model_config.sense_voice.model = argv[1];
    cfg.model_config.sense_voice.language = "zh";
    cfg.model_config.num_threads = 2;
    cfg.model_config.provider = "cpu";
    cfg.decoding_method = "greedy_search";
    const SherpaOnnxOfflineRecognizer *r = SherpaOnnxCreateOfflineRecognizer(&cfg);
    if (!r) return 5;
    const SherpaOnnxOfflineStream *s = SherpaOnnxCreateOfflineStream(r);
    if (!s) return 6;
    SherpaOnnxAcceptWaveformOffline(s, 16000, samples, n);
    SherpaOnnxDecodeOfflineStream(r, s);
    const SherpaOnnxOfflineRecognizerResult *result = SherpaOnnxGetOfflineStreamResult(s);
    if (!result) return 7;
    if (result->text) puts(result->text);
    SherpaOnnxDestroyOfflineRecognizerResult(result);
    SherpaOnnxDestroyOfflineStream(s);
    SherpaOnnxDestroyOfflineRecognizer(r);
    return 0;
}
