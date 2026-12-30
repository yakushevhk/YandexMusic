// Native macOS AudioQueue output bridge for the Blood player.
// Same ym_audio_* contract as audio_linux.c; Blood owns UI/state/queue and WAV decoding.
// NOT compiled or tested on this Linux host (no macOS SDK); see docs/MACOS_ARM64.md.
#define _POSIX_C_SOURCE 200809L
#include <AudioToolbox/AudioToolbox.h>
#include <CoreFoundation/CoreFoundation.h>
#include <math.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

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
static float *g_samples = NULL;
static uint64_t g_frames = 0;
static uint64_t g_pos = 0;       // next frame to enqueue
static uint64_t g_played = 0;    // frames completed by AudioQueue callbacks
static uint32_t g_rate = 48000;
static uint32_t g_channels = 2;
static float g_volume = 0.75f;
static int g_paused = 0;
static int g_live = 0;
static int g_ended = 0;
static int g_error = 0;
static char g_error_msg[256] = "";
static AudioQueueRef g_queue = NULL;
static AudioQueueBufferRef g_buffers[3] = {NULL, NULL, NULL};
static int g_buffer_count = 0;
static uint32_t g_frames_per_buffer = 1024;
static uint64_t g_generation = 0;
static int g_worker_running = 0;
static pthread_t g_thread;

static void set_error_locked(const char *msg) {
    g_error = 1;
    snprintf(g_error_msg, sizeof(g_error_msg), "%s", msg ? msg : "audio error");
}

static void fill_buffer_locked(AudioQueueBufferRef buf, uint64_t generation) {
    if (generation != g_generation || !g_samples || g_pos >= g_frames) {
        AudioQueueBufferRef empty = buf;
        empty->mAudioDataByteSize = 0;
        return;
    }
    uint32_t ch = g_channels;
    uint64_t remaining = g_frames - g_pos;
    uint32_t n = g_frames_per_buffer;
    if (remaining < (uint64_t)n) n = (uint32_t)remaining;
    int16_t *out = (int16_t *)buf->mAudioData;
    float volume = g_volume;
    if (!(volume >= 0.0f)) volume = 0.0f;
    if (volume > 1.0f) volume = 1.0f;
    const float *src = g_samples + g_pos * ch;
    for (uint32_t i = 0; i < n; i++) {
        for (uint32_t c = 0; c < ch; c++) {
            float v = src[(uint64_t)i * ch + c] * volume;
            if (!isfinite(v)) v = 0.0f;
            if (v > 1.0f) v = 1.0f;
            if (v < -1.0f) v = -1.0f;
            out[(uint64_t)i * ch + c] = (int16_t)lrintf(v * 32767.0f);
        }
    }
    g_pos += n;
    buf->mAudioDataByteSize = (UInt32)(n * ch * sizeof(int16_t));
}

static void aq_callback(void *user_data, AudioQueueRef queue, AudioQueueBufferRef buf) {
    (void)user_data;
    uint64_t generation = 0;
    int finished = 0;
    pthread_mutex_lock(&g_mu);
    generation = g_generation;
    if (g_ended || g_pos >= g_frames) {
        finished = 1;
    } else {
        fill_buffer_locked(buf, generation);
        if (buf->mAudioDataByteSize > 0) {
            AudioQueueEnqueueBuffer(queue, buf, 0, NULL);
        }
        if (g_pos >= g_frames) {
            // Last enqueued data still plays; mark end once queue drains in worker below.
        }
    }
    pthread_mutex_unlock(&g_mu);
    if (finished) {
        pthread_mutex_lock(&g_mu);
        if (generation == g_generation && g_pos >= g_frames) {
            g_played = g_frames;
            g_ended = 1;
            g_live = 0;
        }
        pthread_mutex_unlock(&g_mu);
        AudioQueueStop(queue, false);
    }
}

static void *mac_audio_worker(void *arg) {
    (void)arg;
    pthread_mutex_lock(&g_mu);
    uint64_t generation = g_generation;
    uint32_t channels = g_channels;
    uint32_t rate = g_rate;
    pthread_mutex_unlock(&g_mu);

    AudioStreamBasicDescription fmt;
    memset(&fmt, 0, sizeof(fmt));
    fmt.mSampleRate = (Float64)rate;
    fmt.mFormatID = kAudioFormatLinearPCM;
    fmt.mFormatFlags = kLinearPCMFormatFlagIsSignedInteger | kLinearPCMFormatFlagIsPacked;
    fmt.mBytesPerPacket = channels * (uint32_t)sizeof(int16_t);
    fmt.mFramesPerPacket = 1;
    fmt.mBytesPerFrame = channels * (uint32_t)sizeof(int16_t);
    fmt.mChannelsPerFrame = channels;
    fmt.mBitsPerChannel = 16;

    AudioQueueRef queue = NULL;
    OSStatus rc = AudioQueueNewOutput(&fmt, aq_callback, NULL, NULL, NULL, 0, &queue);
    if (rc != noErr) {
        pthread_mutex_lock(&g_mu);
        set_error_locked("AudioQueueNewOutput failed");
        g_ended = 1;
        g_worker_running = 0;
        pthread_mutex_unlock(&g_mu);
        return NULL;
    }
    uint32_t bytes = g_frames_per_buffer * fmt.mBytesPerFrame;
    AudioQueueBufferRef bufs[3] = {NULL, NULL, NULL};
    for (int i = 0; i < 3; i++) {
        rc = AudioQueueAllocateBuffer(queue, bytes, &bufs[i]);
        if (rc != noErr) {
            pthread_mutex_lock(&g_mu);
            set_error_locked("AudioQueueAllocateBuffer failed");
            g_ended = 1;
            g_worker_running = 0;
            pthread_mutex_unlock(&g_mu);
            AudioQueueDispose(queue, true);
            return NULL;
        }
    }
    pthread_mutex_lock(&g_mu);
    if (generation != g_generation || g_ended) {
        pthread_mutex_unlock(&g_mu);
        AudioQueueDispose(queue, true);
        g_worker_running = 0;
        return NULL;
    }
    g_queue = queue;
    for (int i = 0; i < 3; i++) g_buffers[i] = bufs[i];
    g_buffer_count = 3;
    pthread_mutex_unlock(&g_mu);

    for (int i = 0; i < 3; i++) {
        pthread_mutex_lock(&g_mu);
        if (generation == g_generation && g_pos < g_frames && !g_ended) {
            fill_buffer_locked(bufs[i], generation);
            pthread_mutex_unlock(&g_mu);
            if (bufs[i]->mAudioDataByteSize > 0) {
                AudioQueueEnqueueBuffer(queue, bufs[i], 0, NULL);
            }
        } else {
            pthread_mutex_unlock(&g_mu);
        }
    }
    rc = AudioQueueStart(queue, NULL);
    if (rc != noErr) {
        pthread_mutex_lock(&g_mu);
        set_error_locked("AudioQueueStart failed");
        g_ended = 1;
        g_live = 0;
        g_worker_running = 0;
        pthread_mutex_unlock(&g_mu);
        AudioQueueDispose(queue, true);
        return NULL;
    }

    // Supervisor loop: detect drained end, apply pause, and wait for stop.
    for (;;) {
        pthread_mutex_lock(&g_mu);
        int ended = g_ended;
        int stop = generation != g_generation;
        int paused = g_paused;
        uint64_t pos = g_pos;
        uint64_t total = g_frames;
        pthread_mutex_unlock(&g_mu);
        if (stop) break;
        if (paused) {
            AudioQueuePause(queue);
        } else {
            AudioQueueStart(queue, NULL);
        }
        if (pos >= total && !ended) {
            AudioQueueStop(queue, false);
            pthread_mutex_lock(&g_mu);
            if (generation == g_generation) {
                g_played = total;
                g_ended = 1;
                g_live = 0;
            }
            pthread_mutex_unlock(&g_mu);
            break;
        }
        struct timespec ts = {0, 10 * 1000 * 1000};
        nanosleep(&ts, NULL);
    }
    AudioQueueStop(queue, true);
    AudioQueueDispose(queue, true);
    pthread_mutex_lock(&g_mu);
    if (g_queue == queue) {
        g_queue = NULL;
        g_buffer_count = 0;
    }
    g_worker_running = 0;
    pthread_mutex_unlock(&g_mu);
    return NULL;
}

static void stop_locked_join(void) {
    pthread_mutex_lock(&g_mu);
    g_generation += 1;
    g_paused = 0;
    AudioQueueRef q = g_queue;
    int running = g_worker_running;
    pthread_mutex_unlock(&g_mu);
    if (q) {
        AudioQueueStop(q, true);
    }
    if (running) {
        pthread_join(g_thread, NULL);
    }
    pthread_mutex_lock(&g_mu);
    g_live = 0;
    pthread_mutex_unlock(&g_mu);
}

int32_t ym_audio_start(const float *samples, uint64_t samples_len, uint64_t frames, uint32_t rate, uint32_t channels,
                       uint64_t start_frame, float volume) {
    if (channels != 1u && channels != 2u) return -1;
    if (rate < 8000u || rate > 192000u) return -2;
    if (frames > 0u && (samples == NULL || samples_len < frames * channels)) return -3;
    stop_locked_join();
    pthread_mutex_lock(&g_mu);
    free(g_samples);
    g_samples = NULL;
    g_frames = frames;
    g_rate = rate;
    g_channels = channels;
    g_volume = volume;
    g_paused = 0;
    g_error = 0;
    g_error_msg[0] = '\0';
    g_pos = start_frame > frames ? frames : start_frame;
    g_played = g_pos;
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
    g_generation += 1;
    if (pthread_create(&g_thread, NULL, mac_audio_worker, NULL) != 0) {
        set_error_locked("could not start macOS audio thread");
        g_ended = 1;
        g_live = 0;
        pthread_mutex_unlock(&g_mu);
        return -5;
    }
    g_worker_running = 1;
    g_live = 1;
    pthread_mutex_unlock(&g_mu);
    return 0;
}

int32_t ym_audio_queue_next(const float *samples, uint64_t samples_len, uint64_t frames, uint32_t rate, uint32_t channels) {
    (void)samples; (void)samples_len; (void)frames; (void)rate; (void)channels;
    return -100;
}

void ym_audio_clear_next(void) {}

void ym_audio_stop(void) { stop_locked_join(); }

void ym_audio_close(void) {
    stop_locked_join();
    pthread_mutex_lock(&g_mu);
    free(g_samples);
    g_samples = NULL;
    g_frames = 0;
    g_pos = 0;
    g_played = 0;
    g_ended = 1;
    g_error = 0;
    g_error_msg[0] = '\0';
    pthread_mutex_unlock(&g_mu);
}

void ym_audio_pause(uint8_t paused) {
    pthread_mutex_lock(&g_mu);
    if (g_live) {
        g_paused = paused ? 1 : 0;
        AudioQueueRef q = g_queue;
        if (q) {
            if (g_paused) AudioQueuePause(q);
            else AudioQueueStart(q, NULL);
        }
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
    g_played = frame;
    g_ended = 0;
    AudioQueueRef q = g_queue;
    if (q) {
        AudioQueueReset(q);
        g_generation += 1;
        for (int i = 0; i < g_buffer_count; i++) {
            if (g_buffers[i]) {
                fill_buffer_locked(g_buffers[i], g_generation);
                if (g_buffers[i]->mAudioDataByteSize > 0) {
                    AudioQueueEnqueueBuffer(q, g_buffers[i], 0, NULL);
                }
            }
        }
        if (!g_paused) AudioQueueStart(q, NULL);
    }
    int live = g_live;
    pthread_mutex_unlock(&g_mu);
    return live ? 0 : -2;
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
    out->position_frames = g_played > g_pos ? g_played : g_pos;
    if (out->position_frames > g_frames) out->position_frames = g_frames;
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
