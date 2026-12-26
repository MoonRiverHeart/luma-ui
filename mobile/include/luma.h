#ifndef LUMA_MOBILE_H
#define LUMA_MOBILE_H
#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif
// Use the creating UI thread except for luma_render_into. Zero means creation failed.
uint32_t luma_create(void);
uint32_t luma_create_video(void);
uint32_t luma_create_moments(void);
uint32_t luma_create_desktop(const char *root);
void luma_destroy(uint32_t view);
void luma_suspend(uint32_t view);
// The demo player outputs mono 32000 Hz PCM. Only audio_read and audio_failed
// may run on an audio worker concurrently with rendering. Stop on suspend.
int32_t luma_playing(uint32_t view);
void luma_audio_failed(uint32_t view);
void luma_audio_read(uint32_t view, int16_t *dst, size_t count);
// Take a validated public HTTPS media URL. Supply at least 4096 bytes.
// Returns the length excluding the trailing NUL, or zero when idle.
size_t luma_take_video(uint32_t view, char* dst, size_t capacity);
size_t luma_take_desktop_intent(uint32_t view, char* dst, size_t capacity);
void luma_desktop_commit(uint32_t view, const uint8_t *src, size_t length);
// After taking the primary stream, optionally consume up to two alternatives.
// Same buffer and length contract as luma_take_video. Zero ends the list.
size_t luma_take_video_backup(uint32_t view, char* dst, size_t capacity);
// Position native playback within the video canvas (logical pixels).
// A zero top margin removes the layer unless fullscreen is active.
float luma_video_volume(uint32_t view);
int32_t luma_video_fullscreen(uint32_t view);
float luma_video_left(uint32_t view);
float luma_video_top(uint32_t view);
float luma_video_bottom(uint32_t view);
// Current time and duration in seconds. 1 playing, 2 paused, 3 ended, 4 failed.
void luma_video_status(uint32_t view, double seconds, double duration, int32_t state);
// -3 idle, -2 play, -1 pause, otherwise absolute seek in milliseconds.
int32_t luma_video_command(uint32_t view);
int32_t luma_close_video(uint32_t view);
// Consume a request to open the system image picker. On success, fill all
// width*height*4 premultiplied RGBA bytes before any further call on the view.
// 0 = no request, 1 = choose image, 2 = capture photo.
int32_t luma_take_image_request(uint32_t view);
// Writes a pending demo clipboard request as UTF-8 without a terminator.
// Provide at least 4096 bytes. Zero means no request or text too long.
size_t luma_take_copy(uint32_t view, uint8_t* dst, size_t capacity);
uint8_t* luma_image_buffer(uint32_t view, uint32_t width, uint32_t height);
// Insets are physical pixels relative to the view. Update when safe areas change.
void luma_set_safe_insets(uint32_t view, uint32_t left, uint32_t top, uint32_t right, uint32_t bottom);
// Render the entire view, including system bar regions. Copy width*height*4 bytes before the next
// render, suspend or destroy. The buffer is premultiplied RGBA8, row-major.
const uint8_t* luma_render(uint32_t view, uint32_t width, uint32_t height, float density);
// Worker variant. Only one outstanding frame per view. Do not access the view
// until completion, except to destroy it. The callback must copy synchronously,
// must not call back into the view, and may not retain the pixel pointer.
int32_t luma_render_into(uint32_t view, uint32_t width, uint32_t height, float density,
                         void *target, int32_t (*write)(void *, const uint8_t *, size_t));
// Time in milliseconds to the next frame. -1 sleeps until input or resize.
int32_t luma_delay(uint32_t view);
enum { LUMA_DOWN = 0, LUMA_MOVE = 1, LUMA_UP = 2, LUMA_CANCEL = 3 };
// Physical pixel coordinates, relative to the view. Nonzero requests a frame.
int32_t luma_touch(uint32_t view, uint32_t phase, uint32_t id, float x, float y);
#ifdef __cplusplus
}
#endif
#endif
