/* The frames the host writes to Auri, put together a value at a time
 * (access_out.h); used by the access thread only. */
#include "link.h"
#include "access.h"
#include "access_out.h"
#include <string.h>

static char g_out[64 * 1024];
static unsigned g_length;

/* Set when what is being put does not fit: then nothing is sent. */
static int g_overflow;

void begin(void) {
	g_length = 0;
	g_overflow = 0;
}

void put(const void *data, unsigned size) {
	if (g_overflow || size > sizeof(g_out) - g_length) {
		g_overflow = 1;
		return;
	}
	memcpy(g_out + g_length, data, size);
	g_length += size;
}

void put8(uint8_t v) {
	put(&v, 1);
}
void put16(uint16_t v) {
	put(&v, 2);
}
void put32(uint32_t v) {
	put(&v, 4);
}
void put64(uint64_t v) {
	put(&v, 8);
}

void put_text(const wchar_t *text) {
	static char utf8[ACCESS_MOST_TEXT * 3];
	int n = WideCharToMultiByte(CP_UTF8, 0, text, -1, utf8, sizeof(utf8), NULL, NULL);
	n = n > 0 ? n - 1 : 0;
	put32((uint32_t)n);
	put(utf8, (unsigned)n);
}

void put_object(access_object o) {
	put64((uint64_t)(uintptr_t)o.window);
	put64((uint64_t)o.item);
}

void put_snapshot(const access_snapshot *s) {
	put8(s->role);
	put32(s->states);
	put32(s->position);
	put32(s->count);
	put16(s->level);
	put8(s->has_range);
	put32((uint32_t)s->current);
	put32((uint32_t)s->minimum);
	put32((uint32_t)s->maximum);
	put32((uint32_t)s->area.left);
	put32((uint32_t)s->area.top);
	put32((uint32_t)(s->area.right - s->area.left));
	put32((uint32_t)(s->area.bottom - s->area.top));
	put32((uint32_t)s->children);
	put8(s->top_level);
	put_text(s->name);
	put_text(s->value);
	put_text(s->description);
	put_text(s->shortcut);
	put_text(s->kind);
}

int out_overflowed(void) {
	return g_overflow;
}

unsigned out_length(void) {
	return g_length;
}

int out_room(size_t size) {
	return !g_overflow && size <= sizeof(g_out) - g_length;
}

void out_patch32(unsigned at, uint32_t v) {
	if (at + 4 <= g_length) {
		memcpy(g_out + at, &v, 4);
	}
}

void out_send(SOCKET s, char kind) {
	if (s != INVALID_SOCKET && !g_overflow && !link_write(s, kind, g_out, g_length)) {
		shutdown(s, SD_BOTH);
	}
}
