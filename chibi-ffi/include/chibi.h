// chibi-tts + chibi-yomi: Japanese text -> speech. The C ABI of the chibi-ffi crate.
//
// Call the functions of one engine from one thread at a time (a serial queue): the engine is not safe to share
// between threads at once. Strings are UTF-8.
#ifndef CHIBI_H
#define CHIBI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ChibiEngine ChibiEngine;

// Loads chibi-tts and chibi-yomi (GGUF files) and optionally chibi-yomi's English dictionary (words.tsv; may be
// NULL). Returns NULL on failure, with a message in *error (when error is not NULL) to free with chibi_string_free.
ChibiEngine *chibi_engine_new(const char *tts_path, const char *yomi_path, const char *words_path, char **error);

// Frees the engine. The models' bytes stay in memory until the process ends, so load one engine for the app.
void chibi_engine_free(ChibiEngine *engine);

// Samples a second of the audio chibi_engine_speak gives (24000).
uint32_t chibi_engine_sample_rate(const ChibiEngine *engine);

// The voices, by the index chibi_engine_speak takes. A name is freed with chibi_string_free; NULL past the last.
uint32_t chibi_engine_voice_count(const ChibiEngine *engine);
char *chibi_engine_voice_name(const ChibiEngine *engine, uint32_t index);

// Speaks text: on success returns 0, with mono float samples in *audio and their count in *length, to free with
// chibi_audio_free. On failure returns -1, with a message in *error to free with chibi_string_free.
// speed 1.0 is the model's own pace.
int32_t chibi_engine_speak(const ChibiEngine *engine, const char *text, uint32_t voice, float speed,
                           float **audio, size_t *length, char **error);

void chibi_audio_free(float *audio, size_t length);
void chibi_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif
