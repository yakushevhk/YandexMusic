// Minimal Linux native audio sink for the Blood prototype.
// ALSA writes decoded synthetic PCM to the default output (PulseAudio/pipewire/ALSA).
// This file only owns the device thread; all player state/queue/UI live in Blood.
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <alsa/asoundlib.h>
#include <math.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    uint64_t position_frames;
    uint64_t total_frames;
    uint32_t rate;
    uint32_t channels;
    uint8_t playing;
    uint8_t paused;
    uint8_t ended;
    uint8_t error;
    uint64_t generation;
} AudioStatus;

static pthread_mutex_t g_mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t g_cv = PTHREAD_COND_INITIALIZER;
static float *g_samples = NULL;
static float *g_next_samples = NULL;
static uint64_t g_frames = 0;
static uint64_t g_next_frames = 0;
static uint64_t g_pos = 0;
static uint32_t g_rate = 48000;
static uint32_t g_channels = 2;
static uint32_t g_next_rate = 0;
static uint32_t g_next_channels = 0;
static uint64_t g_generation = 0;
static float g_volume = 0.75f;
static int g_stop = 0;
static int g_paused = 0;
static int g_live = 0;
static int g_ended = 0;
static int g_error = 0;
static char g_error_msg[256] = "";
static pthread_t g_thread;
static int g_joinable = 0;

static void set_error_locked(const char *msg) {
    g_error = 1;
    snprintf(g_error_msg, sizeof(g_error_msg), "%s", msg ? msg : "audio error");
}

static void *audio_worker(void *arg) {
    (void)arg;
    snd_pcm_t *pcm = NULL;
    int rc = snd_pcm_open(&pcm, "default", SND_PCM_STREAM_PLAYBACK, 0);
    if (rc < 0) {
        char msg[256];
        snprintf(msg, sizeof(msg), "ALSA open(default): %s", snd_strerror(rc));
        pthread_mutex_lock(&g_mu);
        set_error_locked(msg);
        g_ended = 1;
        g_live = 0;
        pthread_mutex_unlock(&g_mu);
        return NULL;
    }
    pthread_mutex_lock(&g_mu);
    uint32_t channels = g_channels;
    uint32_t rate = g_rate;
    pthread_mutex_unlock(&g_mu);
    rc = snd_pcm_set_params(pcm, SND_PCM_FORMAT_S16_LE, SND_PCM_ACCESS_RW_INTERLEAVED,
                            channels, rate, 1, 80000);
    if (rc < 0) {
        char msg[256];
        snprintf(msg, sizeof(msg), "ALSA set_params: %s", snd_strerror(rc));
        snd_pcm_close(pcm);
        pthread_mutex_lock(&g_mu);
        set_error_locked(msg);
        g_ended = 1;
        g_live = 0;
        pthread_mutex_unlock(&g_mu);
        return NULL;
    }

    const uint64_t chunk_frames = 512;
    int16_t out[512 * 2];
    for (;;) {
        pthread_mutex_lock(&g_mu);
        while (g_paused && !g_stop) {
            pthread_cond_wait(&g_cv, &g_mu);
        }
        if (g_stop) {
            pthread_mutex_unlock(&g_mu);
            break;
        }
        if (g_pos >= g_frames) {
            if (g_next_samples != NULL && g_next_frames > 0 && g_next_rate == g_rate && g_next_channels == g_channels) {
                free(g_samples);
                g_samples = g_next_samples;
                g_frames = g_next_frames;
                g_next_samples = NULL;
                g_next_frames = 0;
                g_next_rate = 0;
                g_next_channels = 0;
                g_pos = 0;
                g_generation++;
                pthread_mutex_unlock(&g_mu);
                continue;
            }
            pthread_mutex_unlock(&g_mu);
            snd_pcm_drain(pcm);
            pthread_mutex_lock(&g_mu);
            if (!g_stop) {
                g_ended = 1;
                g_live = 0;
            }
            pthread_mutex_unlock(&g_mu);
            break;
        }
        uint64_t start = g_pos;
        uint64_t n = g_frames - start;
        if (n > chunk_frames) n = chunk_frames;
        float volume = g_volume;
        if (!(volume >= 0.0f)) volume = 0.0f;
        if (volume > 1.0f) volume = 1.0f;
        uint32_t ch = g_channels;
        const float *src = g_samples + start * ch;
        for (uint64_t i = 0; i < n; i++) {
            for (uint32_t c = 0; c < ch; c++) {
                float v = src[i * ch + c] * volume;
                if (!isfinite(v)) v = 0.0f;
                if (v > 1.0f) v = 1.0f;
                if (v < -1.0f) v = -1.0f;
                out[i * ch + c] = (int16_t)lrintf(v * 32767.0f);
            }
        }
        pthread_mutex_unlock(&g_mu);

        snd_pcm_sframes_t written = 0;
        while (written < (snd_pcm_sframes_t)n) {
            snd_pcm_sframes_t w = snd_pcm_writei(pcm, out + written * ch, (snd_pcm_uframes_t)(n - (uint64_t)written));
            if (w == -EAGAIN) {
                snd_pcm_wait(pcm, 20);
                continue;
            }
            if (w < 0) {
                int r = snd_pcm_recover(pcm, (int)w, 1);
                if (r < 0) {
                    char msg[256];
                    snprintf(msg, sizeof(msg), "ALSA write: %s", snd_strerror((int)w));
                    snd_pcm_close(pcm);
                    pthread_mutex_lock(&g_mu);
                    set_error_locked(msg);
                    g_ended = 1;
                    g_live = 0;
                    pthread_mutex_unlock(&g_mu);
                    return NULL;
                }
                continue;
            }
            if (w == 0) {
                snd_pcm_wait(pcm, 20);
                continue;
            }
            written += w;
        }

        pthread_mutex_lock(&g_mu);
        // A seek may have moved g_pos while this chunk was written; only advance if unchanged.
        if (g_pos == start) g_pos = start + n;
        pthread_mutex_unlock(&g_mu);
    }
    snd_pcm_close(pcm);
    return NULL;
}

static void stop_locked_detach(void) {
    pthread_mutex_lock(&g_mu);
    g_stop = 1;
    g_paused = 0;
    pthread_cond_broadcast(&g_cv);
    int joinable = g_joinable;
    pthread_t th = g_thread;
    if (joinable) g_joinable = 0;
    pthread_mutex_unlock(&g_mu);
    if (joinable) pthread_join(th, NULL);
    pthread_mutex_lock(&g_mu);
    free(g_next_samples);
    g_next_samples = NULL;
    g_next_frames = 0;
    g_next_rate = 0;
    g_next_channels = 0;
    g_live = 0;
    g_stop = 0;
    pthread_mutex_unlock(&g_mu);
}

int32_t ym_audio_start(const float *samples, uint64_t samples_len, uint64_t frames, uint32_t rate, uint32_t channels,
                       uint64_t start_frame, float volume) {
    if (channels != 1u && channels != 2u) return -1;
    if (rate < 8000u || rate > 192000u) return -2;
    if (frames > 0u && (samples == NULL || samples_len < frames * channels)) return -3;
    stop_locked_detach();
    pthread_mutex_lock(&g_mu);
    free(g_samples);
    g_samples = NULL;
    g_frames = frames;
    g_rate = rate;
    g_channels = channels;
    g_volume = volume;
    g_paused = 0;
    g_stop = 0;
    g_error = 0;
    g_error_msg[0] = '\0';
    g_pos = start_frame > frames ? frames : start_frame;
    g_generation++;
    g_ended = g_pos >= frames;
    if (g_frames > 0u && samples != NULL) {
        size_t bytes = (size_t)frames * (size_t)channels * sizeof(float);
        g_samples = (float *)malloc(bytes);
        if (!g_samples) {
            set_error_locked("out of memory for decoded audio");
            g_ended = 1;
            g_live = 0;
            g_frames = 0;
            pthread_mutex_unlock(&g_mu);
            return -4;
        }
        memcpy(g_samples, samples, bytes);
    }
    if (g_ended) {
        g_live = 0;
        pthread_mutex_unlock(&g_mu);
        return 0;
    }
    if (pthread_create(&g_thread, NULL, audio_worker, NULL) != 0) {
        set_error_locked("could not start audio thread");
        g_ended = 1;
        g_live = 0;
        pthread_mutex_unlock(&g_mu);
        return -5;
    }
    g_joinable = 1;
    g_live = 1;
    pthread_mutex_unlock(&g_mu);
    return 0;
}

void ym_audio_stop(void) { stop_locked_detach(); }

int32_t ym_audio_queue_next(const float *samples, uint64_t samples_len, uint64_t frames, uint32_t rate, uint32_t channels) {
    if (channels != 1u && channels != 2u) return -1;
    if (rate < 8000u || rate > 192000u) return -2;
    if (frames == 0u || samples == NULL || samples_len < frames * channels) return -3;
    size_t bytes = (size_t)frames * (size_t)channels * sizeof(float);
    float *copy = (float *)malloc(bytes);
    if (!copy) return -4;
    memcpy(copy, samples, bytes);
    pthread_mutex_lock(&g_mu);
    if (!g_live || g_ended || rate != g_rate || channels != g_channels) {
        pthread_mutex_unlock(&g_mu);
        free(copy);
        return -6;
    }
    free(g_next_samples);
    g_next_samples = copy;
    g_next_frames = frames;
    g_next_rate = rate;
    g_next_channels = channels;
    pthread_mutex_unlock(&g_mu);
    return 0;
}

void ym_audio_clear_next(void) {
    pthread_mutex_lock(&g_mu);
    free(g_next_samples);
    g_next_samples = NULL;
    g_next_frames = 0;
    g_next_rate = 0;
    g_next_channels = 0;
    pthread_mutex_unlock(&g_mu);
}

void ym_audio_close(void) {
    stop_locked_detach();
    pthread_mutex_lock(&g_mu);
    free(g_samples);
    free(g_next_samples);
    g_samples = NULL;
    g_next_samples = NULL;
    g_next_frames = 0;
    g_frames = 0;
    g_pos = 0;
    g_ended = 1;
    g_error = 0;
    g_error_msg[0] = '\0';
    pthread_mutex_unlock(&g_mu);
}

void ym_audio_pause(uint8_t paused) {
    pthread_mutex_lock(&g_mu);
    if (g_live) {
        g_paused = paused ? 1 : 0;
        pthread_cond_broadcast(&g_cv);
    }
    pthread_mutex_unlock(&g_mu);
}

int32_t ym_audio_seek(uint64_t frame) {
    pthread_mutex_lock(&g_mu);
    if (g_frames == 0u) {
        pthread_mutex_unlock(&g_mu);
        return -1;
    }
    if (frame > g_frames) frame = g_frames;
    g_pos = frame;
    g_ended = 0;
    pthread_cond_broadcast(&g_cv);
    pthread_mutex_unlock(&g_mu);
    return g_live ? 0 : -2;
}

void ym_audio_volume(float volume) {
    if (!(volume >= 0.0f)) volume = 0.0f;
    if (volume > 1.0f) volume = 1.0f;
    pthread_mutex_lock(&g_mu);
    g_volume = volume;
    pthread_mutex_unlock(&g_mu);
}

void ym_audio_status(AudioStatus *out) {
    if (!out) return;
    pthread_mutex_lock(&g_mu);
    out->position_frames = g_pos;
    out->total_frames = g_frames;
    out->rate = g_rate;
    out->channels = g_channels;
    out->playing = (g_live && !g_paused && !g_ended) ? 1u : 0u;
    out->paused = g_paused ? 1u : 0u;
    out->ended = g_ended ? 1u : 0u;
    out->error = g_error ? 1u : 0u;
    out->generation = g_generation;
    pthread_mutex_unlock(&g_mu);
}

uint64_t ym_audio_last_error(uint8_t *out, uint64_t room) {
    if (!out || room == 0u) return 0u;
    pthread_mutex_lock(&g_mu);
    size_t n = strlen(g_error_msg);
    if ((uint64_t)n > room) n = (size_t)room;
    memcpy(out, g_error_msg, n);
    pthread_mutex_unlock(&g_mu);
    return (uint64_t)n;
}
