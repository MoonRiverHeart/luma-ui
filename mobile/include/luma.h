#ifndef LUMA_MOBILE_H
#define LUMA_MOBILE_H
#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif
// Use the creating UI thread except for luma_render_into. Zero means creation failed.
uint32_t luma_create(void);
void luma_destroy(uint32_t view);
void luma_suspend(uint32_t view);
// Consume a request to open the system image picker. On success, fill all
// width*height*4 premultiplied RGBA bytes before any further call on the view.
int32_t luma_take_image_request(uint32_t view);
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
