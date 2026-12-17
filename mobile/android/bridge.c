#include <android/bitmap.h>
#include <jni.h>
#include <string.h>
#include "luma.h"

#define JNI(name) Java_dev_luma_demo_LumaView_##name

JNIEXPORT jint JNICALL JNI(create)(JNIEnv *env, jclass cls) { return luma_create(); }
JNIEXPORT void JNICALL JNI(destroy)(JNIEnv *env, jclass cls, jint v) { luma_destroy(v); }
JNIEXPORT void JNICALL JNI(suspend)(JNIEnv *env, jclass cls, jint v) { luma_suspend(v); }
JNIEXPORT void JNICALL JNI(safeInsets)(JNIEnv *env, jclass cls, jint v, jint left,
                                        jint top, jint right, jint bottom) {
    luma_set_safe_insets(v, left, top, right, bottom);
}

JNIEXPORT jboolean JNICALL JNI(touch)(JNIEnv *env, jclass cls, jint view, jint phase,
                                      jint id, jfloat x, jfloat y) {
    return luma_touch(view, phase, id, x, y) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jint JNICALL JNI(render)(JNIEnv *env, jclass cls, jint view, jobject bitmap, jfloat scale) {
    AndroidBitmapInfo info;
    if (AndroidBitmap_getInfo(env, bitmap, &info) != ANDROID_BITMAP_RESULT_SUCCESS
        || info.format != ANDROID_BITMAP_FORMAT_RGBA_8888) return -1;
    const uint8_t *src = luma_render(view, info.width, info.height, scale);
    void *dst;
    if (!src || AndroidBitmap_lockPixels(env, bitmap, &dst) != ANDROID_BITMAP_RESULT_SUCCESS) return -1;
    size_t row_bytes = info.width * 4;
    for (size_t y = 0; y < info.height; y++) {
        memcpy((uint8_t *)dst + y * info.stride, src + y * row_bytes, row_bytes);
    }
    AndroidBitmap_unlockPixels(env, bitmap);
    return luma_delay(view);
}
