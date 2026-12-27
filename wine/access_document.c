/* A copy of a document for Auri's browse mode (doc.h), asked for a piece
 * at a time (access.c, ask 19): made in the program by the hook library
 * when it is there, by the host through COM when it is not. The last copy
 * is kept until another is asked for. */
#include "access_out.h"
#include "doc.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* How long the program is given to make a copy; the host's own walk, longer. */
#define COPY_MS 9000
#define WALK_MS 9000

static HANDLE g_mapping;
static doc_head *g_head;
static UINT g_message;
static uint32_t g_request;
/* The copy kept: of what, where each record starts. */
static access_object g_of;
static size_t *g_starts;
static uint32_t g_count;
/* Where the last record ends: the program may write the head (and all) at any time, so it is read once. */
static size_t g_end;
static int g_kept, g_in_program;

static int ready(void) {
	if (g_head) {
		return 1;
	}
	wchar_t name[64];
	swprintf(name, ARRAYSIZE(name), DOC_MAPPING, (unsigned long)GetCurrentProcessId());
	g_mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, NULL, PAGE_READWRITE, 0, sizeof(doc_head) + DOC_ROOM, name);
	g_head = g_mapping ? MapViewOfFile(g_mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) : NULL;
	/* One of that name made before, by a program, smaller: not used. */
	MEMORY_BASIC_INFORMATION view;
	if (g_head && (!VirtualQuery(g_head, &view, sizeof(view)) || view.RegionSize < sizeof(doc_head) + DOC_ROOM)) {
		UnmapViewOfFile(g_head);
		CloseHandle(g_mapping);
		g_head = NULL, g_mapping = NULL;
	}
	g_message = RegisterWindowMessageW(DOC_MESSAGE);
	return g_head != NULL;
}

/* Made in the program, by the hook library on the window's thread: false when it is not there or did not answer. */
static int copied_in_program(access_object o) {
	g_head->magic = DOC_MAGIC, g_head->request = ++g_request, g_head->status = DOC_ASKED;
	g_head->window = (uint64_t)(uintptr_t)o.window, g_head->item = o.item;
	g_head->room = DOC_ROOM, g_head->count = 0, g_head->length = 0, g_head->cut = 0;
	MemoryBarrier();
	DWORD_PTR answer = 0;
	SendMessageTimeoutW(o.window, g_message, g_request, (LPARAM)GetCurrentProcessId(), SMTO_ABORTIFHUNG | SMTO_BLOCK, COPY_MS, &answer);
	MemoryBarrier();
	return g_head->status == DOC_DONE && g_head->request == g_request;
}

/* Made here, through COM. */
static int copied_here(access_object o) {
	LONG child;
	IAccessible *acc = access_msaa_acc(o, &child);
	if (!acc) {
		return 0;
	}
	doc_out out = {(char *)(g_head + 1), DOC_ROOM, 0, 0, 0, GetTickCount() + WALK_MS, o.window};
	doc_walk(acc, child, o.window, o.item, &out);
	IAccessible_Release(acc);
	g_head->count = out.count, g_head->length = out.length, g_head->cut = (uint32_t)out.cut;
	return out.count > 0;
}

/* Where each record starts. */
static int index_records(void) {
	free(g_starts);
	/* Read once, and bounded: the program writes them. */
	uint32_t count = *(volatile uint32_t *)&g_head->count;
	uint64_t written = *(volatile uint64_t *)&g_head->length;
	count = count < DOC_MOST_NODES ? count : DOC_MOST_NODES;
	g_starts = malloc(sizeof(size_t) * (count ? count : 1));
	if (!g_starts) {
		return 0;
	}
	const char *base = (const char *)(g_head + 1);
	size_t at = 0, length = written < DOC_ROOM ? (size_t)written : DOC_ROOM;
	g_count = 0;
	while (g_count < count && at < length) {
		size_t size = doc_record_size(base + at, length - at);
		if (!size) {
			break;
		}
		g_starts[g_count++] = at;
		at += size;
	}
	g_end = at;
	return g_count > 0;
}

/* The records from `first`, as many as fit in one frame: [total u32][first u32][count u32][u8: 1 cut at a bound, 2 made
 * in the program] and the records. */
int access_document(access_object o, uint32_t first) {
	if (first == 0 || !g_kept || g_of.window != o.window || g_of.item != o.item) {
		g_kept = 0;
		if (!access_is_program_window(o.window) || !ready()) {
			return 0;
		}
		g_in_program = copied_in_program(o);
		if (!(g_in_program || copied_here(o)) || !index_records()) {
			return 0;
		}
		g_of = o, g_kept = 1;
	}
	if (first > g_count) {
		return 0;
	}
	put32(g_count);
	put32(first);
	unsigned count_at = out_length();
	put32(0);
	put8((uint8_t)((g_head->cut != 0) | (g_in_program ? 2 : 0)));
	const char *base = (const char *)(g_head + 1);
	uint32_t n = 0;
	for (uint32_t i = first; i < g_count; i++) {
		size_t size = (i + 1 < g_count ? g_starts[i + 1] : g_end) - g_starts[i];
		if (!out_room(size)) {
			break;
		}
		put(base + g_starts[i], (unsigned)size);
		n++;
	}
	/* Not one record fits a frame: it is not sent. */
	if (n == 0 && first < g_count) {
		return 0;
	}
	out_patch32(count_at, n);
	return 1;
}
