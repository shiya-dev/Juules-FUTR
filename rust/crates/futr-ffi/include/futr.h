#ifndef FUTR_H
#define FUTR_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ABI version. Current value: 1. */
#define FUTR_STATUS_OK 0
#define FUTR_STATUS_INVALID_ARGUMENT 1
#define FUTR_STATUS_INVALID_SCENE 2
#define FUTR_STATUS_INVALID_ASSET 3
#define FUTR_STATUS_RENDER_ERROR 4
#define FUTR_STATUS_PANIC 255
uint32_t futr_abi_version(void);

/*
 * Render schema-1 scene JSON to PNG.
 *
 * assets_json may be NULL with length 0. Otherwise it is a JSON object mapping
 * asset IDs to base64-encoded image bytes.
 *
 * Returns 0 on success. Non-zero values indicate invalid arguments, invalid
 * scene JSON, asset errors, rendering errors, or a contained panic.
 *
 * On success, *out_png and *out_png_len receive an allocated buffer. The
 * caller must release it using futr_buffer_free(pointer, length).
 */
int32_t futr_render_png(
    const uint8_t *scene_json,
    size_t scene_json_len,
    const uint8_t *assets_json,
    size_t assets_json_len,
    uint8_t **out_png,
    size_t *out_png_len
);

/*
 * Copy the thread-local last error into a caller-owned NUL-terminated buffer.
 * Returns the required byte count excluding NUL. Pass NULL/0 to query size.
 */
size_t futr_last_error(uint8_t *buffer, size_t capacity);

/* Release a buffer returned by futr_render_png. */
void futr_buffer_free(uint8_t *buffer, size_t length);

#ifdef __cplusplus
}
#endif

#endif /* FUTR_H */
