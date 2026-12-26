#include <android/bitmap.h>
#include <jni.h>
#include <string.h>
#include "luma.h"

#define JNI(name) Java_dev_luma_demo_LumaView_##name

JNIEXPORT jint JNICALL JNI(create)(JNIEnv *env, jclass cls) { return luma_create(); }
JNIEXPORT jint JNICALL JNI(createMoments)(JNIEnv *env, jclass cls) { return luma_create_moments(); }
JNIEXPORT jint JNICALL JNI(createVideo)(JNIEnv *env, jclass cls) { return luma_create_video(); }
JNIEXPORT jfloat JNICALL JNI(videoVolume)(JNIEnv *env, jclass cls, jint v) { return luma_video_volume(v); }
JNIEXPORT jboolean JNICALL JNI(videoFullscreen)(JNIEnv *env, jclass cls, jint v) { return luma_video_fullscreen(v); }
JNIEXPORT void JNICALL JNI(destroy)(JNIEnv *env, jclass cls, jint v) { luma_destroy(v); }
JNIEXPORT void JNICALL JNI(suspend)(JNIEnv *env, jclass cls, jint v) { luma_suspend(v); }
JNIEXPORT jfloat JNICALL JNI(videoLeft)(JNIEnv *env, jclass cls, jint v) { return luma_video_left(v); }
JNIEXPORT jfloat JNICALL JNI(videoTop)(JNIEnv *env, jclass cls, jint v) { return luma_video_top(v); }
JNIEXPORT jfloat JNICALL JNI(videoBottom)(JNIEnv *env, jclass cls, jint v) { return luma_video_bottom(v); }
JNIEXPORT jint JNICALL JNI(videoCommand)(JNIEnv *env, jclass cls, jint v) { return luma_video_command(v); }
JNIEXPORT void JNICALL JNI(videoStatus)(JNIEnv *env, jclass cls, jint v, jdouble pos, jdouble duration, jint state) {
    luma_video_status(v, pos, duration, state);
}
JNIEXPORT jboolean JNICALL JNI(closeVideo)(JNIEnv *env, jclass cls, jint v) { return luma_close_video(v); }
JNIEXPORT jbyteArray JNICALL JNI(takeCopy)(JNIEnv *env, jclass cls, jint v) {
    uint8_t buf[4096];
    jsize len = (jsize)luma_take_copy(v, buf, sizeof(buf));
    if (!len) return NULL;
    jbyteArray data = (*env)->NewByteArray(env, len);
    if (data) (*env)->SetByteArrayRegion(env, data, 0, len, (const jbyte *)buf);
    return data;
}

JNIEXPORT jstring JNICALL JNI(takeVideo)(JNIEnv *env, jclass cls, jint v) {
    char url[4096];
    return luma_take_video(v, url, sizeof(url)) ? (*env)->NewStringUTF(env, url) : NULL;
}

JNIEXPORT jbyteArray JNICALL JNI(takeDesktopIntent)(JNIEnv *env, jclass cls, jint v) {
    char data[4096];
    jsize len = (jsize)luma_take_desktop_intent(v, data, sizeof(data));
    if (!len) return NULL;
    jbyteArray bytes = (*env)->NewByteArray(env, len);
    if (bytes) (*env)->SetByteArrayRegion(env, bytes, 0, len, (const jbyte *)data);
    return bytes;
}

JNIEXPORT void JNICALL JNI(commitText)(JNIEnv *env, jclass cls, jint v, jbyteArray text) {
    jsize len = (*env)->GetArrayLength(env, text);
    jbyte *data = (*env)->GetByteArrayElements(env, text, NULL);
    if (data) {
        luma_desktop_commit(v, (const uint8_t *)data, len);
        (*env)->ReleaseByteArrayElements(env, text, data, JNI_ABORT);
    }
}

JNIEXPORT jint JNICALL JNI(createDesktop)(JNIEnv *env, jclass cls, jstring root) {
    const char *path = (*env)->GetStringUTFChars(env, root, NULL);
    if (!path) return 0;
    jint id = luma_create_desktop(path);
    (*env)->ReleaseStringUTFChars(env, root, path);
    return id;
}

JNIEXPORT jint JNICALL JNI(takeImageRequest)(JNIEnv *env, jclass cls, jint v) {
    return luma_take_image_request(v);
}

JNIEXPORT jboolean JNICALL JNI(loadImage)(JNIEnv *env, jclass cls, jint v, jobject bitmap) {
    AndroidBitmapInfo info;
    void *src;
    if (AndroidBitmap_getInfo(env, bitmap, &info) != ANDROID_BITMAP_RESULT_SUCCESS ||
        info.format != ANDROID_BITMAP_FORMAT_RGBA_8888 ||
        AndroidBitmap_lockPixels(env, bitmap, &src) != ANDROID_BITMAP_RESULT_SUCCESS) return JNI_FALSE;
    uint8_t *dst = luma_image_buffer(v, info.width, info.height);
    size_t row = (size_t)info.width * 4;
    if (dst) {
        for (size_t y = 0; y < info.height; y++)
            memcpy(dst + y * row, (uint8_t *)src + y * info.stride, row);
    }
    AndroidBitmap_unlockPixels(env, bitmap);
    return dst ? JNI_TRUE : JNI_FALSE;
}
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

JNIEXPORT jboolean JNICALL JNI(playing)(JNIEnv *env, jclass cls, jint v) {
    return luma_playing(v) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT void JNICALL JNI(audioFailed)(JNIEnv *env, jclass cls, jint v) {
    luma_audio_failed(v);
}
JNIEXPORT void JNICALL JNI(audioRead)(JNIEnv *env, jclass cls, jint v, jshortArray pcm) {
    jsize n = (*env)->GetArrayLength(env, pcm);
    jshort *ptr = (*env)->GetShortArrayElements(env, pcm, NULL);
    if (!ptr) return;
    luma_audio_read(v, ptr, n);
    (*env)->ReleaseShortArrayElements(env, pcm, ptr, 0);
}

// Resolve the app class while the application's class loader is active.
// The Rust feed worker is not a Java thread and must attach for each call.
static JavaVM *session_vm;
static jclass session_class;
static jmethodID session_read, session_write;

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    JNIEnv *env = NULL;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    jclass cls = (*env)->FindClass(env, "dev/luma/demo/VideoSession");
    if (!cls) return JNI_ERR;
    session_class = (*env)->NewGlobalRef(env, cls);
    if (!session_class) return JNI_ERR;
    session_read = (*env)->GetStaticMethodID(env, cls, "read", "()[B");
    if (!session_read) return JNI_ERR;
    session_write = (*env)->GetStaticMethodID(env, cls, "write", "([B)Z");
    if (!session_write) return JNI_ERR;
    session_vm = vm;
    return JNI_VERSION_1_6;
}

static int32_t session_call(uint8_t *out, const uint8_t *in, size_t n) {
    if (!session_vm || n > 2048) return -1;
    JNIEnv *env = NULL;
    jint state = (*session_vm)->GetEnv(session_vm, (void **)&env, JNI_VERSION_1_6);
    if (state == JNI_EDETACHED) {
        if ((*session_vm)->AttachCurrentThread(session_vm, &env, NULL) != JNI_OK) return -1;
    } else if (state != JNI_OK) return -1;
    int32_t result = -1;
    jbyteArray buf;
    if (out) {
        buf = (*env)->CallStaticObjectMethod(env, session_class, session_read);
        if (buf && !(*env)->ExceptionCheck(env)) {
            jsize size = (*env)->GetArrayLength(env, buf);
            if (size >= 0 && (size_t)size <= n) {
                if (size) (*env)->GetByteArrayRegion(env, buf, 0, size, (jbyte *)out);
                result = size;
            }
        }
    } else {
        buf = (*env)->NewByteArray(env, (jsize)n);
        if (buf) {
            if (n) (*env)->SetByteArrayRegion(env, buf, 0, (jsize)n, (const jbyte *)in);
            if (!(*env)->ExceptionCheck(env) &&
                (*env)->CallStaticBooleanMethod(env, session_class, session_write, buf)) result = 0;
        }
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
        result = -1;
    }
    if (buf) (*env)->DeleteLocalRef(env, buf);
    if (state == JNI_EDETACHED) (*session_vm)->DetachCurrentThread(session_vm);
    return result;
}

int32_t luma_session_read(uint8_t *out, size_t capacity) {
    return session_call(out, NULL, capacity);
}

int32_t luma_session_write(const uint8_t *data, size_t len) {
    return session_call(NULL, data, len);
}
