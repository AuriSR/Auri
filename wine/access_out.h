/* The frames the host writes to Auri, put together a value at a time (access_out.c):
 * `begin`, the values, then `out_send`. Numbers least significant byte first,
 * text [length u32] and UTF-8. What does not fit is not sent at all. */
#ifndef AURI_WINE_ACCESS_OUT_H
#define AURI_WINE_ACCESS_OUT_H

#include <winsock2.h>
#include <stdint.h>
#include "access.h"

void begin(void);
void put(const void *data, unsigned size);
void put8(uint8_t v);
void put16(uint16_t v);
void put32(uint32_t v);
void put64(uint64_t v);
void put_text(const wchar_t *text);
void put_object(access_object o);
/* An object as Auri reads it (crates/auri/src/wine_objects.rs). */
void put_snapshot(const access_snapshot *s);
/* What was put did not all fit. */
int out_overflowed(void);
/* How much is put; whether `size` more would fit; a number put earlier at `at` changed. */
unsigned out_length(void);
int out_room(size_t size);
void out_patch32(unsigned at, uint32_t v);
/* The frame put together, of `kind`, on `s` (shut down when it cannot be written). */
void out_send(SOCKET s, char kind);

#endif
