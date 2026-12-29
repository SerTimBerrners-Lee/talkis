#include <napi/native_api.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>

// A single explicit, bounded recording per foreground request.
typedef struct {
    napi_async_work work;
    napi_deferred deferred;
    size_t samples;
    int32_t result;
    uint8_t text[4096];
    int16_t pcm[];
} Recognition;

extern int32_t talkis_watch_recognize(const int16_t *, size_t, uint8_t *, size_t);
static atomic_flag busy = ATOMIC_FLAG_INIT;

static void execute(napi_env env, void *data) {
    Recognition *job = data;
    job->result = talkis_watch_recognize(job->pcm, job->samples, job->text, sizeof(job->text));
}

static void complete(napi_env env, napi_status status, void *data) {
    Recognition *job = data;
    napi_value text;
    atomic_flag_clear(&busy);
    if (status == napi_ok && job->result >= 0 &&
        napi_create_string_utf8(env, (const char *)job->text, job->result, &text) == napi_ok) {
        napi_resolve_deferred(env, job->deferred, text);
    } else {
        napi_create_string_utf8(env, "TinyASR", NAPI_AUTO_LENGTH, &text);
        napi_reject_deferred(env, job->deferred, text);
    }
    napi_delete_async_work(env, job->work);
    free(job);
}

static napi_value transcribe(napi_env env, napi_callback_info info) {
    size_t argc = 1, length = 0;
    napi_value arg, promise, name;
    void *source;
    if (napi_get_cb_info(env, info, &argc, &arg, NULL, NULL) != napi_ok || argc != 1 ||
        napi_get_arraybuffer_info(env, arg, &source, &length) != napi_ok || !source ||
        !length || length % sizeof(int16_t) || length > 15 * 16000 * sizeof(int16_t)) {
        napi_throw_type_error(env, NULL, "Expected 1 to 240000 mono PCM16 samples");
        return NULL;
    }
    if (atomic_flag_test_and_set(&busy)) {
        napi_throw_error(env, NULL, "Busy");
        return NULL;
    }

    Recognition *job = calloc(1, sizeof(Recognition) + length);
    if (job) {
        job->samples = length / sizeof(int16_t);
        memcpy(job->pcm, source, length);
        if (napi_create_string_utf8(env, "TalkisWatchASR", NAPI_AUTO_LENGTH, &name) == napi_ok &&
            napi_create_promise(env, &job->deferred, &promise) == napi_ok &&
            napi_create_async_work(env, NULL, name, execute, complete, job, &job->work) == napi_ok &&
            napi_queue_async_work(env, job->work) == napi_ok) {
            return promise;
        }
        if (job->work) napi_delete_async_work(env, job->work);
        free(job);
    }
    atomic_flag_clear(&busy);
    napi_throw_error(env, NULL, "Cannot start TinyASR");
    return NULL;
}

static napi_value init(napi_env env, napi_value exports) {
    napi_property_descriptor method = { .utf8name = "transcribe", .method = transcribe };
    return napi_define_properties(env, exports, 1, &method) == napi_ok ? exports : NULL;
}

static napi_module module = {
    .nm_version = 1,
    .nm_register_func = init,
    .nm_modname = "watchasr"
};

__attribute__((constructor)) static void register_module(void) {
    napi_module_register(&module);
}
