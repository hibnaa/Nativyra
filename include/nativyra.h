#ifndef NATIVYRA_H
#define NATIVYRA_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NV_OK 0u
#define NV_INVALID 1u
#define NV_OUT_OF_RANGE 2u
#define NV_INTERNAL 3u

typedef struct { float x, y, width, height; } NvRect;
typedef struct { uint32_t status; NvRect rect; } NvCell;
typedef struct { uint32_t status, first, end; } NvRows;

uint32_t nativyra_v1_version(void);
NvCell nativyra_v1_grid_cell(NvRect bounds, uint32_t columns, uint32_t rows,
                             float gap, uint64_t index);
NvRows nativyra_v1_visible_rows(uint32_t count, double height, double offset,
                               double viewport, uint32_t overscan);

#ifdef __cplusplus
}
#endif
#endif
