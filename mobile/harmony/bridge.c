#include <napi/native_api.h>
#include <multimedia/image_framework/image/pixelmap_native.h>
#include <stdlib.h>
#include <string.h>
#include "luma.h"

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
    if (arguments(env, info, 1, 1, &view, NULL)) luma_destroy(view);
    return NULL;
}

static napi_value suspend_view(napi_env env, napi_callback_info info) {
    uint32_t view;
    if (arguments(env, info, 1, 1, &view, NULL)) luma_suspend(view);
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
        {"takeImageRequest", 0, take_image_request, 0, 0, 0, napi_default, 0},
        {"loadImage", 0, load_image, 0, 0, 0, napi_default, 0},
        {"touch", 0, touch, 0, 0, 0, napi_default, 0},
        {"render", 0, render, 0, 0, 0, napi_default, 0},
        {"delay", 0, delay, 0, 0, 0, napi_default, 0},
    };
    return napi_define_properties(env, exports, sizeof(props)/sizeof(props[0]), props) == napi_ok ? exports : NULL;
}
NAPI_MODULE(luma, init)
