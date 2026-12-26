#include <napi/native_api.h>
#include <multimedia/image_framework/image/pixelmap_native.h>
#include <stdlib.h>
#include <string.h>
#include "luma.h"

#include <ohaudio/native_audiorenderer.h>
#include <ohaudio/native_audiostreambuilder.h>

// Ownership stays on the ArkUI thread. The renderer callback carries only
// the view ID and never dereferences the linked list or the pixel buffer.
typedef struct Audio {
    uint32_t view;
    OH_AudioRenderer *stream;
    struct Audio *next;
} Audio;
static _Thread_local Audio *outputs;

static OH_AudioData_Callback_Result write_audio(OH_AudioRenderer *stream, void *user,
                                                void *pcm, int32_t bytes) {
    if (!pcm || bytes <= 0 || bytes % 2) return AUDIO_DATA_CALLBACK_RESULT_INVALID;
    luma_audio_read((uint32_t)(uintptr_t)user, pcm, bytes / 2);
    return AUDIO_DATA_CALLBACK_RESULT_VALID;
}

static void sync_audio(uint32_t view, int playing) {
    Audio **slot = &outputs;
    while (*slot && (*slot)->view != view) slot = &(*slot)->next;
    if (*slot) {
        if (!playing) {
            Audio *out = *slot;
            *slot = out->next;
            OH_AudioRenderer_Stop(out->stream);
            OH_AudioRenderer_Release(out->stream);
            free(out);
        }
        return;
    }
    if (!playing) return;
    OH_AudioStreamBuilder *b = NULL;
    Audio *out = calloc(1, sizeof(*out));
    if (out && !OH_AudioStreamBuilder_Create(&b, AUDIOSTREAM_TYPE_RENDERER)
        && !OH_AudioStreamBuilder_SetSamplingRate(b, 32000)
        && !OH_AudioStreamBuilder_SetChannelCount(b, 1)
        && !OH_AudioStreamBuilder_SetSampleFormat(b, AUDIOSTREAM_SAMPLE_S16LE)
        && !OH_AudioStreamBuilder_SetRendererWriteDataCallback(b, write_audio, (void *)(uintptr_t)view)
        && !OH_AudioStreamBuilder_GenerateRenderer(b, &out->stream)
        && !OH_AudioRenderer_Start(out->stream)) {
        out->view = view;
        *slot = out;
    } else {
        if (out && out->stream) OH_AudioRenderer_Release(out->stream);
        free(out);
        luma_audio_failed(view);
    }
    if (b) OH_AudioStreamBuilder_Destroy(b);
}

static int arguments(napi_env env, napi_callback_info info, size_t count, size_t ids,
                     uint32_t *integers, double *values) {
    napi_value argv[5];
    size_t n = count;
    if (napi_get_cb_info(env, info, &n, argv, NULL, NULL) != napi_ok || n != count) return 0;
    for (size_t i = 0; i < ids; i++) {
        if (napi_get_value_uint32(env, argv[i], &integers[i]) != napi_ok) return 0;
    }
    for (size_t i = ids; i < n; i++) {
        if (napi_get_value_double(env, argv[i], &values[i-ids]) != napi_ok) return 0;
    }
    return 1;
}

static napi_value number(napi_env env, int32_t n) {
    napi_value result;
    return napi_create_int32(env, n, &result) == napi_ok ? result : NULL;
}

static napi_value create(napi_env env, napi_callback_info info) {
    return number(env, luma_create());
}

static napi_value destroy(napi_env env, napi_callback_info info) {
    uint32_t view;
    if (arguments(env, info, 1, 1, &view, NULL)) {
        sync_audio(view, 0);
        luma_destroy(view);
    }
    return NULL;
}

static napi_value suspend_view(napi_env env, napi_callback_info info) {
    uint32_t view;
    if (arguments(env, info, 1, 1, &view, NULL)) {
        sync_audio(view, 0);
        luma_suspend(view);
    }
    return NULL;
}

static napi_value safe_insets(napi_env env, napi_callback_info info) {
    uint32_t args[5];
    if (arguments(env, info, 5, 5, args, NULL)) {
        luma_set_safe_insets(args[0], args[1], args[2], args[3], args[4]);
    }
    return NULL;
}

static napi_value delay(napi_env env, napi_callback_info info) {
    uint32_t view;
    return number(env, arguments(env, info, 1, 1, &view, NULL) ? luma_delay(view) : -1);
}

static napi_value create_desktop(napi_env env, napi_callback_info info) {
    size_t count = 1, len = 0;
    napi_value arg;
    char root[4096];
    if (napi_get_cb_info(env, info, &count, &arg, NULL, NULL) != napi_ok || count != 1 ||
        napi_get_value_string_utf8(env, arg, root, sizeof(root), &len) != napi_ok ||
        len >= sizeof(root) - 1) return number(env, 0);
    return number(env, luma_create_desktop(root));
}

static napi_value create_moments(napi_env env, napi_callback_info info) {
    return number(env, luma_create_moments());
}

static napi_value create_video(napi_env env, napi_callback_info info) {
    return number(env, luma_create_video());
}

static napi_value video_fullscreen(napi_env env, napi_callback_info info) {
    uint32_t view;
    return number(env, arguments(env, info, 1, 1, &view, NULL) ? luma_video_fullscreen(view) : 0);
}

static napi_value video_volume(napi_env env, napi_callback_info info) {
    uint32_t view;
    napi_value value;
    double n = arguments(env, info, 1, 1, &view, NULL) ? luma_video_volume(view) : 1;
    return napi_create_double(env, n, &value) == napi_ok ? value : NULL;
}

static napi_value video_left(napi_env env, napi_callback_info info) {
    uint32_t view;
    napi_value value;
    double n = arguments(env, info, 1, 1, &view, NULL) ? luma_video_left(view) : 0;
    return napi_create_double(env, n, &value) == napi_ok ? value : NULL;
}

static napi_value video_top(napi_env env, napi_callback_info info) {
    uint32_t view;
    napi_value value;
    double top = arguments(env, info, 1, 1, &view, NULL) ? luma_video_top(view) : 0;
    return napi_create_double(env, top, &value) == napi_ok ? value : NULL;
}

static napi_value video_bottom(napi_env env, napi_callback_info info) {
    uint32_t view;
    napi_value value;
    double n = arguments(env, info, 1, 1, &view, NULL) ? luma_video_bottom(view) : 0;
    return napi_create_double(env, n, &value) == napi_ok ? value : NULL;
}

static napi_value video_status(napi_env env, napi_callback_info info) {
    uint32_t args[2];
    double time[2];
    if (arguments(env, info, 4, 2, args, time)) luma_video_status(args[0],time[0],time[1],args[1]);
    return NULL;
}

static napi_value video_command(napi_env env, napi_callback_info info) {
    uint32_t view;
    return number(env, arguments(env, info, 1, 1, &view, NULL) ? luma_video_command(view) : -3);
}

static napi_value close_video(napi_env env, napi_callback_info info) {
    uint32_t view;
    return number(env, arguments(env, info, 1, 1, &view, NULL) ? luma_close_video(view) : 0);
}

static napi_value take_copy(napi_env env, napi_callback_info info) {
    uint8_t data[4096];
    uint32_t view;
    napi_value value;
    size_t len = arguments(env, info, 1, 1, &view, NULL) ? luma_take_copy(view, data, sizeof(data)) : 0;
    return napi_create_string_utf8(env, (const char *)data, len, &value) == napi_ok ? value : NULL;
}

static napi_value take_video(napi_env env, napi_callback_info info) {
    char url[4096] = {0};
    uint32_t view;
    napi_value value;
    if (arguments(env, info, 1, 1, &view, NULL)) luma_take_video(view, url, sizeof(url));
    return napi_create_string_utf8(env, url, NAPI_AUTO_LENGTH, &value) == napi_ok ? value : NULL;
}

static napi_value commit_text(napi_env env, napi_callback_info info) {
    napi_value args[2];
    size_t n = 2, len;
    uint32_t id;
    if (napi_get_cb_info(env, info, &n, args, NULL, NULL) != napi_ok || n != 2 ||
        napi_get_value_uint32(env, args[0], &id) != napi_ok ||
        napi_get_value_string_utf8(env, args[1], NULL, 0, &len) != napi_ok || len > 1048576)
        return number(env, 0);
    char *text = malloc(len + 1);
    if (!text) return number(env, 0);
    if (napi_get_value_string_utf8(env, args[1], text, len + 1, &len) == napi_ok)
        luma_desktop_commit(id, (const uint8_t *)text, len);
    free(text);
    return number(env, 1);
}

static napi_value take_desktop_intent(napi_env env, napi_callback_info info) {
    char url[4096] = {0};
    uint32_t view;
    napi_value value;
    if (arguments(env, info, 1, 1, &view, NULL)) luma_take_desktop_intent(view, url, sizeof(url));
    return napi_create_string_utf8(env, url, NAPI_AUTO_LENGTH, &value) == napi_ok ? value : NULL;
}

static napi_value take_image_request(napi_env env, napi_callback_info info) {
    uint32_t view;
    return number(env, arguments(env, info, 1, 1, &view, NULL) ? luma_take_image_request(view) : 0);
}

static napi_value load_image(napi_env env, napi_callback_info info) {
    size_t count = 4, len;
    napi_value args[4];
    uint32_t id, width, height;
    void *src;
    if (napi_get_cb_info(env, info, &count, args, NULL, NULL) != napi_ok || count != 4 ||
        napi_get_value_uint32(env, args[0], &id) != napi_ok ||
        napi_get_value_uint32(env, args[1], &width) != napi_ok ||
        napi_get_value_uint32(env, args[2], &height) != napi_ok ||
        napi_get_arraybuffer_info(env, args[3], &src, &len) != napi_ok ||
        !src || len != (size_t)width * height * 4) return NULL;
    uint8_t *dst = luma_image_buffer(id, width, height);
    if (dst) memcpy(dst, src, len);
    return NULL;
}

static napi_value touch(napi_env env, napi_callback_info info) {
    uint32_t ids[3];
    double xy[2];
    if (!arguments(env, info, 5, 3, ids, xy)) return number(env, 0);
    return number(env, luma_touch(ids[0], ids[1], ids[2], xy[0], xy[1]));
}

typedef struct {
    uint32_t view, width, height;
    double density;
    OH_PixelmapNative *target;
    napi_ref keep_alive;
    napi_async_work work;
    napi_deferred done;
    int32_t result;
} Frame;

static int32_t write_pixels(void *target, const uint8_t *src, size_t len) {
    // Write directly into the inactive, editable PixelMap. No JS frame buffer.
    if (OH_PixelmapNative_WritePixels(target, (uint8_t *)src, len) != IMAGE_SUCCESS) return -1;
    return src[0] < 128;
}

static void draw_frame(napi_env env, void *data) {
    Frame *f = data;
    f->result = luma_render_into(f->view, f->width, f->height, f->density, f->target, write_pixels);
}

static void release_frame(napi_env env, Frame *f) {
    if (f->target) OH_PixelmapNative_Release(f->target);
    if (f->keep_alive) napi_delete_reference(env, f->keep_alive);
    if (f->work) napi_delete_async_work(env, f->work);
    free(f);
}

static void present_frame(napi_env env, napi_status status, void *data) {
    Frame *f = data;
    int32_t result = status == napi_ok ? f->result : -1;
    if (result >= 0) sync_audio(f->view, luma_playing(f->view));
    napi_deferred done = f->done;
    release_frame(env, f);
    napi_resolve_deferred(env, done, number(env, result));
}

static napi_value render(napi_env env, napi_callback_info info) {
    napi_value args[5], promise, name;
    size_t count = 5;
    Frame *f = calloc(1, sizeof(*f));
    if (!f || napi_get_cb_info(env, info, &count, args, NULL, NULL) != napi_ok || count != 5 ||
        napi_get_value_uint32(env, args[0], &f->view) != napi_ok ||
        napi_get_value_uint32(env, args[1], &f->width) != napi_ok ||
        napi_get_value_uint32(env, args[2], &f->height) != napi_ok ||
        napi_get_value_double(env, args[3], &f->density) != napi_ok ||
        napi_create_reference(env, args[4], 1, &f->keep_alive) != napi_ok ||
        OH_PixelmapNative_ConvertPixelmapNativeFromNapi(env, args[4], &f->target) != IMAGE_SUCCESS ||
        napi_create_string_utf8(env, "LumaFrame", NAPI_AUTO_LENGTH, &name) != napi_ok ||
        napi_create_async_work(env, NULL, name, draw_frame, present_frame, f, &f->work) != napi_ok ||
        napi_create_promise(env, &f->done, &promise) != napi_ok) {
        if (f) release_frame(env, f);
        napi_throw_error(env, NULL, "Unable to prepare Luma frame");
        return NULL;
    }
    if (napi_queue_async_work(env, f->work) != napi_ok) {
        present_frame(env, napi_generic_failure, f);
    }
    return promise;
}

static napi_value init(napi_env env, napi_value exports) {
    const napi_property_descriptor props[] = {
        {"create", 0, create, 0, 0, 0, napi_default, 0},
        {"destroy", 0, destroy, 0, 0, 0, napi_default, 0},
        {"suspend", 0, suspend_view, 0, 0, 0, napi_default, 0},
        {"safeInsets", 0, safe_insets, 0, 0, 0, napi_default, 0},
        {"createMoments", 0, create_moments, 0, 0, 0, napi_default, 0},
        {"createDesktop", 0, create_desktop, 0, 0, 0, napi_default, 0},
        {"createVideo", 0, create_video, 0, 0, 0, napi_default, 0},
        {"videoFullscreen", 0, video_fullscreen, 0, 0, 0, napi_default, 0},
        {"videoVolume", 0, video_volume, 0, 0, 0, napi_default, 0},
        {"videoLeft", 0, video_left, 0, 0, 0, napi_default, 0},
        {"videoTop", 0, video_top, 0, 0, 0, napi_default, 0},
        {"videoStatus", 0, video_status, 0, 0, 0, napi_default, 0},
        {"videoBottom", 0, video_bottom, 0, 0, 0, napi_default, 0},
        {"videoCommand", 0, video_command, 0, 0, 0, napi_default, 0},
        {"closeVideo", 0, close_video, 0, 0, 0, napi_default, 0},
        {"takeVideo", 0, take_video, 0, 0, 0, napi_default, 0},
        {"takeDesktopIntent", 0, take_desktop_intent, 0, 0, 0, napi_default, 0},
        {"commitText", 0, commit_text, 0, 0, 0, napi_default, 0},
        {"takeCopy", 0, take_copy, 0, 0, 0, napi_default, 0},
        {"takeImageRequest", 0, take_image_request, 0, 0, 0, napi_default, 0},
        {"loadImage", 0, load_image, 0, 0, 0, napi_default, 0},
        {"touch", 0, touch, 0, 0, 0, napi_default, 0},
        {"render", 0, render, 0, 0, 0, napi_default, 0},
        {"delay", 0, delay, 0, 0, 0, napi_default, 0},
    };
    return napi_define_properties(env, exports, sizeof(props)/sizeof(props[0]), props) == napi_ok ? exports : NULL;
}
NAPI_MODULE(luma, init)

// Asset Store operations run synchronously on the Rust account worker.
#include <asset/asset_api.h>
static uint8_t session_alias[] = "dev.luma.demo.bilibili";

static Asset_Attr session_key(void) {
    return (Asset_Attr){ .tag = ASSET_TAG_ALIAS,
        .value.blob = { sizeof(session_alias) - 1, session_alias } };
}

int32_t luma_session_read(uint8_t *out, size_t capacity) {
    Asset_Attr query[] = {
        session_key(),
        { .tag = ASSET_TAG_RETURN_TYPE, .value.u32 = ASSET_RETURN_ALL }
    };
    Asset_ResultSet set = {0};
    int32_t status = OH_Asset_Query(query, 2, &set);
    if (status == ASSET_NOT_FOUND) return 0;
    if (status != ASSET_SUCCESS) return -1;
    int32_t size = -1;
    Asset_Attr *secret = set.count == 1 ? OH_Asset_ParseAttr(set.results, ASSET_TAG_SECRET) : NULL;
    if (secret && secret->value.blob.size <= capacity) {
        size = (int32_t)secret->value.blob.size;
        memcpy(out, secret->value.blob.data, size);
    }
    OH_Asset_FreeResultSet(&set);
    return size;
}

int32_t luma_session_write(const uint8_t *data, size_t len) {
    Asset_Attr alias = session_key();
    if (!len) {
        int32_t status = OH_Asset_Remove(&alias, 1);
        return status == ASSET_SUCCESS || status == ASSET_NOT_FOUND ? 0 : -1;
    }
    if (len > 2048) return -1;
    Asset_Attr attrs[] = {
        alias,
        { .tag = ASSET_TAG_SECRET, .value.blob = { (uint32_t)len, (uint8_t *)data } },
        { .tag = ASSET_TAG_ACCESSIBILITY, .value.u32 = ASSET_ACCESSIBILITY_DEVICE_UNLOCKED },
        { .tag = ASSET_TAG_SYNC_TYPE, .value.u32 = ASSET_SYNC_TYPE_NEVER },
        { .tag = ASSET_TAG_CONFLICT_RESOLUTION, .value.u32 = ASSET_CONFLICT_OVERWRITE }
    };
    return OH_Asset_Add(attrs, sizeof(attrs) / sizeof(attrs[0])) == ASSET_SUCCESS ? 0 : -1;
}
